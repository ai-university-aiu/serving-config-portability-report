// Import the table types - Purpose: Paths are matched against rules
use crate::mapping_table::{FieldEntry, Rule, Segment};
// Import the value type - Purpose: The document tree
use serde_json::Value;
// Import the map type - Purpose: Rules by path
use std::collections::BTreeMap;

// Define one field found in the document - Purpose: Mapped, ignored, or unmapped
pub struct FoundField<'a> {
    // The readable path with list positions - Purpose: Point the user at the line
    pub source_path: String,
    // The value found - Purpose: Judge and describe it
    pub value: &'a Value,
    // What the table says - Purpose: Absent means unmapped
    pub rule: Option<&'a Rule>,
// End of the record - Purpose: Close it
}

// Group helpers on found fields - Purpose: Shorten callers
impl<'a> FoundField<'a> {
    // Define a function called field_walker_entry - Purpose: Give the row when the field is judged
    pub fn field_walker_entry(&self) -> Option<&'a FieldEntry> {
        // Conditional block: only mapped fields have rows - Purpose: Others give nothing
        match self.rule { Some(Rule::Mapped(entry)) => Some(entry), _ => None }
    // End of the function - Purpose: Close it
    }
// End of the helpers - Purpose: Close the group
}

// Define the reason used for empty containers - Purpose: They are listed, never dropped
static EMPTY_CONTAINER: std::sync::LazyLock<Rule> = std::sync::LazyLock::new(|| Rule::Ignored("The container is empty, so there is nothing to carry over.".into()));

// Define a function called field_walker_key_text with the path so far and a key - Purpose: Write one key unambiguously
fn field_walker_key_text(prefix: &str, key: &str) -> String {
    // Conditional block: quote keys that look like paths - Purpose: A dot inside a key must be visible
    if key.is_empty() || key.contains(['.', '[', ']']) {
        // Return the quoted form - Purpose: Brackets and quotes
        format!("{prefix}[{}]", Value::from(key))
    // Otherwise, at the top - Purpose: No leading dot
    } else if prefix.is_empty() {
        // Return the key alone - Purpose: First step
        key.to_string()
    // Otherwise - Purpose: Join with a dot
    } else {
        // Return the joined path - Purpose: Normal form
        format!("{prefix}.{key}")
    // End of the choice - Purpose: Close it
    }
// End of the function - Purpose: Close it
}

// Define a function called field_walker_visit - Purpose: Classify one node and its children
fn field_walker_visit<'a>(value: &'a Value, segments: &mut Vec<Segment>, path: String, rules: &'a BTreeMap<Vec<Segment>, Rule>, found: &mut Vec<FoundField<'a>>) {
    // Conditional block: an exact rule takes the whole subtree - Purpose: One field
    if let Some(rule) = rules.get(segments.as_slice()) {
        // Record the field - Purpose: Mapped or ignored
        found.push(FoundField { source_path: path, value, rule: Some(rule) });
        // Stop here - Purpose: Children belong to this field
        return;
    // End of the check - Purpose: No exact rule
    }
    // Ask whether any rule lies deeper - Purpose: Only then is descending meaningful
    let deeper = rules.range(segments.clone()..).next().is_some_and(|(k, _)| k.starts_with(segments));
    // Conditional block: act by the kind of node - Purpose: Descend or record
    match value {
        // A non-empty object on a known route - Purpose: Visit members
        Value::Object(object) if deeper && !object.is_empty() => {
            // Loop over members - Purpose: In key order
            for (key, child) in object {
                // Extend the route - Purpose: Key by key, never by joined text
                segments.push(Segment::Key(key.clone()));
                // Visit the member - Purpose: Recurse, bounded by the depth limit
                field_walker_visit(child, segments, field_walker_key_text(&path, key), rules, found);
                // Restore the route - Purpose: Next member
                segments.pop();
            // End of the loop - Purpose: All members
            }
        }
        // A non-empty list on a known route - Purpose: Visit items
        Value::Array(items) if deeper && !items.is_empty() && rules.range({ let mut s = segments.clone(); s.push(Segment::Item); s }..).next().is_some_and(|(k, _)| k.len() > segments.len() && k.starts_with(segments) && k[segments.len()] == Segment::Item) => {
            // Loop over items - Purpose: Keep positions
            for (index, child) in items.iter().enumerate() {
                // Extend the route - Purpose: Any item step
                segments.push(Segment::Item);
                // Visit the item - Purpose: Recurse
                field_walker_visit(child, segments, format!("{path}[{index}]"), rules, found);
                // Restore the route - Purpose: Next item
                segments.pop();
            // End of the loop - Purpose: All items
            }
        }
        // An empty object on a known route - Purpose: List it
        Value::Object(object) if deeper && object.is_empty() => found.push(FoundField { source_path: path, value, rule: Some(&EMPTY_CONTAINER) }),
        // An empty list on a known route - Purpose: List it
        Value::Array(items) if deeper && items.is_empty() => found.push(FoundField { source_path: path, value, rule: Some(&EMPTY_CONTAINER) }),
        // Anything else - Purpose: The table does not know it
        _ => found.push(FoundField { source_path: path, value, rule: None }),
    // End of the choice - Purpose: Close it
    }
// End of the function - Purpose: Close the visitor
}

// Define a function called field_walker_walk with the document and rules - Purpose: List every field once
pub fn field_walker_walk<'a>(document: &'a Value, rules: &'a BTreeMap<Vec<Segment>, Rule>) -> Vec<FoundField<'a>> {
    // Create the result - Purpose: Collect fields
    let mut found = Vec::new();
    // Loop over the top members - Purpose: The top object itself is not a field
    for (key, child) in document.as_object().into_iter().flatten() {
        // Visit the member - Purpose: Start the route
        field_walker_visit(child, &mut vec![Segment::Key(key.clone())], field_walker_key_text("", key), rules, &mut found);
    // End of the loop - Purpose: All members
    }
    // Return the fields - Purpose: Done
    found
// End of the function - Purpose: Close the walk
}
