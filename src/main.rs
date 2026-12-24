// Import the entry point - Purpose: The program only wires the library to the process
use serving_config_portability_report::command_line::command_line_execute;
// Import the storage trait - Purpose: Choose the adapter once
use serving_config_portability_report::storage_adapter::StorageAdapter;

// Define a function called main - Purpose: Run the command and exit with its code
fn main() {
    // Collect the arguments as text - Purpose: Bytes that are not text are replaced, never a crash
    let argv: Vec<String> = std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect();
    // Silence the default panic message - Purpose: No stack traces for users
    std::panic::set_hook(Box::new(|_| {}));
    // Run while catching crashes - Purpose: A defect becomes exit code four
    let code = std::panic::catch_unwind(|| {
        // Build the next line only with a cloud feature - Purpose: Serve every address form
        #[cfg(feature = "cloud_storage")]
        // Create the cloud adapter - Purpose: It also handles local paths
        let storage: Box<dyn StorageAdapter> = Box::new(serving_config_portability_report::cloud_storage::CloudStorage::cloud_storage_from_environment());
        // Build the next line only without cloud features - Purpose: Default build
        #[cfg(not(feature = "cloud_storage"))]
        // Create the local adapter - Purpose: No network code
        let storage: Box<dyn StorageAdapter> = Box::new(serving_config_portability_report::storage_adapter::LocalStorage);
        // Execute the command - Purpose: Real streams
        command_line_execute(&argv, storage.as_ref(), &mut std::io::stdout(), &mut std::io::stderr())
    // Handle a crash - Purpose: Short message and code four
    }).unwrap_or_else(|_| { eprintln!("serving_config_portability_report: internal error"); 4 });
    // Exit with the code - Purpose: Report to the shell
    std::process::exit(code);
// End of the function - Purpose: Close main
}
