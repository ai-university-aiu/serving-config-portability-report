// Import the entry point and the local adapter - Purpose: Tests drive the real command
use serving_config_portability_report::command_line::command_line_execute;
// Import the storage trait and local adapter - Purpose: Some tests pass their own adapter
use serving_config_portability_report::storage_adapter::{LocalStorage, StorageAdapter};

// Define a function called run_with with an adapter and arguments - Purpose: Capture code, output, and error text
pub fn run_with(storage: &dyn StorageAdapter, arguments: &[&str]) -> (i32, String, String) {
    // Build the argument list with the program name first - Purpose: Match how the shell calls the program
    let mut argv = vec![String::from("serving_config_portability_report")];
    // Append the given arguments - Purpose: Complete the list
    argv.extend(arguments.iter().map(|a| a.to_string()));
    // Create the output buffers - Purpose: Collect what would be printed
    let (mut out, mut err) = (Vec::new(), Vec::new());
    // Run the command - Purpose: Exercise the real code
    let code = command_line_execute(&argv, storage, &mut out, &mut err);
    // Return the results as text - Purpose: Easy to assert on
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
// End of the function - Purpose: Close the helper
}

// Allow this helper to be unused in some test files - Purpose: Each file picks what it needs
#[allow(dead_code)]
// Define a function called run with arguments - Purpose: Use local files
pub fn run(arguments: &[&str]) -> (i32, String, String) {
    // Run with the local adapter - Purpose: The default path
    run_with(&LocalStorage, arguments)
// End of the function - Purpose: Close the helper
}
