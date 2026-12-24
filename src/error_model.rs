// Derive the printing and copying helpers for the error kinds - Purpose: Tests and callers compare and print kinds
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the list of error kinds - Purpose: Each kind fixes one exit code so scripts can tell failures apart
pub enum ErrorKind {
    // The configuration or a schema is wrong - Purpose: Exit code two
    ConfigurationOrSchema,
    // An input or output cannot be used - Purpose: Exit code three
    Unreadable,
    // The program itself failed - Purpose: Exit code four
    Internal,
// End of the error kinds - Purpose: Close the list
}

// Derive the printing and copying helpers for errors - Purpose: Tests print and clone errors
#[derive(Debug, Clone, PartialEq, Eq)]
// Define the error carried through the library - Purpose: One shape holds the kind and a message for the user
pub struct ToolError {
    // The kind of failure - Purpose: Chooses the exit code
    pub kind: ErrorKind,
    // The message - Purpose: Tells the user what to fix
    pub message: String,
// End of the error shape - Purpose: Close the definition
}

// Group the constructors of the error - Purpose: Keep call sites short and uniform
impl ToolError {
    // Define a function called error_model_schema with parameter message - Purpose: Build a configuration or schema error
    pub fn error_model_schema(message: impl Into<String>) -> ToolError {
        // Return the new error - Purpose: Carry the message with its kind
        ToolError { kind: ErrorKind::ConfigurationOrSchema, message: message.into() }
    // End of the function - Purpose: Close the constructor
    }
    // Define a function called error_model_unreadable with parameter message - Purpose: Build an unreadable input error
    pub fn error_model_unreadable(message: impl Into<String>) -> ToolError {
        // Return the new error - Purpose: Carry the message with its kind
        ToolError { kind: ErrorKind::Unreadable, message: message.into() }
    // End of the function - Purpose: Close the constructor
    }
    // Define a function called error_model_exit_code with no parameters - Purpose: Turn the kind into the process exit code
    pub fn error_model_exit_code(&self) -> i32 {
        // Conditional block: choose by kind - Purpose: Each kind has its own code
        match self.kind {
            // Configuration or schema - Purpose: Code two
            ErrorKind::ConfigurationOrSchema => 2,
            // Unreadable - Purpose: Code three
            ErrorKind::Unreadable => 3,
            // Internal - Purpose: Code four
            ErrorKind::Internal => 4,
        // End of the choice - Purpose: Close the match
        }
    // End of the function - Purpose: Close the lookup
    }
// End of the constructors - Purpose: Close the group
}
