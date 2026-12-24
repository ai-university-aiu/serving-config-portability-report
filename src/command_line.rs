// Import the document reader - Purpose: Inputs and tables are documents
use crate::document_reader::document_reader_read;
// Import the error type - Purpose: Failures carry exit codes
use crate::error_model::ToolError;
// Import the analysis builder - Purpose: The core work
use crate::loss_report::loss_report_build;
// Import the table loader - Purpose: Built-in or replacement
use crate::mapping_table::{mapping_table_from_value, MappingTable, MAPPING_TABLE_DEFAULT};
// Import the renderers - Purpose: JSON and text
use crate::report_writer::{report_writer_json, report_writer_text};
// Import the storage operations - Purpose: Commands read and write through them
use crate::storage_adapter::StorageAdapter;
// Import the argument parsing tools - Purpose: Declarative options
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the writing trait - Purpose: Output goes to any writer
use std::io::Write;

// Set the default input size limit - Purpose: One mebibyte is far above any endpoint configuration
pub const COMMAND_LINE_MAXIMUM_INPUT_BYTES: u64 = 1_048_576;

// Derive the parser - Purpose: Read the command line
#[derive(Parser)]
// Describe the program - Purpose: Shown in help
#[command(name = "serving_config_portability_report", version, about = "Reports which model serving settings carry over between platforms")]
// Define the top level - Purpose: One subcommand
struct CommandLine {
    // The subcommand - Purpose: What to do
    #[command(subcommand)]
    // The chosen command - Purpose: Holds its options
    command: Command,
// End of the top level - Purpose: Close it
}

// Derive the subcommand parser - Purpose: Three commands
#[derive(Subcommand)]
// Use snake_case names for the commands - Purpose: The naming rule
#[command(rename_all = "snake_case")]
// Define the commands - Purpose: As specified
enum Command {
    // Print the neutral description and losses - Purpose: The convert command
    Convert(Selection),
    // Print the loss report - Purpose: The report command
    Report {
        // The shared options - Purpose: Same as convert
        #[command(flatten)]
        // The selection - Purpose: Input and platforms
        selection: Selection,
        // Where to save the JSON report - Purpose: Optional file
        #[arg(long = "report_file")]
        // The location - Purpose: Local or cloud
        report_file: Option<String>,
    // End of the report options - Purpose: Close it
    },
    // Check a mapping table - Purpose: The validate command
    Validate {
        // The table location - Purpose: Required
        #[arg(long)]
        // The location text - Purpose: Local or cloud
        mapping: String,
        // The size limit - Purpose: Same default as inputs
        #[arg(long = "maximum_input_bytes", default_value_t = COMMAND_LINE_MAXIMUM_INPUT_BYTES)]
        // The limit - Purpose: Bytes
        maximum_input_bytes: u64,
    // End of the validate options - Purpose: Close it
    },
// End of the commands - Purpose: Close it
}

// Derive the value parser for platforms - Purpose: Only four names are accepted
#[derive(Clone, Copy, PartialEq, ValueEnum)]
// Define the platforms - Purpose: Source and target choices
enum Platform { Sagemaker, Vertex, Azure, Kserve }

// Group the platform helpers - Purpose: One name mapping
impl Platform {
    // Define a function called command_line_platform_name - Purpose: The table spelling
    fn command_line_platform_name(self) -> &'static str {
        // Choose the word - Purpose: One per platform
        match self { Platform::Sagemaker => "sagemaker", Platform::Vertex => "vertex", Platform::Azure => "azure", Platform::Kserve => "kserve" }
    // End of the function - Purpose: Close it
    }
// End of the helpers - Purpose: Close it
}

// Derive the value parser for output formats - Purpose: Two forms
#[derive(Clone, Copy, PartialEq, ValueEnum)]
// Define the formats - Purpose: JSON by default
enum OutputFormat { Json, Text }

// Derive the shared option parser - Purpose: convert and report agree
#[derive(Args)]
// Define the shared options - Purpose: Input, platforms, and settings
struct Selection {
    // The input location - Purpose: Required
    #[arg(long)]
    // The location text - Purpose: Local or cloud
    input: String,
    // The platform the input is written for - Purpose: Required
    #[arg(long = "source_platform", value_enum)]
    // The source - Purpose: Chosen name
    source_platform: Platform,
    // The platform to compare against - Purpose: Required
    #[arg(long = "target_platform", value_enum)]
    // The target - Purpose: Chosen name
    target_platform: Platform,
    // A replacement mapping table - Purpose: Optional
    #[arg(long)]
    // The location text - Purpose: Local or cloud
    mapping: Option<String>,
    // The screen output form - Purpose: Optional
    #[arg(long = "output_format", value_enum, default_value = "json")]
    // The form - Purpose: Chosen
    output_format: OutputFormat,
    // Show environment variable values - Purpose: Off by default
    #[arg(long = "show_environment_values")]
    // The switch - Purpose: Chosen
    show_environment_values: bool,
    // The size limit - Purpose: Changeable
    #[arg(long = "maximum_input_bytes", default_value_t = COMMAND_LINE_MAXIMUM_INPUT_BYTES)]
    // The limit - Purpose: Bytes
    maximum_input_bytes: u64,
// End of the shared options - Purpose: Close it
}

// Define a function called command_line_load_table with storage, an optional location, and a limit - Purpose: Get the table to use
fn command_line_load_table(storage: &dyn StorageAdapter, location: Option<&str>, maximum_bytes: u64) -> Result<MappingTable, ToolError> {
    // Read the bytes - Purpose: From the location or the built-in text
    let (bytes, name) = match location {
        // A replacement table - Purpose: Read it
        Some(location) => (storage.storage_adapter_read(location, maximum_bytes)?, location),
        // The built-in table - Purpose: No file needed
        None => (MAPPING_TABLE_DEFAULT.as_bytes().to_vec(), "default_mapping.json"),
    // End of the choice - Purpose: Close it
    };
    // Parse and check - Purpose: The same rules for both
    mapping_table_from_value(&document_reader_read(&bytes, name)?)
// End of the function - Purpose: Close it
}

// Define a function called command_line_same_file with two locations - Purpose: Detect overwriting an input
fn command_line_same_file(first: &str, second: &str) -> bool {
    // Compare the text, then the resolved paths - Purpose: Catch different spellings of one file
    first == second || matches!((std::fs::canonicalize(first), std::fs::canonicalize(second)), (Ok(a), Ok(b)) if a == b)
// End of the function - Purpose: Close it
}

// Define a function called command_line_run with the command, storage, and output - Purpose: Do one command
fn command_line_run(command: Command, storage: &dyn StorageAdapter, out: &mut dyn Write) -> Result<i32, ToolError> {
    // Define the print failure - Purpose: A closed pipe is an unusable location
    let failed = |error: std::io::Error| ToolError::error_model_unreadable(format!("cannot write the output: {error}"));
    // Conditional block: separate validate from the analysis commands - Purpose: Different inputs
    let (selection, report_file, convert) = match command {
        // Validate - Purpose: Load the table and report success
        Command::Validate { mapping, maximum_input_bytes } => {
            // Load and check - Purpose: Errors return early
            let table = command_line_load_table(storage, Some(&mapping), maximum_input_bytes)?;
            // Print the confirmation - Purpose: Name the version
            writeln!(out, "valid mapping table, version {} dated {}", table.mapping_version, table.mapping_date).map_err(failed)?;
            // Return success - Purpose: Code zero
            return Ok(0);
        // End of validate - Purpose: Close it
        }
        // Convert - Purpose: Analyse and print the neutral form
        Command::Convert(selection) => (selection, None, true),
        // Report - Purpose: Analyse and print the losses
        Command::Report { selection, report_file } => (selection, report_file, false),
    // End of the choice - Purpose: Close it
    };
    // Conditional block: platforms must differ - Purpose: Nothing to port otherwise
    if selection.source_platform == selection.target_platform {
        // Return the error - Purpose: Configuration error
        return Err(ToolError::error_model_schema("source_platform and target_platform must differ"));
    // End of the check - Purpose: They differ
    }
    // Conditional block: protect inputs from the report file - Purpose: Never destroy an input
    if let Some(target) = &report_file {
        // Compare with both inputs - Purpose: Refuse either
        if command_line_same_file(target, &selection.input) || selection.mapping.as_deref().is_some_and(|m| command_line_same_file(target, m)) {
            // Return the error - Purpose: Configuration error
            return Err(ToolError::error_model_schema("report_file must not be an input file"));
        // End of the comparison - Purpose: Distinct
        }
    // End of the check - Purpose: Safe to write
    }
    // Load the table - Purpose: A bad table stops before the input is read
    let table = command_line_load_table(storage, selection.mapping.as_deref(), selection.maximum_input_bytes)?;
    // Read the input - Purpose: Bounded by the limit
    let bytes = storage.storage_adapter_read(&selection.input, selection.maximum_input_bytes)?;
    // Parse it - Purpose: Strict reading
    let document = document_reader_read(&bytes, &selection.input)?;
    // Analyse it - Purpose: Judge every field
    let analysis = loss_report_build(&table, &document, selection.source_platform.command_line_platform_name(), selection.target_platform.command_line_platform_name(), selection.show_environment_values)?;
    // Conditional block: save the report first - Purpose: A failed write must not look like success
    if let Some(target) = &report_file { storage.storage_adapter_write(target, report_writer_json(&analysis.report).as_bytes())?; }
    // Render the screen output - Purpose: By command and format
    let text = match (convert, selection.output_format) {
        // Convert as JSON - Purpose: Neutral description and losses
        (true, OutputFormat::Json) => report_writer_json(&serde_json::json!({"neutral": analysis.neutral, "losses": analysis.report["losses"]})),
        // Report as JSON - Purpose: The full report
        (false, OutputFormat::Json) => report_writer_json(&analysis.report),
        // Either as text - Purpose: The short form
        (_, OutputFormat::Text) => report_writer_text(&analysis.report),
    // End of the choice - Purpose: Close it
    };
    // Print it - Purpose: To standard output
    out.write_all(text.as_bytes()).map_err(failed)?;
    // Return the gate result - Purpose: Zero, one, or two
    Ok(analysis.exit_code)
// End of the function - Purpose: Close it
}

// Define a function called command_line_execute - Purpose: Run one command and return its exit code
pub fn command_line_execute(argv: &[String], storage: &dyn StorageAdapter, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // Conditional block: parse the arguments - Purpose: Help and version succeed, mistakes give two
    let parsed = match CommandLine::try_parse_from(argv) {
        // Sound arguments - Purpose: Continue
        Ok(parsed) => parsed,
        // Help, version, or a mistake - Purpose: Print the text
        Err(error) => {
            // Choose the stream and code - Purpose: Help goes to standard output
            let (stream, code): (&mut dyn Write, i32) = if error.use_stderr() { (err, 2) } else { (out, 0) };
            // Print the message - Purpose: Ignore a closed stream
            let _ = write!(stream, "{error}");
            // Return the code - Purpose: Done
            return code;
        // End of the failure arm - Purpose: Close it
        }
    // End of the choice - Purpose: Close it
    };
    // Conditional block: run and translate errors - Purpose: One place prints failures
    match command_line_run(parsed.command, storage, out) {
        // Success or findings - Purpose: Use the code
        Ok(code) => code,
        // A failure - Purpose: Print and use its code
        Err(error) => {
            // Print the message - Purpose: Tell the user
            let _ = writeln!(err, "serving_config_portability_report: {}", error.message);
            // Return the code - Purpose: From the error kind
            error.error_model_exit_code()
        // End of the failure arm - Purpose: Close it
        }
    // End of the choice - Purpose: Close it
    }
// End of the function - Purpose: Close it
}
