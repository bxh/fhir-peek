# fhirpeek

A fast CLI tool to inspect FHIR bundles, built in Rust.

## Features

- **Count resources** by type
- **Validate required fields** on common FHIR resource types
- **List IDs** — Patient IDs, Encounter IDs, Observation codes
- **Detect broken references** between resources in a bundle
- **Plain English summary** of bundle contents

## Installation

```sh
cargo install --path .
```

## Usage

```
fhirpeek <COMMAND> <FILE>
```

### Commands

| Command    | Description                                        |
|------------|----------------------------------------------------|
| `summary`  | Full report with counts, IDs, validation, and refs |
| `count`    | Count resources by type                            |
| `validate` | Check for missing required fields                  |
| `ids`      | List Patient IDs, Encounter IDs, Observation codes |
| `refs`     | Detect broken internal references                  |

### Example

```sh
$ fhirpeek summary bundle.json

=== Resource Counts (12 total) ===
  Condition                      2
  Encounter                      2
  MedicationRequest              1
  Observation                    3
  Organization                   1
  Patient                        2
  Practitioner                   1

=== Patient IDs (2) ===
  pat-001
  pat-002
=== Encounter IDs (2) ===
  enc-001
  enc-002
=== Observation Codes (3) ===
  8310-5 | Body temperature (http://loinc.org)
  85354-9 | Blood pressure panel (http://loinc.org)
  8867-4 | Heart rate (http://loinc.org)

=== Validation (1 issues) ===
  Condition [cond-002]: missing `code`

=== Broken References (2) ===
  Observation [obs-003] -> Encounter/enc-999
  Observation [obs-003] -> Patient/pat-999

=== Summary ===
This is a "transaction" FHIR bundle containing 12 resource(s)
(2 Condition, 2 Encounter, 1 MedicationRequest, 3 Observation,
1 Organization, 2 Patient, 1 Practitioner).
It covers 2 patients.
Found 1 validation issue (missing required fields).
Detected 2 broken references.
```

## Validated Resource Types

Required field checks are included for: Patient, Encounter, Observation, Condition, MedicationRequest, Procedure, DiagnosticReport, AllergyIntolerance, Immunization, CarePlan, Claim, Organization, Practitioner, and Location.

## License

MIT
