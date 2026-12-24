// Import the error type - Purpose: Loading can fail
use crate::error_model::ToolError;
// Import the value types - Purpose: The table is JSON
use serde_json::{Map, Value};
// Import the set types - Purpose: Find duplicates
use std::collections::{BTreeMap, BTreeSet};

// List the platforms - Purpose: One source of truth for names
pub const MAPPING_TABLE_PLATFORMS: [&str; 4] = ["sagemaker", "vertex", "azure", "kserve"];
// Embed the shipped table - Purpose: The program works without extra files
pub const MAPPING_TABLE_DEFAULT: &str = include_str!("../mappings/default_mapping.json");

// Derive comparison for segments - Purpose: Paths are compared step by step
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
// Define one step of a path - Purpose: A key or any item of a list
pub enum Segment {
    // A named key - Purpose: One object member
    Key(String),
    // Any list item - Purpose: Written as two brackets
    Item,
// End of the steps - Purpose: Close it
}

// Derive copying - Purpose: Reports carry verdicts
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define the four verdicts - Purpose: How well a field carries over
pub enum Verdict {
    // Same meaning and unit - Purpose: No loss
    Exact,
    // A counterpart with differences - Purpose: A loss to review
    Approximate,
    // No counterpart - Purpose: A loss
    None,
    // Not verified - Purpose: Never guessed
    Unknown,
// End of the verdicts - Purpose: Close it
}

// Group the verdict helpers - Purpose: Names live in one place
impl Verdict {
    // Define a function called mapping_table_verdict_name - Purpose: The written form of a verdict
    pub fn mapping_table_verdict_name(self) -> &'static str {
        // Choose the word - Purpose: One per verdict
        match self { Verdict::Exact => "exact", Verdict::Approximate => "approximate", Verdict::None => "none", Verdict::Unknown => "unknown" }
    // End of the function - Purpose: Close it
    }
// End of the helpers - Purpose: Close the group
}

// Define what one target platform offers - Purpose: One cell of the table
#[derive(Debug, Clone)]
// The cell shape - Purpose: Verdict, place, evidence, and range
pub struct Target {
    // The verdict - Purpose: The claim
    pub verdict: Verdict,
    // Where it goes on the target - Purpose: Guide the reader
    pub target_path: Option<String>,
    // The address of the evidence - Purpose: Let the reader check
    pub citation_url: Option<String>,
    // The explanation - Purpose: Why this verdict
    pub note: String,
    // The unit factor - Purpose: Convert before checking the range
    pub value_scale: f64,
    // The smallest accepted value - Purpose: Documented range
    pub target_minimum: Option<f64>,
    // The greatest accepted value - Purpose: Documented range
    pub target_maximum: Option<f64>,
    // Whether only whole numbers are accepted - Purpose: Documented type
    pub target_integer: bool,
// End of the cell - Purpose: Close it
}

// Define one source field entry - Purpose: One row of the table
#[derive(Debug, Clone)]
// The row shape - Purpose: Concept, evidence, and targets
pub struct FieldEntry {
    // The platform free name - Purpose: Used in the neutral description
    pub concept: String,
    // The source evidence address - Purpose: Shows the field exists
    pub citation_url: String,
    // Whether values may be secrets - Purpose: Hide them by default
    pub sensitive: bool,
    // The cells by platform name - Purpose: One per other platform
    pub targets: BTreeMap<String, Target>,
// End of the row - Purpose: Close it
}

// Define what a source path means - Purpose: A judged field or an ignored one
#[derive(Debug, Clone)]
// The two kinds - Purpose: Close choice
pub enum Rule {
    // A field to judge - Purpose: Carries the row
    Mapped(FieldEntry),
    // A field with nothing to carry over - Purpose: Carries the reason
    Ignored(String),
// End of the kinds - Purpose: Close it
}

// Define the loaded table - Purpose: Ready for lookup
#[derive(Debug, Clone)]
// The table shape - Purpose: Version and rules per platform
pub struct MappingTable {
    // The table version - Purpose: Reports name it
    pub mapping_version: String,
    // The table date - Purpose: Reports name it
    pub mapping_date: String,
    // The rules by platform then path - Purpose: Fast exact and prefix lookup
    pub platforms: BTreeMap<String, BTreeMap<Vec<Segment>, Rule>>,
// End of the table - Purpose: Close it
}

// Define a function called mapping_table_parse_path with parameter text - Purpose: Split a written path into steps
pub fn mapping_table_parse_path(text: &str) -> Option<Vec<Segment>> {
    // Create the step list - Purpose: Collect steps
    let mut segments = Vec::new();
    // Loop over dot separated parts - Purpose: Each names a key
    for part in text.split('.') {
        // Separate a list marker - Purpose: The brackets mean any item
        let (name, list) = match part.strip_suffix("[]") { Some(name) => (name, true), None => (part, false) };
        // Conditional block: refuse odd parts - Purpose: Empty names and stray brackets are mistakes
        if name.is_empty() || name.contains(['[', ']']) {
            // Return nothing - Purpose: The path is not valid
            return None;
        // End of the check - Purpose: The part is sound
        }
        // Add the key - Purpose: Keep order
        segments.push(Segment::Key(name.to_string()));
        // Conditional block: add the list step - Purpose: Only when marked
        if list { segments.push(Segment::Item); }
    // End of the loop - Purpose: All parts read
    }
    // Return the steps - Purpose: Success
    Some(segments)
// End of the function - Purpose: Close the parser
}

// Define a function called mapping_table_is_name with parameter text - Purpose: Check a whole-word snake_case concept
fn mapping_table_is_name(text: &str) -> bool {
    // Require lowercase words joined by single underscores - Purpose: The naming rule
    !text.is_empty() && text.split('_').all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase()))
// End of the function - Purpose: Close the check
}

// Define a function called mapping_table_is_date with parameter text - Purpose: Check a year, month, day form
fn mapping_table_is_date(text: &str) -> bool {
    // Check length, digits, and dashes - Purpose: A fixed shape
    text.len() == 10 && text.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
// End of the function - Purpose: Close the check
}

// Define the collector of faults - Purpose: Report every problem at once
struct Checker {
    // The faults found - Purpose: Printed together
    faults: Vec<String>,
    // The source addresses by identifier - Purpose: Resolve citations
    sources: BTreeMap<String, String>,
// End of the collector - Purpose: Close it
}

// Group the checking steps - Purpose: Share the fault list
impl Checker {
    // Define a function called mapping_table_object - Purpose: Require an object with only known keys
    fn mapping_table_object<'a>(&mut self, value: Option<&'a Value>, place: &str, keys: &[&str]) -> Option<&'a Map<String, Value>> {
        // Conditional block: require an object - Purpose: Every record is an object
        let Some(object) = value.and_then(Value::as_object) else {
            // Record the fault - Purpose: Name the place
            self.faults.push(format!("{place}: missing or not an object"));
            // Return nothing - Purpose: Cannot continue here
            return None;
        // End of the check - Purpose: It is an object
        };
        // Loop over unknown keys - Purpose: A misspelled limit must not pass unnoticed
        for key in object.keys().filter(|k| !keys.contains(&k.as_str())) {
            // Record the fault - Purpose: Name the key
            self.faults.push(format!("{place}: unknown key {key:?}"));
        // End of the loop - Purpose: All keys checked
        }
        // Return the object - Purpose: Continue
        Some(object)
    // End of the function - Purpose: Close it
    }
    // Define a function called mapping_table_text - Purpose: Require non-empty text
    fn mapping_table_text(&mut self, object: &Map<String, Value>, key: &str, place: &str) -> String {
        // Read the text - Purpose: Missing gives empty
        let text = object.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        // Conditional block: record an empty value - Purpose: It is required
        if text.is_empty() { self.faults.push(format!("{place}: {key} must be non-empty text")); }
        // Return the text - Purpose: Continue checking
        text
    // End of the function - Purpose: Close it
    }
    // Define a function called mapping_table_citation - Purpose: Resolve a citation to its address
    fn mapping_table_citation(&mut self, object: &Map<String, Value>, place: &str) -> String {
        // Read the identifier - Purpose: It must be present
        let identifier = self.mapping_table_text(object, "citation", place);
        // Conditional block: look it up - Purpose: Unlisted citations are refused
        match self.sources.get(&identifier) {
            // Listed - Purpose: Use the address
            Some(url) => url.clone(),
            // Unlisted - Purpose: Record the fault
            None => { self.faults.push(format!("{place}: citation {identifier:?} is not a listed source")); String::new() }
        // End of the lookup - Purpose: Close it
        }
    // End of the function - Purpose: Close it
    }
    // Define a function called mapping_table_number - Purpose: Read an optional number
    fn mapping_table_number(&mut self, object: &Map<String, Value>, key: &str, place: &str) -> Option<f64> {
        // Read the member - Purpose: Absent is fine
        let value = object.get(key)?;
        // Conditional block: require a number - Purpose: Bounds are numbers
        if !value.is_number() { self.faults.push(format!("{place}: {key} must be a number")); }
        // Return it - Purpose: Use when numeric
        value.as_f64()
    // End of the function - Purpose: Close it
    }
    // Define a function called mapping_table_target - Purpose: Check one cell
    fn mapping_table_target(&mut self, value: &Value, place: &str) -> Option<Target> {
        // Require the object and its keys - Purpose: Strict shape
        let object = self.mapping_table_object(Some(value), place, &["verdict", "target_path", "citation", "note", "value_scale", "target_minimum", "target_maximum", "target_integer"])?;
        // Read the verdict - Purpose: One of four words
        let verdict = match object.get("verdict").and_then(Value::as_str) {
            // Exact - Purpose: Map the word
            Some("exact") => Verdict::Exact,
            // Approximate - Purpose: Map the word
            Some("approximate") => Verdict::Approximate,
            // None - Purpose: Map the word
            Some("none") => Verdict::None,
            // Unknown - Purpose: Map the word
            Some("unknown") => Verdict::Unknown,
            // Anything else - Purpose: Refuse
            _ => { self.faults.push(format!("{place}: verdict must be exact, approximate, none, or unknown")); Verdict::Unknown }
        // End of the choice - Purpose: Close it
        };
        // Resolve the citation - Purpose: Required unless unknown
        let citation_url = if verdict == Verdict::Unknown && !object.contains_key("citation") { None } else { Some(self.mapping_table_citation(object, place)) };
        // Read the target path - Purpose: Optional text
        let target_path = object.get("target_path").and_then(Value::as_str).map(str::to_string);
        // Conditional block: require a place for a counterpart - Purpose: Exact and approximate name one
        if matches!(verdict, Verdict::Exact | Verdict::Approximate) && target_path.as_deref().unwrap_or("").is_empty() {
            // Record the fault - Purpose: Name the place
            self.faults.push(format!("{place}: target_path is required for this verdict"));
        // End of the check - Purpose: Present
        }
        // Return the cell - Purpose: Assemble it
        Some(Target { verdict, target_path, citation_url, note: object.get("note").and_then(Value::as_str).unwrap_or("").to_string(),
            // Read the unit factor - Purpose: One when absent
            value_scale: self.mapping_table_number(object, "value_scale", place).unwrap_or(1.0),
            // Read the smallest value - Purpose: Optional bound
            target_minimum: self.mapping_table_number(object, "target_minimum", place),
            // Read the greatest value - Purpose: Optional bound
            target_maximum: self.mapping_table_number(object, "target_maximum", place),
            // Read the whole number rule - Purpose: Off when absent
            target_integer: object.get("target_integer").and_then(Value::as_bool).unwrap_or(false) })
    // End of the function - Purpose: Close it
    }
// End of the checking steps - Purpose: Close the group
}

// Define a function called mapping_table_from_value with parameter document - Purpose: Check the whole table and build it
pub fn mapping_table_from_value(document: &Value) -> Result<MappingTable, ToolError> {
    // Create the collector - Purpose: Start clean
    let mut checker = Checker { faults: Vec::new(), sources: BTreeMap::new() };
    // Create the empty table - Purpose: Filled below
    let mut table = MappingTable { mapping_version: String::new(), mapping_date: String::new(), platforms: BTreeMap::new() };
    // Conditional block: check the top object - Purpose: Strict shape
    if let Some(top) = checker.mapping_table_object(Some(document), "table", &["mapping_format_version", "mapping_version", "mapping_date", "sources", "platforms"]) {
        // Conditional block: check the format version - Purpose: Only version one is understood
        if top.get("mapping_format_version").and_then(Value::as_str) != Some("1") { checker.faults.push("table: mapping_format_version must be \"1\"".into()); }
        // Read the table version - Purpose: Required
        table.mapping_version = checker.mapping_table_text(top, "mapping_version", "table");
        // Read the table date - Purpose: Required
        table.mapping_date = checker.mapping_table_text(top, "mapping_date", "table");
        // Loop over sources - Purpose: Build the citation list
        for (index, source) in top.get("sources").and_then(Value::as_array).into_iter().flatten().enumerate() {
            // Name the place - Purpose: For messages
            let place = format!("sources[{index}]");
            // Conditional block: check one source - Purpose: Identifier, address, and date
            if let Some(object) = checker.mapping_table_object(Some(source), &place, &["source_id", "url", "opened_on"]) {
                // Read the identifier - Purpose: Required
                let identifier = checker.mapping_table_text(object, "source_id", &place);
                // Read the address - Purpose: Required
                let url = checker.mapping_table_text(object, "url", &place);
                // Read the date - Purpose: Required
                let opened = checker.mapping_table_text(object, "opened_on", &place);
                // Conditional block: require a secure address - Purpose: Documentation pages
                if !url.starts_with("https://") { checker.faults.push(format!("{place}: url must begin with https://")); }
                // Conditional block: require a date - Purpose: Show when the page was read
                if !mapping_table_is_date(&opened) { checker.faults.push(format!("{place}: opened_on must be year-month-day")); }
                // Conditional block: refuse a repeated identifier - Purpose: Citations must be unambiguous
                if checker.sources.insert(identifier, url).is_some() { checker.faults.push(format!("{place}: repeated source_id")); }
            // End of the source check - Purpose: Close it
            }
        // End of the loop - Purpose: All sources read
        }
        // Conditional block: check the platforms object - Purpose: Exactly the four names
        if let Some(platforms) = checker.mapping_table_object(top.get("platforms"), "platforms", &MAPPING_TABLE_PLATFORMS) {
            // Loop over the four platforms - Purpose: Each must be present
            for platform in MAPPING_TABLE_PLATFORMS {
                // Read the platform rules - Purpose: Check and collect them
                let rules = mapping_table_platform(&mut checker, platforms.get(platform), platform);
                // Store the rules - Purpose: Ready for lookup
                table.platforms.insert(platform.to_string(), rules);
            // End of the loop - Purpose: All platforms read
            }
        // End of the platforms check - Purpose: Close it
        }
    // End of the top check - Purpose: Close it
    }
    // Conditional block: fail when any fault was found - Purpose: A half valid table is refused
    if !checker.faults.is_empty() {
        // Return every fault - Purpose: The user fixes them together
        return Err(ToolError::error_model_schema(format!("the mapping table is not valid:\n{}", checker.faults.join("\n"))));
    // End of the check - Purpose: No faults
    }
    // Return the table - Purpose: Success
    Ok(table)
// End of the function - Purpose: Close the builder
}

// Define a function called mapping_table_platform with the collector, the value, and the name - Purpose: Check one platform
fn mapping_table_platform(checker: &mut Checker, value: Option<&Value>, platform: &str) -> BTreeMap<Vec<Segment>, Rule> {
    // Create the rule map - Purpose: Collect rules
    let mut rules = BTreeMap::new();
    // Require the object - Purpose: Fields and ignored lists
    let Some(object) = checker.mapping_table_object(value, platform, &["fields", "ignored"]) else { return rules };
    // Compute the other platforms - Purpose: Every row must answer for each
    let others: BTreeSet<&str> = MAPPING_TABLE_PLATFORMS.iter().copied().filter(|p| *p != platform).collect();
    // Loop over the two lists - Purpose: Same path rules for both
    for list in ["fields", "ignored"] {
        // Conditional block: require the list - Purpose: Strict shape
        let Some(entries) = object.get(list).and_then(Value::as_array) else { checker.faults.push(format!("{platform}: {list} must be a list")); continue };
        // Loop over entries - Purpose: Check each
        for (index, entry) in entries.iter().enumerate() {
            // Name the place - Purpose: For messages
            let place = format!("{platform}.{list}[{index}]");
            // Choose the allowed keys - Purpose: The two kinds differ
            let keys: &[&str] = if list == "fields" { &["path", "concept", "citation", "sensitive", "targets"] } else { &["path", "reason", "citation"] };
            // Require the object - Purpose: Skip broken entries
            let Some(row) = checker.mapping_table_object(Some(entry), &place, keys) else { continue };
            // Read and split the path - Purpose: Required
            let text = checker.mapping_table_text(row, "path", &place);
            // Resolve the citation - Purpose: Required for every entry
            let citation_url = checker.mapping_table_citation(row, &place);
            // Build the rule - Purpose: By list kind
            let rule = if list == "ignored" {
                // Keep the reason - Purpose: Shown in reports
                Rule::Ignored(checker.mapping_table_text(row, "reason", &place))
            // Otherwise - Purpose: A judged field
            } else {
                // Read the concept - Purpose: Required
                let concept = checker.mapping_table_text(row, "concept", &place);
                // Conditional block: require the naming rule - Purpose: Whole words
                if !mapping_table_is_name(&concept) { checker.faults.push(format!("{place}: concept must be lowercase snake_case words")); }
                // Create the cell map - Purpose: Collect cells
                let mut targets = BTreeMap::new();
                // Read the targets object - Purpose: May be missing
                let given = row.get("targets").and_then(Value::as_object);
                // Conditional block: require exactly the other platforms - Purpose: Nothing is left out by accident
                if given.map(|g| g.keys().map(String::as_str).collect::<BTreeSet<_>>()) != Some(others.clone()) {
                    // Record the fault - Purpose: Name the rule
                    checker.faults.push(format!("{place}: targets must name exactly the three other platforms"));
                // End of the check - Purpose: Names are right
                }
                // Loop over the cells - Purpose: Check each
                for (name, cell) in given.into_iter().flatten() {
                    // Conditional block: keep sound cells - Purpose: Faults are already recorded
                    if let Some(target) = checker.mapping_table_target(cell, &format!("{place}.{name}")) { targets.insert(name.clone(), target); }
                // End of the loop - Purpose: All cells read
                }
                // Assemble the row - Purpose: Ready for lookup
                Rule::Mapped(FieldEntry { concept, citation_url, sensitive: row.get("sensitive").and_then(Value::as_bool).unwrap_or(false), targets })
            // End of the choice - Purpose: Close it
            };
            // Conditional block: split the path and store - Purpose: Refuse bad and repeated paths
            match mapping_table_parse_path(&text) {
                // Sound path - Purpose: Store unless repeated
                Some(path) => if rules.insert(path, rule).is_some() { checker.faults.push(format!("{place}: repeated path {text:?}")); },
                // Bad path - Purpose: Record the fault
                None => checker.faults.push(format!("{place}: path {text:?} is not valid")),
            // End of the choice - Purpose: Close it
            }
        // End of the entry loop - Purpose: All entries read
        }
    // End of the list loop - Purpose: Both lists read
    }
    // Loop over paths in order - Purpose: A path inside another would never be reached
    for (first, second) in rules.keys().zip(rules.keys().skip(1)) {
        // Conditional block: check nesting of neighbours - Purpose: Sorted order puts them together
        if second.starts_with(first) { checker.faults.push(format!("{platform}: one path lies inside another near {first:?}")); }
    // End of the loop - Purpose: All neighbours checked
    }
    // Return the rules - Purpose: Done
    rules
// End of the function - Purpose: Close the platform check
}
