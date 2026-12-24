// Bring in the shared helpers - Purpose: One way to run the command
mod common;
// Import the helpers - Purpose: Shorten the calls
use common::run;
// Import the JSON value type - Purpose: Inspect reports
use serde_json::Value;

// Define a function called write_file with a name and text - Purpose: Make a scratch input file
fn write_file(name: &str, text: &str) -> String {
    // Choose a folder unique to this test run - Purpose: Tests never collide
    let folder = std::env::temp_dir().join(format!("serving_config_chicago_{}", std::process::id()));
    // Create the folder - Purpose: It may not exist yet
    std::fs::create_dir_all(&folder).unwrap();
    // Build the path - Purpose: Name the file
    let path = folder.join(name);
    // Write the text - Purpose: The input now exists
    std::fs::write(&path, text).unwrap();
    // Return the path as text - Purpose: Pass it to the command
    path.to_string_lossy().into_owned()
// End of the function - Purpose: Close the helper
}

// Define a function called report with the input, source, and target - Purpose: Run report and parse its JSON
fn report(path: &str, source: &str, target: &str) -> (i32, Value) {
    // Run the command - Purpose: Get the report text
    let (code, out, err) = run(&["report", "--input", path, "--source_platform", source, "--target_platform", target]);
    // Parse the report - Purpose: A parse failure shows the error text
    (code, serde_json::from_str(&out).unwrap_or_else(|_| panic!("no report: {code} {out} {err}")))
// End of the function - Purpose: Close the helper
}

// Define a function called loss with a report and a path - Purpose: Find one loss entry
fn loss<'a>(report: &'a Value, path: &str) -> &'a Value {
    // Search the losses - Purpose: Match on the source path
    report["losses"].as_array().unwrap().iter().find(|l| l["source_path"] == path).unwrap_or_else(|| panic!("no loss {path}: {report}"))
// End of the function - Purpose: Close the helper
}

// Mark the next function as a test - Purpose: Exact fields give exit code zero
#[test]
// Define the test - Purpose: Replica limits map exactly from KServe to Vertex AI
fn exact_fields_exit_zero() {
    // Write an input with only replica limits - Purpose: Both have exact counterparts
    let path = write_file("exact.yaml", "spec:\n  predictor:\n    minReplicas: 2\n    maxReplicas: 4\n");
    // Run the report - Purpose: Get code and content
    let (code, value) = report(&path, "kserve", "vertex");
    // Check the code and counts - Purpose: Two exact, nothing lost
    assert_eq!((code, value["summary"]["exact"].as_u64(), value["losses"].as_array().unwrap().len()), (0, Some(2), 0));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: A documented minimum downgrades a value
#[test]
// Define the test - Purpose: Zero minimum replicas has no Vertex AI counterpart
fn value_below_documented_minimum_is_none() {
    // Write a scale to zero input - Purpose: Vertex AI requires at least one
    let path = write_file("zero.json", r#"{"spec":{"predictor":{"minReplicas":0}}}"#);
    // Run the report - Purpose: Get code and content
    let (code, value) = report(&path, "kserve", "vertex");
    // Check the verdict - Purpose: Out of range means none
    assert_eq!((code, loss(&value, "spec.predictor.minReplicas")["verdict"].as_str()), (1, Some("none")));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Scaled values are checked after scaling
#[test]
// Define the test - Purpose: A zero sampling percentage is outside the Vertex AI range
fn scaled_value_is_checked_against_range() {
    // Write a zero sampling input - Purpose: Vertex AI excludes zero
    let path = write_file("sample.json", r#"{"DataCaptureConfig":{"InitialSamplingPercentage":0}}"#);
    // Run against Vertex AI - Purpose: Expect none
    let (_, vertex) = report(&path, "sagemaker", "vertex");
    // Run against Azure ML - Purpose: Zero is allowed there
    let (code, azure) = report(&path, "sagemaker", "azure");
    // Check both - Purpose: The range is per target
    assert_eq!((loss(&vertex, "DataCaptureConfig.InitialSamplingPercentage")["verdict"].as_str(), code, azure["summary"]["exact"].as_u64()), (Some("none"), 0, Some(1)));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Text where a number is bounded cannot be called exact
#[test]
// Define the test - Purpose: A non-number with a stated range is approximate
fn non_number_with_range_is_approximate() {
    // Write a text count - Purpose: The range cannot be checked
    let path = write_file("text.json", r#"{"instance_count":"three"}"#);
    // Run the report - Purpose: Get content
    let (code, value) = report(&path, "azure", "kserve");
    // Check the verdict - Purpose: Not exact
    assert_eq!((code, loss(&value, "instance_count")["verdict"].as_str()), (1, Some("approximate")));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Unknown fields are never dropped
#[test]
// Define the test - Purpose: An unmapped field is counted, reported, and gives exit code two
fn unmapped_field_is_reported_and_exits_two() {
    // Write an input with an invented key - Purpose: The table does not know it
    let path = write_file("new.json", r#"{"instance_type":"a","brand_new_setting":{"deep":1}}"#);
    // Run the report - Purpose: The report is still written
    let (code, value) = report(&path, "azure", "vertex");
    // Read the entry - Purpose: It must be listed
    let entry = loss(&value, "brand_new_setting");
    // Check code, verdict, flag, and counts - Purpose: Unknown and unmapped
    assert_eq!((code, entry["verdict"].as_str(), entry["unmapped"].as_bool(), value["summary"]["unmapped"].as_u64(), value["fields_total"].as_u64()), (2, Some("unknown"), Some(true), Some(1), Some(2)));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: A dotted key cannot pose as a nested field
#[test]
// Define the test - Purpose: Paths are compared key by key
fn dotted_key_does_not_match_nested_path() {
    // Write a key that spells a path - Purpose: It is one odd key
    let path = write_file("dotted.json", r#"{"ProductionVariants[].InstanceType":"x","DataCaptureConfig.EnableCapture":true}"#);
    // Run the report - Purpose: Both must be unmapped
    let (code, value) = report(&path, "sagemaker", "vertex");
    // Check the counts - Purpose: Neither matched
    assert_eq!((code, value["summary"]["unmapped"].as_u64()), (2, Some(2)));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Empty or foreign input never passes
#[test]
// Define the test - Purpose: No recognised field is an error
fn empty_input_is_refused() {
    // Write an empty object - Purpose: Nothing to judge
    let path = write_file("empty.json", "{}");
    // Run the report - Purpose: It must not pass
    let (code, out, _) = run(&["report", "--input", &path, "--source_platform", "azure", "--target_platform", "vertex"]);
    // Check the code and output - Purpose: Schema error with no report
    assert_eq!((code, out.as_str()), (2, ""));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Equal platforms make no sense
#[test]
// Define the test - Purpose: Source and target must differ
fn same_source_and_target_is_refused() {
    // Write a small input - Purpose: Content is irrelevant
    let path = write_file("same.json", r#"{"instance_count":1}"#);
    // Run the report - Purpose: Expect refusal
    let (code, _, err) = run(&["report", "--input", &path, "--source_platform", "azure", "--target_platform", "azure"]);
    // Check the code and reason - Purpose: Clear message
    assert!(code == 2 && err.contains("differ"), "{code} {err}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Repeated keys and YAML tricks are refused
#[test]
// Define the test - Purpose: Each hostile document gives exit code two
fn hostile_documents_are_refused() {
    // List the hostile documents - Purpose: Repeated keys, anchors, several documents, odd keys, tags, non-object top
    let cases = [("a.json", r#"{"instance_count":1,"instance_count":2}"#), ("b.yaml", "instance_count: 1\ninstance_count: 2\n"),
        // Add the anchor and two document cases - Purpose: YAML expansion and hidden content
        ("c.yaml", "tags: &a\n  x: y\nidentity: *a\n"), ("d.yaml", "instance_count: 1\n---\ninstance_count: 2\n"),
        // Add the odd key, tag, list, and broken cases - Purpose: Wrong shapes
        ("e.yaml", "? [1]\n: 2\n"), ("f.yaml", "instance_count: !!str 1\n"), ("g.json", "[1]"), ("h.json", "{"), ("i.yaml", "tags: {a: 1, a: 2}\n"),
        // Add the merge key case - Purpose: Hidden copies of fields
        ("j.yaml", "<<: {instance_count: 1}\n")];
    // For each case - Purpose: Check every refusal
    for (name, text) in cases {
        // Write the file - Purpose: Make the input
        let path = write_file(name, text);
        // Run the report - Purpose: Expect refusal
        let (code, _, err) = run(&["report", "--input", &path, "--source_platform", "azure", "--target_platform", "vertex"]);
        // Check the code - Purpose: Schema error
        assert_eq!(code, 2, "{name}: {err}");
    // End of the loop - Purpose: All cases checked
    }
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Limits protect the program
#[test]
// Define the test - Purpose: Size, depth, and value count are bounded
fn limits_are_enforced() {
    // Write a deeply nested document - Purpose: Beyond the depth limit
    let deep = write_file("deep.json", &format!("{}1{}", r#"{"a":"#.repeat(100), "}".repeat(100)));
    // Write a deeply nested YAML document - Purpose: The YAML path has the same limit
    let deep_yaml = write_file("deep.yaml", &format!("a: {}{}\n", "[".repeat(5000), "]".repeat(5000)));
    // Write a very wide document - Purpose: Beyond the value limit
    let wide = write_file("wide.json", &format!(r#"{{"tags":[{}1]}}"#, "1,".repeat(30000)));
    // Write a small document - Purpose: Used with a tiny size limit
    let small = write_file("small.json", r#"{"instance_count":1}"#);
    // For each oversized case - Purpose: All are schema errors
    for path in [&deep, &deep_yaml, &wide] {
        // Run the report - Purpose: Expect refusal
        assert_eq!(run(&["report", "--input", path, "--source_platform", "azure", "--target_platform", "vertex"]).0, 2, "{path}");
    // End of the loop - Purpose: All checked
    }
    // Run with a ten byte limit - Purpose: The file is too large to read
    let (code, _, _) = run(&["report", "--input", &small, "--source_platform", "azure", "--target_platform", "vertex", "--maximum_input_bytes", "10"]);
    // Check the code - Purpose: Unreadable input
    assert_eq!(code, 3);
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: A missing file is unreadable
#[test]
// Define the test - Purpose: Exit code three
fn missing_file_exits_three() {
    // Run on a file that does not exist - Purpose: Expect code three
    assert_eq!(run(&["report", "--input", "/no/such/file.json", "--source_platform", "azure", "--target_platform", "vertex"]).0, 3);
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Secrets in environment variables stay hidden
#[test]
// Define the test - Purpose: convert hides values unless asked, and report never prints them
fn environment_values_are_hidden_by_default() {
    // Write inputs with a secret - Purpose: One per platform shape
    let azure = write_file("env.yaml", "environment_variables:\n  API_TOKEN: hunter2\n");
    // Write the KServe shape - Purpose: A list of name and value pairs
    let kserve = write_file("env.json", r#"{"spec":{"predictor":{"model":{"env":[{"name":"API_TOKEN","value":"hunter2"}]}}}}"#);
    // For each shape - Purpose: Both are protected
    for (path, source) in [(&azure, "azure"), (&kserve, "kserve")] {
        // Convert by default - Purpose: Values hidden, names kept
        let (_, hidden, _) = run(&["convert", "--input", path, "--source_platform", source, "--target_platform", "vertex"]);
        // Check - Purpose: No secret
        assert!(!hidden.contains("hunter2") && hidden.contains("API_TOKEN") && hidden.contains("(hidden)"), "{hidden}");
        // Convert with the flag - Purpose: The user may ask
        let (_, shown, _) = run(&["convert", "--input", path, "--source_platform", source, "--target_platform", "vertex", "--show_environment_values"]);
        // Check - Purpose: Value present
        assert!(shown.contains("hunter2"));
        // Run report - Purpose: Never values
        let (_, text, _) = run(&["report", "--input", path, "--source_platform", source, "--target_platform", "vertex"]);
        // Check - Purpose: No secret
        assert!(!text.contains("hunter2"));
    // End of the loop - Purpose: Both checked
    }
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: The neutral description lists concepts
#[test]
// Define the test - Purpose: convert prints neutral fields with indexed paths
fn convert_prints_neutral_description() {
    // Write two variants - Purpose: Indexes must tell them apart
    let path = write_file("two.json", r#"{"ProductionVariants":[{"InstanceType":"ml.m5.large"},{"InstanceType":"ml.c5.large"}]}"#);
    // Convert - Purpose: Get the neutral description
    let (code, out, _) = run(&["convert", "--input", &path, "--source_platform", "sagemaker", "--target_platform", "kserve"]);
    // Parse it - Purpose: Inspect fields
    let value: Value = serde_json::from_str(&out).unwrap();
    // Check the second field and the losses - Purpose: Concept, path, value
    assert_eq!((code, &value["neutral"]["fields"][1], value["losses"].as_array().unwrap().len()),
        // Compare with the expected values - Purpose: Code, second field, and loss count
        (1, &serde_json::json!({"concept":"instance_type","source_path":"ProductionVariants[1].InstanceType","value":"ml.c5.large"}), 2));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Every loss carries its citation
#[test]
// Define the test - Purpose: Non-unknown losses give source and target addresses
fn losses_carry_citations() {
    // Write one field - Purpose: An approximate mapping
    let path = write_file("cite.json", r#"{"instance_type":"Standard_DS3_v2"}"#);
    // Run the report - Purpose: Get content
    let (_, value) = report(&path, "azure", "sagemaker");
    // Read the entry - Purpose: Inspect it
    let entry = loss(&value, "instance_type");
    // Check both addresses - Purpose: Vendor pages
    assert!(entry["source_citation_url"].as_str().unwrap().starts_with("https://learn.microsoft.com/") && entry["target_citation_url"].as_str().unwrap().starts_with("https://docs.aws.amazon.com/"), "{entry}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Ignored markers are listed
#[test]
// Define the test - Purpose: Format markers are shown but not judged
fn ignored_fields_are_listed() {
    // Write a KServe document - Purpose: With markers
    let path = write_file("marker.yaml", "apiVersion: serving.kserve.io/v1beta1\nkind: InferenceService\nspec:\n  predictor:\n    maxReplicas: 2\n");
    // Run the report - Purpose: Get content
    let (code, value) = report(&path, "kserve", "sagemaker");
    // Check counts - Purpose: Two ignored, one judged
    assert_eq!((code, value["ignored_fields"].as_array().unwrap().len(), value["fields_total"].as_u64()), (0, 2, Some(3)));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: The report file and text output work
#[test]
// Define the test - Purpose: --report_file writes JSON and text output names the fields
fn report_file_and_text_output() {
    // Write an input - Purpose: One approximate field
    let path = write_file("file.json", r#"{"instance_type":"a"}"#);
    // Name the output - Purpose: Beside the input
    let target = format!("{path}.loss.json");
    // Run with both options - Purpose: Text on screen, JSON in the file
    let (code, out, _) = run(&["report", "--input", &path, "--source_platform", "azure", "--target_platform", "vertex", "--report_file", &target, "--output_format", "text"]);
    // Read the file - Purpose: Check its content
    let written: Value = serde_json::from_slice(&std::fs::read(&target).unwrap()).unwrap();
    // Check both - Purpose: Same result in two forms
    assert!(code == 1 && out.contains("approximate") && out.contains("instance_type") && written["summary"]["approximate"] == 1, "{out}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: The input file is never overwritten
#[test]
// Define the test - Purpose: A report file equal to the input is refused
fn report_file_equal_to_input_is_refused() {
    // Write an input - Purpose: It must survive
    let path = write_file("keep.json", r#"{"instance_type":"a"}"#);
    // Ask to write over it - Purpose: Expect refusal
    let (code, _, _) = run(&["report", "--input", &path, "--source_platform", "azure", "--target_platform", "vertex", "--report_file", &path]);
    // Check the code and the file - Purpose: Unchanged
    assert_eq!((code, std::fs::read_to_string(&path).unwrap()), (2, String::from(r#"{"instance_type":"a"}"#)));
// End of the test - Purpose: Close it
}

// Define a function called default_table with no parameters - Purpose: Load the shipped table as JSON
fn default_table() -> Value {
    // Parse the shipped file - Purpose: Tests edit copies of it
    serde_json::from_str(include_str!("../mappings/default_mapping.json")).unwrap()
// End of the function - Purpose: Close the helper
}

// Define a function called validate with a table - Purpose: Run validate on an edited copy
fn validate(name: &str, table: &Value) -> (i32, String) {
    // Write the copy - Purpose: The command reads files
    let path = write_file(name, &table.to_string());
    // Run validate - Purpose: Get code and messages
    let (code, out, err) = run(&["validate", "--mapping", &path]);
    // Return code and all text - Purpose: Assert on messages
    (code, out + &err)
// End of the function - Purpose: Close the helper
}

// Mark the next function as a test - Purpose: The shipped table is valid
#[test]
// Define the test - Purpose: validate passes on the built-in table
fn shipped_table_validates() {
    // Validate it unchanged - Purpose: Expect success
    let (code, text) = validate("good.json", &default_table());
    // Check the code - Purpose: Valid
    assert_eq!(code, 0, "{text}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Entries without citations are refused
#[test]
// Define the test - Purpose: Removing or breaking any citation or structure fails validation
fn broken_tables_are_refused() {
    // Name the edit type - Purpose: Keep the list readable
    type Edit = Box<dyn Fn(&mut Value)>;
    // Define the edits - Purpose: Each breaks one rule
    let edits: Vec<(&str, Edit)> = vec![
        // Break the rule called no_source_citation - Purpose: The table must be refused
        ("no_source_citation", Box::new(|t| { t["platforms"]["azure"]["fields"][0].as_object_mut().unwrap().remove("citation"); })),
        // Break the rule called no_target_citation - Purpose: The table must be refused
        ("no_target_citation", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["targets"]["vertex"].as_object_mut().unwrap().remove("citation"); })),
        // Break the rule called unlisted_citation - Purpose: The table must be refused
        ("unlisted_citation", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["citation"] = "made_up".into(); })),
        // Break the rule called missing_target - Purpose: The table must be refused
        ("missing_target", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["targets"].as_object_mut().unwrap().remove("vertex"); })),
        // Break the rule called bad_verdict - Purpose: The table must be refused
        ("bad_verdict", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["targets"]["vertex"]["verdict"] = "close".into(); })),
        // Break the rule called bad_url - Purpose: The table must be refused
        ("bad_url", Box::new(|t| { t["sources"][0]["url"] = "http://x".into(); })),
        // Break the rule called bad_date - Purpose: The table must be refused
        ("bad_date", Box::new(|t| { t["sources"][0]["opened_on"] = "yesterday".into(); })),
        // Break the rule called duplicate_source - Purpose: The table must be refused
        ("duplicate_source", Box::new(|t| { let s = t["sources"][0].clone(); t["sources"].as_array_mut().unwrap().push(s); })),
        // Break the rule called duplicate_path - Purpose: The table must be refused
        ("duplicate_path", Box::new(|t| { let f = t["platforms"]["azure"]["fields"][0].clone(); t["platforms"]["azure"]["fields"].as_array_mut().unwrap().push(f); })),
        // Break the rule called nested_path - Purpose: The table must be refused
        ("nested_path", Box::new(|t| { let mut f = t["platforms"]["azure"]["fields"][0].clone(); f["path"] = "name.inner".into(); t["platforms"]["azure"]["fields"].as_array_mut().unwrap().push(f); })),
        // Break the rule called bad_concept - Purpose: The table must be refused
        ("bad_concept", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["concept"] = "Bad Name".into(); })),
        // Break the rule called exact_without_path - Purpose: The table must be refused
        ("exact_without_path", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["targets"]["vertex"].as_object_mut().unwrap().remove("target_path"); })),
        // Break the rule called unknown_key - Purpose: The table must be refused
        ("unknown_key", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["targets"]["vertex"]["target_minimun"] = 1.into(); })),
        // Break the rule called bad_bound - Purpose: The table must be refused
        ("bad_bound", Box::new(|t| { t["platforms"]["azure"]["fields"][0]["targets"]["vertex"]["target_minimum"] = "one".into(); })),
    ];
    // For each edit - Purpose: Every one must fail
    for (name, edit) in edits {
        // Copy the table - Purpose: Start fresh
        let mut table = default_table();
        // Break it - Purpose: Apply the edit
        edit(&mut table);
        // Validate - Purpose: Expect exit code two
        let (code, text) = validate(&format!("{name}.json"), &table);
        // Check the code - Purpose: Refused
        assert_eq!(code, 2, "{name}: {text}");
    // End of the loop - Purpose: All edits checked
    }
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: A replacement table is used and checked
#[test]
// Define the test - Purpose: --mapping changes verdicts, and an invalid table stops the run
fn replacement_table_is_used() {
    // Copy the table and mark one mapping unknown - Purpose: A visible change
    let mut table = default_table();
    // Find the instance type entry - Purpose: Edit its Vertex AI verdict
    let entry = table["platforms"]["azure"]["fields"].as_array_mut().unwrap().iter_mut().find(|f| f["path"] == "instance_type").unwrap();
    // Replace the verdict - Purpose: Unknown needs no citation
    entry["targets"]["vertex"] = serde_json::json!({"verdict":"unknown"});
    // Write the table and an input - Purpose: Files for the run
    let mapping = write_file("replacement.json", &table.to_string());
    // Write the input - Purpose: One field
    let input = write_file("replacement_input.json", r#"{"instance_type":"a"}"#);
    // Run the report - Purpose: Use the replacement
    let (code, out, _) = run(&["report", "--input", &input, "--source_platform", "azure", "--target_platform", "vertex", "--mapping", &mapping]);
    // Check the verdict - Purpose: Unknown but mapped gives one
    assert!(code == 1 && serde_json::from_str::<Value>(&out).unwrap()["summary"]["unknown"] == 1, "{code} {out}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Published schemas match real documents
#[test]
// Define the test - Purpose: Table, report, and convert output satisfy their schemas
fn documents_match_schemas() {
    // Define a function called check with a schema and a value - Purpose: One check for all
    fn check(schema: &str, value: &Value) {
        // Compile the schema - Purpose: It must itself be sound
        let validator = jsonschema::validator_for(&serde_json::from_str(schema).unwrap()).unwrap();
        // Validate the value - Purpose: Report the first fault
        if let Err(error) = validator.validate(value) { panic!("{error}") }
    // End of the function - Purpose: Close the check
    }
    // Check the table - Purpose: The shipped file
    check(include_str!("../schemas/mapping_table.schema.json"), &default_table());
    // Write an input with every kind of entry - Purpose: Ignored, unmapped, and lossy
    let path = write_file("schema.json", r#"{"$schema":"x","instance_type":"a","instance_count":2,"zzz":1}"#);
    // Run the report - Purpose: Get content
    let (_, value) = report(&path, "azure", "vertex");
    // Check the report - Purpose: Matches
    check(include_str!("../schemas/loss_report.schema.json"), &value);
    // Run convert - Purpose: Get the neutral form
    let (_, out, _) = run(&["convert", "--input", &path, "--source_platform", "azure", "--target_platform", "vertex"]);
    // Check it - Purpose: Matches
    check(include_str!("../schemas/convert_output.schema.json"), &serde_json::from_str(&out).unwrap());
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Secrets nested inside larger fields stay hidden too
#[test]
// Define the test - Purpose: A transformer or canary container can carry environment variables
fn nested_environment_values_are_hidden() {
    // Write a secret inside a transformer - Purpose: The whole transformer is one field
    let path = write_file("nested.json", r#"{"spec":{"transformer":{"containers":[{"name":"t","env":[{"name":"API_TOKEN","value":"hunter2"}]}]}}}"#);
    // Convert - Purpose: Values are shown for the transformer but not for its variables
    let (_, out, _) = run(&["convert", "--input", &path, "--source_platform", "kserve", "--target_platform", "azure"]);
    // Check - Purpose: No secret, name kept
    assert!(!out.contains("hunter2") && out.contains("API_TOKEN"), "{out}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: A setting with a counterpart elsewhere must not be called none
#[test]
// Define the test - Purpose: Concurrency and serverless settings have documented near counterparts
fn near_counterparts_are_not_reported_as_none() {
    // Write one serverless variant - Purpose: Three settings
    let serverless = write_file("serverless.json", r#"{"ProductionVariants":[{"ServerlessConfig":{"MaxConcurrency":5,"MemorySizeInMB":2048,"ProvisionedConcurrency":1}}]}"#);
    // Write an Azure ML concurrency setting - Purpose: One setting
    let concurrency = write_file("concurrency.json", r#"{"request_settings":{"max_concurrent_requests_per_instance":4},"code_configuration":{"code":"x"}}"#);
    // Run both - Purpose: Get the counts
    let ((_, first), (_, second)) = (report(&serverless, "sagemaker", "azure"), report(&concurrency, "azure", "sagemaker"));
    // Check the verdicts - Purpose: Approximate, or unknown where no page settles it
    assert_eq!((first["summary"]["approximate"].as_u64(), loss(&second, "request_settings.max_concurrent_requests_per_instance")["verdict"].as_str(), loss(&second, "code_configuration")["verdict"].as_str()), (Some(3), Some("approximate"), Some("unknown")));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Exports from a running service must not fail on fields the service added
#[test]
// Define the test - Purpose: Service set fields of SageMaker and Kubernetes are ignored and listed
fn service_set_fields_are_ignored() {
    // Write a SageMaker describe answer - Purpose: It carries an address and a time
    let sagemaker = write_file("described.json", r#"{"EndpointConfigArn":"x","CreationTime":1,"KmsKeyId":"k"}"#);
    // Write a Kubernetes export - Purpose: It carries server metadata
    let kserve = write_file("exported.yaml", "metadata:\n  uid: u\n  resourceVersion: '1'\n  generation: 2\n  creationTimestamp: t\n  managedFields: []\n  selfLink: s\nspec:\n  predictor:\n    maxReplicas: 1\n");
    // Run both - Purpose: Count the ignored fields
    let ((_, first), (second_code, second)) = (report(&sagemaker, "sagemaker", "vertex"), report(&kserve, "kserve", "vertex"));
    // Check - Purpose: Nothing unmapped
    assert_eq!((first["summary"]["ignored"].as_u64(), first["summary"]["unmapped"].as_u64(), second_code, second["summary"]["ignored"].as_u64()), (Some(2), Some(0), 0, Some(6)));
// End of the test - Purpose: Close it
}
