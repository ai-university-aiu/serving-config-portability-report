// Import the error type - Purpose: An input with no fields is refused
use crate::error_model::ToolError;
// Import the walker - Purpose: Fields come from it
use crate::field_walker::{field_walker_walk, FoundField};
// Import the table types - Purpose: Judge against cells
use crate::mapping_table::{MappingTable, Rule, Target, Verdict};
// Import the value types - Purpose: Build the output documents
use serde_json::{json, Map, Value};

// Define the text shown instead of a secret - Purpose: One spelling
const HIDDEN: &str = "(hidden)";

// Define the finished analysis - Purpose: Both commands print from it
pub struct Analysis {
    // The loss report document - Purpose: For the report command
    pub report: Value,
    // The neutral description document - Purpose: For the convert command
    pub neutral: Value,
    // The exit code - Purpose: The gate result
    pub exit_code: i32,
// End of the analysis - Purpose: Close it
}

// Define a function called loss_report_judge with a cell and a value - Purpose: Apply the documented range
pub fn loss_report_judge(target: &Target, value: &Value) -> (Verdict, String) {
    // Start from the table - Purpose: The claim and its note
    let (verdict, note) = (target.verdict, target.note.clone());
    // Note whether a range is stated - Purpose: Only then check
    let ranged = target.target_minimum.is_some() || target.target_maximum.is_some() || target.target_integer;
    // Conditional block: skip when nothing to check - Purpose: No counterpart or no range
    if !ranged || !matches!(verdict, Verdict::Exact | Verdict::Approximate) {
        // Return the table verdict - Purpose: Unchanged
        return (verdict, note);
    // End of the check - Purpose: A range applies
    }
    // Conditional block: require a number - Purpose: Text cannot be range checked
    let Some(number) = value.as_f64() else {
        // Return approximate - Purpose: Never call it exact
        return (Verdict::Approximate, format!("{note} The value is not a number, so the documented range could not be checked."));
    // End of the check - Purpose: It is a number
    };
    // Apply the unit factor - Purpose: Compare in target units
    let scaled = number * target.value_scale;
    // Allow rounding error - Purpose: Binary fractions are not exact
    let slack = 1e-9;
    // Conditional block: outside the range - Purpose: The target cannot take it
    if target.target_minimum.is_some_and(|m| scaled < m - slack) || target.target_maximum.is_some_and(|m| scaled > m + slack) {
        // Return none - Purpose: The value is lost
        return (Verdict::None, format!("{note} The value lies outside the documented range of the target."));
    // End of the check - Purpose: Inside the range
    }
    // Conditional block: whole numbers only - Purpose: A fraction would be rounded
    if target.target_integer && (scaled - scaled.round()).abs() > slack {
        // Return approximate - Purpose: Rounding is a loss
        return (Verdict::Approximate, format!("{note} The target takes whole numbers, so the value would be rounded."));
    // End of the check - Purpose: Fits
    }
    // Return the table verdict - Purpose: Unchanged
    (verdict, note)
// End of the function - Purpose: Close the judge
}

// Define a function called loss_report_hide with parameter value - Purpose: Replace every leaf with the hidden mark
fn loss_report_hide(value: &Value, keep_names: bool) -> Value {
    // Conditional block: act by kind - Purpose: Keep the shape
    match value {
        // A list of entries - Purpose: Entry names stay visible
        Value::Array(items) => Value::Array(items.iter().map(|item| loss_report_hide(item, true)).collect()),
        // An object - Purpose: Hide member values, keeping the name member of list entries
        Value::Object(object) => Value::Object(object.iter().map(|(k, v)| (k.clone(), if keep_names && k == "name" && v.is_string() { v.clone() } else { loss_report_hide(v, false) })).collect::<Map<_, _>>()),
        // A leaf - Purpose: Hide it
        _ => Value::from(HIDDEN),
    // End of the choice - Purpose: Close it
    }
// End of the function - Purpose: Close it
}

// Define a function called loss_report_scrub with parameter value - Purpose: Hide environment variables found inside a larger field
fn loss_report_scrub(value: &Value) -> Value {
    // Conditional block: act by kind - Purpose: Keep the shape
    match value {
        // A list - Purpose: Look inside every item
        Value::Array(items) => Value::Array(items.iter().map(loss_report_scrub).collect()),
        // An object - Purpose: Hide the members that hold environment variables
        Value::Object(object) => Value::Object(object.iter().map(|(k, v)| (k.clone(), if ["env", "environment_variables"].contains(&k.as_str()) { loss_report_hide(v, false) } else { loss_report_scrub(v) })).collect::<Map<_, _>>()),
        // A leaf - Purpose: Unchanged
        _ => value.clone(),
    // End of the choice - Purpose: Close it
    }
// End of the function - Purpose: Close it
}

// Define a function called loss_report_line with a field, a target name, and the source address - Purpose: Build one report line
fn loss_report_line(field: &FoundField, target_platform: &str) -> (Option<Verdict>, Value) {
    // Read the row - Purpose: Absent for unmapped fields
    let entry = field.field_walker_entry();
    // Read the cell - Purpose: The target answer
    let cell = entry.and_then(|e| e.targets.get(target_platform));
    // Judge the value - Purpose: Unmapped is unknown
    let (verdict, note) = match cell {
        // A cell exists - Purpose: Apply ranges
        Some(cell) => loss_report_judge(cell, field.value),
        // No cell - Purpose: The table does not know the field
        None => (Verdict::Unknown, "The mapping table does not list this field.".to_string()),
    // End of the choice - Purpose: Close it
    };
    // Build the line - Purpose: No input values appear
    let line = json!({"source_path": field.source_path, "concept": entry.map(|e| e.concept.as_str()), "verdict": verdict.mapping_table_verdict_name(),
        // Add the flag, counterpart, and note - Purpose: Say where the field would go
        "unmapped": entry.is_none(), "target_path": cell.and_then(|c| c.target_path.as_deref()), "note": note,
        // Add both documentation addresses - Purpose: Let the reader check the claim
        "source_citation_url": entry.map(|e| e.citation_url.as_str()), "target_citation_url": cell.and_then(|c| c.citation_url.as_deref())});
    // Return the verdict for counting - Purpose: Unmapped is counted apart
    (entry.map(|_| verdict), line)
// End of the function - Purpose: Close it
}

// Define a function called loss_report_build - Purpose: Judge a whole document for one target
pub fn loss_report_build(table: &MappingTable, document: &Value, source: &str, target: &str, show_environment_values: bool) -> Result<Analysis, ToolError> {
    // Find the source rules - Purpose: The platform was checked by the caller
    let rules = table.platforms.get(source).ok_or_else(|| ToolError::error_model_schema("the mapping table lacks the source platform"))?;
    // Create the lists - Purpose: Collect lines
    let (mut losses, mut exact, mut ignored, mut neutral) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Create the counts - Purpose: Exact, approximate, none, unknown, unmapped
    let mut counts = [0u64; 5];
    // Loop over every field - Purpose: Each lands in exactly one list
    for field in field_walker_walk(document, rules) {
        // Conditional block: ignored fields are only listed - Purpose: Nothing to judge
        if let Some(Rule::Ignored(reason)) = field.rule {
            // Record it - Purpose: Never silent
            ignored.push(json!({"source_path": field.source_path, "reason": reason}));
            // Go on - Purpose: Next field
            continue;
        // End of the check - Purpose: A judged or unmapped field
        }
        // Judge the field - Purpose: Line and verdict
        let (verdict, line) = loss_report_line(&field, target);
        // Count it - Purpose: Unmapped has its own slot
        counts[match verdict { Some(Verdict::Exact) => 0, Some(Verdict::Approximate) => 1, Some(Verdict::None) => 2, Some(Verdict::Unknown) => 3, None => 4 }] += 1;
        // Sort into lists - Purpose: Losses are everything not exact
        if verdict == Some(Verdict::Exact) { exact.push(line) } else { losses.push(line) }
        // Conditional block: describe mapped fields neutrally - Purpose: For the convert command
        if let Some(entry) = field.field_walker_entry() {
            // Hide secrets unless asked - Purpose: Safe by default
            let value = match (show_environment_values, entry.sensitive) { (true, _) => field.value.clone(), (false, true) => loss_report_hide(field.value, false), (false, false) => loss_report_scrub(field.value) };
            // Record the neutral field - Purpose: Concept, path, value
            neutral.push(json!({"concept": entry.concept, "source_path": field.source_path, "value": value}));
        // End of the check - Purpose: Unmapped fields have no concept
        }
    // End of the loop - Purpose: All fields judged
    }
    // Conditional block: require at least one field - Purpose: An empty input must not pass
    if counts.iter().sum::<u64>() == 0 {
        // Return the error - Purpose: Schema error
        return Err(ToolError::error_model_schema("the input holds no configuration field"));
    // End of the check - Purpose: There is something to report
    }
    // Choose the exit code - Purpose: Unmapped first, then any loss
    let exit_code = if counts[4] > 0 { 2 } else if counts[1] + counts[2] + counts[3] > 0 { 1 } else { 0 };
    // Count all fields - Purpose: The total includes ignored ones
    let total = counts.iter().sum::<u64>() + ignored.len() as u64;
    // Build the report - Purpose: The main output
    let report = json!({"report_format_version": "1", "source_platform": source, "target_platform": target,
        // Add the table version and date - Purpose: The answer depends on them
        "mapping_version": table.mapping_version, "mapping_date": table.mapping_date,
        // Add the counts - Purpose: A quick overview
        "summary": {"exact": counts[0], "approximate": counts[1], "none": counts[2], "unknown": counts[3], "unmapped": counts[4], "ignored": ignored.len()},
        // Add the field lists and exit code - Purpose: Account for every field
        "fields_total": total, "losses": losses, "exact_fields": exact, "ignored_fields": ignored, "exit_code": exit_code});
    // Build the neutral description - Purpose: Platform free form
    let neutral = json!({"neutral_format_version": "1", "source_platform": source, "mapping_version": table.mapping_version,
        // Add the date and the fields - Purpose: Finish the neutral form
        "mapping_date": table.mapping_date, "fields": neutral});
    // Return the analysis - Purpose: Done
    Ok(Analysis { report, neutral, exit_code })
// End of the function - Purpose: Close the builder
}
