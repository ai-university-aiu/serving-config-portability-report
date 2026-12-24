// Bring in the shared helpers - Purpose: One way to run the command
mod common;
// Import the runner - Purpose: Pass a fake adapter
use common::run_with;
// Import the error type - Purpose: The fake can fail
use serving_config_portability_report::error_model::ToolError;
// Import the storage trait - Purpose: The fake implements it
use serving_config_portability_report::storage_adapter::StorageAdapter;
// Import the cell type - Purpose: Record calls without mutability
use std::cell::RefCell;

// Define the recording fake - Purpose: Observe the conversation with storage
struct RecordingStorage {
    // The calls made - Purpose: Assert on order and arguments
    calls: RefCell<Vec<String>>,
    // The bytes to serve - Purpose: Stand in for a file
    content: Result<Vec<u8>, ToolError>,
    // Whether writing fails - Purpose: Test the failure path
    write_fails: bool,
// End of the fake's fields - Purpose: Close it
}

// Implement the storage trait for the fake - Purpose: The program cannot tell the difference
impl StorageAdapter for RecordingStorage {
    // Record a read - Purpose: Keep the location and limit
    fn storage_adapter_read(&self, location: &str, maximum_bytes: u64) -> Result<Vec<u8>, ToolError> {
        // Note the call - Purpose: For assertions
        self.calls.borrow_mut().push(format!("read {location} {maximum_bytes}"));
        // Answer with the prepared content - Purpose: No real file
        self.content.clone()
    // End of the read - Purpose: Close it
    }
    // Record a write - Purpose: Keep the location
    fn storage_adapter_write(&self, location: &str, _bytes: &[u8]) -> Result<(), ToolError> {
        // Note the call - Purpose: For assertions
        self.calls.borrow_mut().push(format!("write {location}"));
        // Conditional block: fail when asked - Purpose: Simulate a full disk or denied bucket
        if self.write_fails { Err(ToolError::error_model_unreadable("denied")) } else { Ok(()) }
    // End of the write - Purpose: Close it
    }
// End of the implementation - Purpose: Close the fake
}

// Define a function called fake with content and a write flag - Purpose: Build the fake briefly
fn fake(content: Result<&str, ToolError>, write_fails: bool) -> RecordingStorage {
    // Build it - Purpose: Empty call list
    RecordingStorage { calls: RefCell::new(Vec::new()), content: content.map(|t| t.as_bytes().to_vec()), write_fails }
// End of the function - Purpose: Close the helper
}

// Mark the next function as a test - Purpose: Cloud addresses pass through untouched
#[test]
// Define the test - Purpose: report reads once with the default limit and writes once
fn report_reads_once_then_writes_once() {
    // Prepare the fake - Purpose: One exact field
    let storage = fake(Ok("instance_count: 2\n"), false);
    // Run with cloud style addresses - Purpose: The core must not interpret them
    let (code, _, _) = run_with(&storage, &["report", "--input", "s3://b/in.yaml", "--source_platform", "azure", "--target_platform", "vertex", "--report_file", "gs://b/out.json"]);
    // Check the conversation - Purpose: Read then write
    assert_eq!((code, storage.calls.into_inner()), (0, vec![String::from("read s3://b/in.yaml 1048576"), String::from("write gs://b/out.json")]));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Read failures become exit code three
#[test]
// Define the test - Purpose: No write follows a failed read
fn failed_read_writes_nothing() {
    // Prepare a failing fake - Purpose: The read fails
    let storage = fake(Err(ToolError::error_model_unreadable("gone")), false);
    // Run - Purpose: Expect code three
    let (code, out, _) = run_with(&storage, &["report", "--input", "x.json", "--source_platform", "azure", "--target_platform", "vertex", "--report_file", "y.json"]);
    // Check - Purpose: One call only
    assert_eq!((code, out.as_str(), storage.calls.into_inner().len()), (3, "", 1));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Write failures are not hidden
#[test]
// Define the test - Purpose: A failed write gives exit code three
fn failed_write_exits_three() {
    // Prepare a fake that refuses writes - Purpose: Simulate denial
    let storage = fake(Ok(r#"{"instance_count":1}"#), true);
    // Run - Purpose: Expect code three
    let (code, _, err) = run_with(&storage, &["report", "--input", "x.json", "--source_platform", "azure", "--target_platform", "vertex", "--report_file", "y.json"]);
    // Check - Purpose: The message is shown
    assert!(code == 3 && err.contains("denied"), "{code} {err}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Bad arguments never touch storage
#[test]
// Define the test - Purpose: An unknown platform is refused before reading
fn bad_platform_makes_no_call() {
    // Prepare the fake - Purpose: Content is irrelevant
    let storage = fake(Ok("{}"), false);
    // Run with a wrong platform - Purpose: Expect code two
    let (code, _, _) = run_with(&storage, &["report", "--input", "x.json", "--source_platform", "heroku", "--target_platform", "vertex"]);
    // Check - Purpose: No call
    assert_eq!((code, storage.calls.into_inner().len()), (2, 0));
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: The mapping table is read before the input
#[test]
// Define the test - Purpose: A bad table stops the run before the input is read
fn bad_table_is_read_first_and_stops() {
    // Prepare a fake serving an empty object - Purpose: An invalid table
    let storage = fake(Ok("{}"), false);
    // Run with a mapping option - Purpose: Expect code two
    let (code, _, _) = run_with(&storage, &["report", "--input", "x.json", "--source_platform", "azure", "--target_platform", "vertex", "--mapping", "abfss://c/m.json"]);
    // Check - Purpose: Only the table was read
    assert_eq!((code, storage.calls.into_inner()), (2, vec![String::from("read abfss://c/m.json 1048576")]));
// End of the test - Purpose: Close it
}
