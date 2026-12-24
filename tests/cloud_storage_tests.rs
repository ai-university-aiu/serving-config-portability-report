// Compile this file only with the cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the adapter and location parser - Purpose: Under test
use serving_config_portability_report::cloud_storage::{cloud_storage_parse, CloudStorage};
// Import the storage trait - Purpose: Call the operations
use serving_config_portability_report::storage_adapter::StorageAdapter;
// Import the in memory store - Purpose: Test without a network
use object_store::{memory::InMemory, ObjectStore};
// Import the shared pointer - Purpose: One store across calls
use std::sync::Arc;

// Define a function called memory with no parameters - Purpose: An adapter over one in memory store
fn memory() -> CloudStorage {
    // Create the store - Purpose: Shared between calls
    let store: Arc<dyn ObjectStore> = Arc::new(InMemory::new());
    // Return the adapter - Purpose: Every location uses the same store
    CloudStorage::cloud_storage_new(Box::new(move |_| Ok(store.clone())))
// End of the function - Purpose: Close the helper
}

// Mark the next function as a test - Purpose: Each address form is understood
#[test]
// Define the test - Purpose: Scheme, container, and key
fn addresses_are_split() {
    // Define the parts reader - Purpose: Shorten the checks
    let parts = |text: &str| cloud_storage_parse(text).map(|l| (l.scheme, l.container, l.key)).ok();
    // Define an owned triple builder - Purpose: Shorten the checks
    let triple = |a: &str, b: &str, c: &str| Some((a.to_string(), b.to_string(), c.to_string()));
    // Check the three forms - Purpose: Including the long Azure form
    assert_eq!((parts("gs://b/a/c.json"), parts("s3://b/c.yaml"), parts("abfss://box@acct.dfs.core.windows.net/d/e.json"), parts("abfss://box/e.json")),
        // Compare with the expected triples - Purpose: One per address form
        (triple("gs", "b", "a/c.json"), triple("s3", "b", "c.yaml"), triple("abfss", "box", "d/e.json"), triple("abfss", "box", "e.json")));
    // Check refusals - Purpose: Empty and dotted segments and missing parts
    for bad in ["s3://", "s3://b", "s3://b/", "s3:///k", "gs://b/a//c", "gs://b/../c", "gs://b/./c", "ftp://b/c", "abfss://@acct/c"] {
        // Refused - Purpose: Unreadable
        assert_eq!(parts(bad), None, "{bad}");
    // End of the loop - Purpose: All checked
    }
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Written bytes come back
#[test]
// Define the test - Purpose: Round trip through the store
fn write_then_read() {
    // Create the adapter - Purpose: In memory
    let storage = memory();
    // Write - Purpose: Put the object
    storage.storage_adapter_write("s3://b/k.json", b"{}").unwrap();
    // Read back - Purpose: Same bytes
    assert_eq!(storage.storage_adapter_read("s3://b/k.json", 100).unwrap(), b"{}");
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Failures are unreadable errors
#[test]
// Define the test - Purpose: Missing and oversized objects
fn missing_and_oversized_objects_fail() {
    // Create the adapter - Purpose: In memory
    let storage = memory();
    // Write ten bytes - Purpose: Larger than the limit below
    storage.storage_adapter_write("gs://b/big", b"0123456789").unwrap();
    // Read both - Purpose: Each fails with exit code three
    for location in ["gs://b/big", "gs://b/absent"] {
        // Check the code - Purpose: Unreadable
        assert_eq!(storage.storage_adapter_read(location, 5).unwrap_err().error_model_exit_code(), 3);
    // End of the loop - Purpose: Both checked
    }
// End of the test - Purpose: Close it
}

// Mark the next function as a test - Purpose: Local paths still work
#[test]
// Define the test - Purpose: The cloud adapter passes plain paths to the local one
fn local_paths_pass_through() {
    // Name a file - Purpose: Unique to this run
    let path = std::env::temp_dir().join(format!("serving_config_cloud_local_{}", std::process::id())).to_string_lossy().into_owned();
    // Write and read - Purpose: Local behaviour
    memory().storage_adapter_write(&path, b"x").unwrap();
    // Check - Purpose: On disk
    assert_eq!(std::fs::read(&path).unwrap(), b"x");
// End of the test - Purpose: Close it
}
