// Import the error type - Purpose: Reading and writing can fail
use crate::error_model::ToolError;
// Import the reading trait - Purpose: Read a bounded number of bytes
use std::io::Read;

// Define the storage operations the core needs - Purpose: The core never knows which platform holds a file
pub trait StorageAdapter {
    // Declare the read operation with a size limit - Purpose: Oversized inputs are refused without being loaded
    fn storage_adapter_read(&self, location: &str, maximum_bytes: u64) -> Result<Vec<u8>, ToolError>;
    // Declare the write operation - Purpose: Report files may live anywhere
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Result<(), ToolError>;
// End of the operations - Purpose: Close the trait
}

// Define a function called storage_adapter_is_cloud_address with parameter location - Purpose: Recognise the three cloud forms
pub fn storage_adapter_is_cloud_address(location: &str) -> bool {
    // Check each prefix - Purpose: Anything else is a local path
    ["gs://", "s3://", "abfss://"].iter().any(|prefix| location.starts_with(prefix))
// End of the function - Purpose: Close the check
}

// Define a function called storage_adapter_too_large with a location and a limit - Purpose: One message for oversize
pub fn storage_adapter_too_large(location: &str, maximum_bytes: u64) -> ToolError {
    // Build the unreadable error - Purpose: Name the limit and the option
    ToolError::error_model_unreadable(format!("{location} is larger than {maximum_bytes} bytes; see --maximum_input_bytes"))
// End of the function - Purpose: Close the builder
}

// Define the local file adapter - Purpose: The open source path needs no cloud
pub struct LocalStorage;

// Implement the operations for local files - Purpose: The default build uses only this
impl StorageAdapter for LocalStorage {
    // Define the local read - Purpose: Read at most one byte beyond the limit to detect oversize
    fn storage_adapter_read(&self, location: &str, maximum_bytes: u64) -> Result<Vec<u8>, ToolError> {
        // Conditional block: refuse cloud addresses - Purpose: This build cannot reach them
        if storage_adapter_is_cloud_address(location) {
            // Return the explanation - Purpose: Name the features to build with
            return Err(ToolError::error_model_unreadable(format!("{location}: cloud addresses need a build with the google_cloud, amazon_web_services, or microsoft_azure feature")));
        // End of the check - Purpose: Local paths continue
        }
        // Define the failure message builder - Purpose: Name the file and the cause
        let failed = |error: std::io::Error| ToolError::error_model_unreadable(format!("cannot read {location}: {error}"));
        // Open the file - Purpose: A missing file fails here
        let file = std::fs::File::open(location).map_err(failed)?;
        // Create the buffer - Purpose: Hold the content
        let mut bytes = Vec::new();
        // Read up to one byte past the limit - Purpose: Never load an unbounded file
        file.take(maximum_bytes.saturating_add(1)).read_to_end(&mut bytes).map_err(failed)?;
        // Conditional block: check the size - Purpose: Refuse oversized files
        if bytes.len() as u64 > maximum_bytes {
            // Return the oversize error - Purpose: Exit code three
            return Err(storage_adapter_too_large(location, maximum_bytes));
        // End of the check - Purpose: Size is acceptable
        }
        // Return the content - Purpose: Success
        Ok(bytes)
    // End of the function - Purpose: Close the read
    }
    // Define the local write - Purpose: Save the report file
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Result<(), ToolError> {
        // Conditional block: refuse cloud addresses - Purpose: This build cannot reach them
        if storage_adapter_is_cloud_address(location) {
            // Return the explanation - Purpose: Name the features to build with
            return Err(ToolError::error_model_unreadable(format!("{location}: cloud addresses need a build with a cloud feature")));
        // End of the check - Purpose: Local paths continue
        }
        // Write the file - Purpose: Report any failure as unusable location
        std::fs::write(location, bytes).map_err(|error| ToolError::error_model_unreadable(format!("cannot write {location}: {error}")))
    // End of the function - Purpose: Close the write
    }
// End of the implementation - Purpose: Close the local adapter
}
