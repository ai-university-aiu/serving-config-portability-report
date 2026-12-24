// Declare the command line module - Purpose: Parse arguments and run a command
pub mod command_line;
// Build the next item only with a cloud feature - Purpose: The default build has no network code
#[cfg(feature = "cloud_storage")]
// Declare the cloud storage module - Purpose: Reach object stores
pub mod cloud_storage;
// Declare the document reader module - Purpose: Turn bytes into values safely
pub mod document_reader;
// Declare the error module - Purpose: Errors carry exit codes
pub mod error_model;
// Declare the field walker module - Purpose: Split a document into fields
pub mod field_walker;
// Declare the loss report module - Purpose: Judge each field
pub mod loss_report;
// Declare the mapping table module - Purpose: Load and check the table
pub mod mapping_table;
// Declare the report writer module - Purpose: Render output
pub mod report_writer;
// Declare the storage adapter module - Purpose: Read and write files
pub mod storage_adapter;
