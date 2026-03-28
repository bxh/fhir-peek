use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "fhirpeek", about = "Inspect FHIR bundles quickly")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show a full summary of the bundle
    Summary {
        /// Path to the FHIR bundle JSON file
        file: PathBuf,
    },
    /// Count resources by type
    Count {
        /// Path to the FHIR bundle JSON file
        file: PathBuf,
    },
    /// Validate required fields on resources
    Validate {
        /// Path to the FHIR bundle JSON file
        file: PathBuf,
    },
    /// List IDs (patients, encounters, observation codes)
    Ids {
        /// Path to the FHIR bundle JSON file
        file: PathBuf,
    },
    /// Detect broken references
    Refs {
        /// Path to the FHIR bundle JSON file
        file: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Summary { file } => {
            let bundle = load_bundle(&file)?;
            let entries = get_entries(&bundle);
            print_counts(&entries);
            println!();
            print_ids(&entries);
            println!();
            print_validation(&entries);
            println!();
            print_broken_refs(&entries);
            println!();
            print_plain_summary(&bundle, &entries);
        }
        Commands::Count { file } => {
            let bundle = load_bundle(&file)?;
            let entries = get_entries(&bundle);
            print_counts(&entries);
        }
        Commands::Validate { file } => {
            let bundle = load_bundle(&file)?;
            let entries = get_entries(&bundle);
            print_validation(&entries);
        }
        Commands::Ids { file } => {
            let bundle = load_bundle(&file)?;
            let entries = get_entries(&bundle);
            print_ids(&entries);
        }
        Commands::Refs { file } => {
            let bundle = load_bundle(&file)?;
            let entries = get_entries(&bundle);
            print_broken_refs(&entries);
        }
    }

    Ok(())
}

fn load_bundle(path: &PathBuf) -> Result<Value> {
    let contents = fs::read_to_string(path)
        .with_context(|| format!("Failed to read file: {}", path.display()))?;
    let value: Value =
        serde_json::from_str(&contents).with_context(|| "Failed to parse JSON")?;
    Ok(value)
}

fn get_entries(bundle: &Value) -> Vec<&Value> {
    match bundle.get("entry") {
        Some(Value::Array(entries)) => entries
            .iter()
            .filter_map(|e| e.get("resource"))
            .collect(),
        _ => vec![],
    }
}

fn resource_type(resource: &Value) -> &str {
    resource
        .get("resourceType")
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown")
}

// ── Count ──

fn print_counts(entries: &[&Value]) {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for r in entries {
        *counts.entry(resource_type(r)).or_default() += 1;
    }

    println!("=== Resource Counts ({} total) ===", entries.len());
    for (rt, count) in &counts {
        println!("  {:<30} {}", rt, count);
    }
}

// ── IDs ──

fn print_ids(entries: &[&Value]) {
    let mut patient_ids: BTreeSet<String> = BTreeSet::new();
    let mut encounter_ids: BTreeSet<String> = BTreeSet::new();
    let mut observation_codes: BTreeSet<String> = BTreeSet::new();

    for r in entries {
        let rt = resource_type(r);
        match rt {
            "Patient" => {
                if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
                    patient_ids.insert(id.to_string());
                }
            }
            "Encounter" => {
                if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
                    encounter_ids.insert(id.to_string());
                }
            }
            "Observation" => {
                if let Some(code) = extract_coding_display(r, "code") {
                    observation_codes.insert(code);
                }
            }
            _ => {}
        }
    }

    println!("=== Patient IDs ({}) ===", patient_ids.len());
    for id in &patient_ids {
        println!("  {}", id);
    }

    println!("=== Encounter IDs ({}) ===", encounter_ids.len());
    for id in &encounter_ids {
        println!("  {}", id);
    }

    println!("=== Observation Codes ({}) ===", observation_codes.len());
    for code in &observation_codes {
        println!("  {}", code);
    }
}

fn extract_coding_display(resource: &Value, field: &str) -> Option<String> {
    let code_obj = resource.get(field)?;
    if let Some(codings) = code_obj.get("coding").and_then(|c| c.as_array()) {
        if let Some(first) = codings.first() {
            let system = first.get("system").and_then(|v| v.as_str()).unwrap_or("");
            let code = first.get("code").and_then(|v| v.as_str()).unwrap_or("");
            let display = first.get("display").and_then(|v| v.as_str()).unwrap_or("");
            if !code.is_empty() {
                return Some(format!("{} | {} ({})", code, display, system));
            }
        }
    }
    code_obj
        .get("text")
        .and_then(|v| v.as_str())
        .map(String::from)
}

// ── Validation ──

struct ValidationIssue {
    resource_type: String,
    resource_id: String,
    field: String,
}

fn validate_resources(entries: &[&Value]) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    let required: HashMap<&str, Vec<&str>> = HashMap::from([
        ("Patient", vec!["id"]),
        ("Encounter", vec!["id", "status", "class"]),
        ("Observation", vec!["id", "status", "code"]),
        ("Condition", vec!["id", "code"]),
        (
            "MedicationRequest",
            vec!["id", "status", "intent"],
        ),
        ("Procedure", vec!["id", "status", "code"]),
        ("DiagnosticReport", vec!["id", "status", "code"]),
        ("AllergyIntolerance", vec!["id"]),
        ("Immunization", vec!["id", "status", "vaccineCode"]),
        ("CarePlan", vec!["id", "status", "intent"]),
        ("Claim", vec!["id", "status", "type"]),
        ("Organization", vec!["id"]),
        ("Practitioner", vec!["id"]),
        ("Location", vec!["id"]),
    ]);

    for r in entries {
        let rt = resource_type(r);
        let rid = r.get("id").and_then(|v| v.as_str()).unwrap_or("<no-id>");
        if let Some(fields) = required.get(rt) {
            for field in fields {
                if r.get(*field).is_none() {
                    issues.push(ValidationIssue {
                        resource_type: rt.to_string(),
                        resource_id: rid.to_string(),
                        field: field.to_string(),
                    });
                }
            }
        }
    }

    issues
}

fn print_validation(entries: &[&Value]) {
    let issues = validate_resources(entries);
    println!("=== Validation ({} issues) ===", issues.len());
    if issues.is_empty() {
        println!("  All checked resources have required fields present.");
    } else {
        for issue in &issues {
            println!(
                "  {} [{}]: missing `{}`",
                issue.resource_type, issue.resource_id, issue.field
            );
        }
    }
}

// ── Broken References ──

struct BrokenRef {
    source_type: String,
    source_id: String,
    reference: String,
}

fn collect_references(value: &Value, refs: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(r)) = map.get("reference") {
                refs.push(r.clone());
            }
            for v in map.values() {
                collect_references(v, refs);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_references(v, refs);
            }
        }
        _ => {}
    }
}

fn find_broken_refs(entries: &[&Value]) -> Vec<BrokenRef> {
    let mut known: HashSet<String> = HashSet::new();
    for r in entries {
        let rt = resource_type(r);
        if let Some(id) = r.get("id").and_then(|v| v.as_str()) {
            known.insert(format!("{}/{}", rt, id));
            known.insert(format!("urn:uuid:{}", id));
        }
    }

    let mut broken = Vec::new();

    for r in entries {
        let rt = resource_type(r);
        let rid = r.get("id").and_then(|v| v.as_str()).unwrap_or("<no-id>");

        let mut refs = Vec::new();
        collect_references(r, &mut refs);

        for reference in refs {
            if reference.starts_with('#') {
                continue;
            }
            let is_known = known.contains(&reference)
                || known.iter().any(|k| reference.ends_with(k));
            if !is_known {
                broken.push(BrokenRef {
                    source_type: rt.to_string(),
                    source_id: rid.to_string(),
                    reference,
                });
            }
        }
    }

    broken
}

fn print_broken_refs(entries: &[&Value]) {
    let broken = find_broken_refs(entries);
    println!("=== Broken References ({}) ===", broken.len());
    if broken.is_empty() {
        println!("  No broken references detected.");
    } else {
        for b in &broken {
            println!(
                "  {} [{}] -> {}",
                b.source_type, b.source_id, b.reference
            );
        }
    }
}

// ── Plain English Summary ──

fn print_plain_summary(bundle: &Value, entries: &[&Value]) {
    let bundle_type = bundle
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for r in entries {
        *counts.entry(resource_type(r)).or_default() += 1;
    }

    let patient_count = counts.get("Patient").copied().unwrap_or(0);
    let issues = validate_resources(entries);
    let broken = find_broken_refs(entries);

    println!("=== Summary ===");
    print!(
        "This is a \"{}\" FHIR bundle containing {} resource(s)",
        bundle_type,
        entries.len()
    );

    if !counts.is_empty() {
        let type_list: Vec<String> = counts
            .iter()
            .map(|(t, c)| format!("{} {}", c, t))
            .collect();
        print!(" ({})", type_list.join(", "));
    }
    println!(".");

    if patient_count > 0 {
        println!(
            "It covers {} patient{}.",
            patient_count,
            if patient_count == 1 { "" } else { "s" }
        );
    }

    if issues.is_empty() {
        println!("All checked resources pass basic field validation.");
    } else {
        println!(
            "Found {} validation issue{} (missing required fields).",
            issues.len(),
            if issues.len() == 1 { "" } else { "s" }
        );
    }

    if broken.is_empty() {
        println!("All internal references resolve correctly.");
    } else {
        println!(
            "Detected {} broken reference{}.",
            broken.len(),
            if broken.len() == 1 { "" } else { "s" }
        );
    }
}
