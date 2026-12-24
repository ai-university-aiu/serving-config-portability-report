<h1 align="center">Serving Config Portability Report</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache-2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Says which settings of a model serving configuration have an exact, approximate, no, or unknown counterpart on Amazon SageMaker, Vertex AI, Azure Machine Learning, or KServe, with a documentation citation for every claim.</strong></p>

## What it does

A serving configuration says how a trained model is run: the machine type, the number of copies, and how traffic is divided. Moving it between platforms by hand tends to drop settings silently. This tool reads one configuration (JSON or YAML) and lists what will not carry over unchanged. It never calls a cloud to do so, and it never writes a target configuration.

| Verdict | Meaning |
|---|---|
| exact | A counterpart with the same meaning and unit, and the value is inside any documented range |
| approximate | A documented counterpart exists, but not everything is shown to carry over |
| none | The cited target page lists no counterpart, or the value is outside its documented range |
| unknown | No mapping has been verified. It is never guessed |

## Build and use

```
cargo build --release
cargo test

target/release/serving_config_portability_report report --input endpoint.json --source_platform sagemaker --target_platform kserve --output_format text
target/release/serving_config_portability_report convert --input deployment.yaml --source_platform azure --target_platform vertex
target/release/serving_config_portability_report validate --mapping mappings/default_mapping.json
```

Platforms are `sagemaker`, `vertex`, `azure`, and `kserve`. Options: `--report_file`, `--mapping`, `--output_format json|text`, `--show_environment_values`, `--maximum_input_bytes`.

Exit codes: 0 every field exact, 1 a field is approximate, none, or unknown, 2 configuration or schema error including a field the table does not list (the report is still printed), 3 unreadable input or location, 4 internal error.

## The mapping table

`mappings/default_mapping.json` (version 1.0.0, 2026-12-24) holds 133 source fields. Its 399 target verdicts are 27 exact, 205 approximate, 63 none, and 104 unknown, citing 17 vendor and project pages. It was made by hand from those pages, covers only part of each platform, and has not been reviewed by a vendor. A table entry without a citation is refused. Corrections should cite the page that shows them.

## Limits

Exit code 0 does not prove that the target will behave the same, and the tool does not list settings the target requires that the source lacks. Real exported files may hold fields the table does not know.

## Cloud storage (optional)

Features `google_cloud`, `amazon_web_services`, and `microsoft_azure` let `--input`, `--mapping`, and `--report_file` be `gs://`, `s3://`, or `abfss://` addresses, using each platform's standard credential search.

| Platform | Tested against | Real cloud |
|---|---|---|
| Amazon S3 | emulator moto: read, write, missing object | not tested |
| Azure | emulator Azurite: write, read, missing object | not tested |
| Google Cloud | emulator fake-gcs-server: read; it refuses the write | not tested, writes untested |

`EMULATOR_TESTS=1 cargo test --all-features` runs the emulator tests against emulators on 127.0.0.1. When `STORAGE_EMULATOR_HOST` is set, the Google adapter sends no credential and allows plain http, so set it only for local testing.

## Status

`cargo test` runs 33 tests and `EMULATOR_TESTS=1 cargo test --all-features` runs 40, all passing, on one Linux machine. See [the Completion document](docs/6_Completion_v2.txt).

## Documents

[Definition](docs/1_Definition_v1.txt), [Specification](docs/2_Specification_v2.txt), [Pseudocode](docs/3_Pseudocode_v2.txt), [Architecture](docs/4_Architecture_v1.txt), [Refinement](docs/5_Refinement_v2.txt), [Completion](docs/6_Completion_v2.txt), [Demonstration](docs/7_Demonstration_v2.txt), [Paper](paper/serving_config_portability_report_paper_v1.txt).

## License

Apache-2.0.
