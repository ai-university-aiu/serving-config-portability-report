// Import the value type - Purpose: Render documents
use serde_json::Value;

// Define a function called report_writer_json with parameter value - Purpose: Stable indented JSON
pub fn report_writer_json(value: &Value) -> String {
    // Render with a final newline - Purpose: Friendly to shells
    format!("{value:#}\n")
// End of the function - Purpose: Close it
}

// Define a function called report_writer_clean with parameter text - Purpose: Keep control characters off the terminal
fn report_writer_clean(text: &str) -> String {
    // Escape control characters - Purpose: Input keys are untrusted
    text.chars().map(|c| if c.is_control() { c.escape_default().to_string() } else { c.to_string() }).collect()
// End of the function - Purpose: Close it
}

// Define a function called report_writer_text with the report - Purpose: A short form for people
pub fn report_writer_text(report: &Value) -> String {
    // Read one text member - Purpose: Missing shows a dash
    let word = |v: &Value, key: &str| report_writer_clean(v[key].as_str().unwrap_or("-"));
    // Write the heading - Purpose: Platforms and table version
    let mut out = format!("{} to {}, mapping {} dated {}\n", word(report, "source_platform"), word(report, "target_platform"), word(report, "mapping_version"), word(report, "mapping_date"));
    // Read the counts - Purpose: One line summary
    let summary = &report["summary"];
    // Write the counts - Purpose: All six
    out.push_str(&format!("exact {}, approximate {}, none {}, unknown {}, unmapped {}, ignored {}\n", summary["exact"], summary["approximate"], summary["none"], summary["unknown"], summary["unmapped"], summary["ignored"]));
    // Loop over losses - Purpose: One line each
    for loss in report["losses"].as_array().into_iter().flatten() {
        // Choose the label - Purpose: Unmapped is called out
        let label = if loss["unmapped"] == true { "unmapped".to_string() } else { word(loss, "verdict") };
        // Write the line - Purpose: Verdict, path, counterpart, note
        out.push_str(&format!("{label}: {} -> {}: {}\n", word(loss, "source_path"), word(loss, "target_path"), word(loss, "note")));
    // End of the loop - Purpose: All losses
    }
    // Return the text - Purpose: Done
    out
// End of the function - Purpose: Close it
}
