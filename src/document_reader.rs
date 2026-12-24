// Import the error type - Purpose: Reading can fail
use crate::error_model::ToolError;
// Import the deserialising traits - Purpose: Watch every JSON key as it is read
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
// Import the value types - Purpose: One tree for both formats
use serde_json::{Map, Number, Value};
// Import the formatting tools - Purpose: The visitor describes what it expects
use std::fmt;
// Import the YAML event types - Purpose: Read YAML one event at a time without recursion
use yaml_rust2::parser::{Event, Parser};
// Import the YAML scalar style - Purpose: Only plain scalars are typed
use yaml_rust2::scanner::TScalarStyle;

// Set the greatest nesting level - Purpose: Deep documents are hostile
pub const DOCUMENT_READER_MAXIMUM_DEPTH: usize = 64;
// Set the greatest number of values - Purpose: Very wide documents are hostile
pub const DOCUMENT_READER_MAXIMUM_VALUES: usize = 20_000;

// Define the JSON seed that carries the limits - Purpose: Count and check while reading
struct JsonSeed<'a> {
    // The current depth - Purpose: Enforce the depth limit
    depth: usize,
    // The running value count - Purpose: Enforce the value limit
    count: &'a mut usize,
// End of the seed - Purpose: Close it
}

// Implement seed reading - Purpose: Hand the visitor to the parser
impl<'de> DeserializeSeed<'de> for JsonSeed<'_> {
    // The produced type - Purpose: An ordinary JSON value
    type Value = Value;
    // Define the read step - Purpose: Check limits then visit
    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        // Count this value - Purpose: Track the total
        *self.count += 1;
        // Conditional block: check both limits - Purpose: Stop early
        if self.depth > DOCUMENT_READER_MAXIMUM_DEPTH || *self.count > DOCUMENT_READER_MAXIMUM_VALUES {
            // Return the limit error - Purpose: Schema error
            return Err(serde::de::Error::custom("the document is nested too deeply or holds too many values"));
        // End of the check - Purpose: Within limits
        }
        // Visit the value - Purpose: Build it
        deserializer.deserialize_any(self)
    // End of the function - Purpose: Close the step
    }
// End of the implementation - Purpose: Close it
}

// Implement the visitor - Purpose: Build values and refuse repeated keys
impl<'de> Visitor<'de> for JsonSeed<'_> {
    // The produced type - Purpose: An ordinary JSON value
    type Value = Value;
    // Describe what is expected - Purpose: Used in error messages
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result { formatter.write_str("a JSON value") }
    // Accept a boolean - Purpose: Keep it
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> { Ok(Value::Bool(value)) }
    // Accept a negative whole number - Purpose: Keep it
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept a whole number - Purpose: Keep it
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept a decimal number - Purpose: Keep it
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept text - Purpose: Keep it
    fn visit_str<E>(self, value: &str) -> Result<Value, E> { Ok(Value::from(value)) }
    // Accept null - Purpose: Keep it
    fn visit_unit<E>(self) -> Result<Value, E> { Ok(Value::Null) }
    // Accept a list - Purpose: Read every item one level deeper
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        // Create the list - Purpose: Collect items
        let mut items = Vec::new();
        // Loop over items - Purpose: Read until the end
        while let Some(item) = sequence.next_element_seed(JsonSeed { depth: self.depth + 1, count: &mut *self.count })? {
            // Append the item - Purpose: Keep order
            items.push(item);
        // End of the loop - Purpose: All items read
        }
        // Return the list - Purpose: Done
        Ok(Value::Array(items))
    // End of the function - Purpose: Close the list reader
    }
    // Accept an object - Purpose: Refuse a key seen before
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Create the object - Purpose: Collect members
        let mut object = Map::new();
        // Loop over keys - Purpose: Read until the end
        while let Some(key) = access.next_key::<String>()? {
            // Conditional block: check for a repeat - Purpose: A repeated key hides one value
            if object.contains_key(&key) {
                // Return the repeat error - Purpose: Name the key
                return Err(serde::de::Error::custom(format!("repeated key {key:?}")));
            // End of the check - Purpose: The key is new
            }
            // Read the value - Purpose: One level deeper
            let value = access.next_value_seed(JsonSeed { depth: self.depth + 1, count: &mut *self.count })?;
            // Store the member - Purpose: Keep it
            object.insert(key, value);
        // End of the loop - Purpose: All members read
        }
        // Return the object - Purpose: Done
        Ok(Value::Object(object))
    // End of the function - Purpose: Close the object reader
    }
// End of the implementation - Purpose: Close the visitor
}

// Define a function called document_reader_json with parameter text - Purpose: Read one strict JSON document
fn document_reader_json(text: &str) -> Result<Value, String> {
    // Create the reader - Purpose: Read from the text
    let mut reader = serde_json::Deserializer::from_str(text);
    // Create the counter - Purpose: Start at zero
    let mut count = 0;
    // Read the value - Purpose: Apply limits and the repeat check
    let value = JsonSeed { depth: 0, count: &mut count }.deserialize(&mut reader).map_err(|e| e.to_string())?;
    // Require the end of input - Purpose: Trailing text is an error
    reader.end().map_err(|e| e.to_string())?;
    // Return the value - Purpose: Success
    Ok(value)
// End of the function - Purpose: Close the JSON reader
}

// Define a function called document_reader_plain_scalar with parameter text - Purpose: Type an unquoted YAML scalar
fn document_reader_plain_scalar(text: &str) -> Value {
    // Conditional block: recognise null and booleans - Purpose: The YAML core spellings
    match text {
        // Null spellings - Purpose: No value
        "" | "~" | "null" | "Null" | "NULL" => return Value::Null,
        // True spellings - Purpose: Boolean
        "true" | "True" | "TRUE" => return Value::Bool(true),
        // False spellings - Purpose: Boolean
        "false" | "False" | "FALSE" => return Value::Bool(false),
        // Anything else - Purpose: Try numbers next
        _ => {}
    // End of the choice - Purpose: Close it
    }
    // Conditional block: recognise whole numbers - Purpose: Counts must be numbers
    if let Ok(number) = text.parse::<i64>() {
        // Return the number - Purpose: Done
        return Value::from(number);
    // End of the check - Purpose: Not whole
    }
    // Conditional block: recognise decimal numbers that start like a number - Purpose: Words such as inf stay text
    if text.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '+' || c == '.') {
        // Conditional block: keep only finite numbers - Purpose: JSON has no infinity
        if let Some(number) = text.parse::<f64>().ok().and_then(Number::from_f64) {
            // Return the number - Purpose: Done
            return Value::Number(number);
        // End of the check - Purpose: Not finite
        }
    // End of the check - Purpose: Not numeric
    }
    // Return the text - Purpose: Default
    Value::from(text)
// End of the function - Purpose: Close the typing
}

// Define an open YAML container - Purpose: A hand kept stack replaces recursion
enum Open {
    // An open list - Purpose: Collect items
    List(Vec<Value>),
    // An open object with the key waiting for its value - Purpose: Collect members
    Object(Map<String, Value>, Option<String>),
// End of the kinds - Purpose: Close it
}

// Define a function called document_reader_place with the stack, the root, and a value - Purpose: Attach a finished value
fn document_reader_place(stack: &mut [Open], root: &mut Option<Value>, value: Value) -> Result<(), String> {
    // Conditional block: choose by the innermost container - Purpose: Attach in the right way
    match stack.last_mut() {
        // No container - Purpose: This is the top value
        None => *root = Some(value),
        // A list - Purpose: Append
        Some(Open::List(items)) => items.push(value),
        // An object - Purpose: Fill a key or a value
        Some(Open::Object(object, waiting)) => match waiting.take() {
            // A key is waiting - Purpose: Store the member
            Some(key) => { object.insert(key, value); }
            // No key yet - Purpose: This value must be a new text key
            None => match value {
                // A repeated key - Purpose: Refuse
                Value::String(key) if object.contains_key(&key) => return Err(format!("repeated key {key:?}")),
                // A merge key - Purpose: It would copy fields invisibly
                Value::String(key) if key == "<<" => return Err("merge keys are not accepted".into()),
                // A new text key - Purpose: Wait for its value
                Value::String(key) => *waiting = Some(key),
                // Any other kind - Purpose: Field names are text
                _ => return Err("every key must be text".into()),
            // End of the key choice - Purpose: Close it
            },
        // End of the object choice - Purpose: Close it
        },
    // End of the choice - Purpose: Close it
    }
    // Report success - Purpose: Attached
    Ok(())
// End of the function - Purpose: Close the placement
}

// Define a function called document_reader_yaml with parameter text - Purpose: Read one strict YAML document
fn document_reader_yaml(text: &str) -> Result<Value, String> {
    // Create the event parser - Purpose: Pull one event at a time
    let mut parser = Parser::new_from_str(text);
    // Create the stack, the result, and the counters - Purpose: Track the state
    let (mut stack, mut root, mut count, mut documents) = (Vec::<Open>::new(), None, 0usize, 0usize);
    // Loop over events - Purpose: Until the stream ends
    loop {
        // Read the next event - Purpose: Syntax errors stop here
        let (event, _) = parser.next_token().map_err(|e| e.to_string())?;
        // Conditional block: act by event kind - Purpose: Build the tree
        let finished = match event {
            // Stream end - Purpose: Stop
            Event::StreamEnd => break,
            // A document start - Purpose: Only one is allowed
            Event::DocumentStart => { documents += 1; if documents > 1 { return Err("only one document is accepted".into()); } continue; }
            // An alias - Purpose: Aliases can expand without limit
            Event::Alias(_) => return Err("aliases are not accepted".into()),
            // A scalar with an anchor or a tag - Purpose: Refuse both
            Event::Scalar(_, _, anchor, tag) if anchor != 0 || tag.is_some() => return Err("anchors and tags are not accepted".into()),
            // A plain scalar - Purpose: Type it
            Event::Scalar(text, TScalarStyle::Plain, _, _) => { count += 1; document_reader_plain_scalar(&text) }
            // A quoted or block scalar - Purpose: Always text
            Event::Scalar(text, _, _, _) => { count += 1; Value::from(text) }
            // A container with an anchor or a tag - Purpose: Refuse both
            Event::SequenceStart(anchor, tag) | Event::MappingStart(anchor, tag) if anchor != 0 || tag.is_some() => return Err("anchors and tags are not accepted".into()),
            // A list start - Purpose: Open it
            Event::SequenceStart(..) => { count += 1; stack.push(Open::List(Vec::new())); if stack.len() > DOCUMENT_READER_MAXIMUM_DEPTH { return Err("the document is nested too deeply".into()); } continue; }
            // An object start - Purpose: Open it
            Event::MappingStart(..) => { count += 1; stack.push(Open::Object(Map::new(), None)); if stack.len() > DOCUMENT_READER_MAXIMUM_DEPTH { return Err("the document is nested too deeply".into()); } continue; }
            // A container end - Purpose: Close and attach it
            Event::SequenceEnd | Event::MappingEnd => match stack.pop() {
                // A finished list - Purpose: Make the value
                Some(Open::List(items)) => Value::Array(items),
                // A finished object - Purpose: Make the value
                Some(Open::Object(object, _)) => Value::Object(object),
                // No open container - Purpose: The parser would be broken
                None => return Err("unbalanced document".into()),
            // End of the closing choice - Purpose: Close it
            },
            // Other markers - Purpose: Nothing to do
            _ => continue,
        // End of the event choice - Purpose: Close it
        };
        // Conditional block: check the value limit - Purpose: Stop wide documents
        if count > DOCUMENT_READER_MAXIMUM_VALUES {
            // Return the limit error - Purpose: Schema error
            return Err("the document holds too many values".into());
        // End of the check - Purpose: Within limits
        }
        // Attach the finished value - Purpose: Grow the tree
        document_reader_place(&mut stack, &mut root, finished)?;
    // End of the loop - Purpose: Stream consumed
    }
    // Return the top value - Purpose: An empty stream has none
    root.ok_or_else(|| "the document is empty".into())
// End of the function - Purpose: Close the YAML reader
}

// Define a function called document_reader_read with the bytes and the name - Purpose: Read one document whose top is an object
pub fn document_reader_read(bytes: &[u8], name: &str) -> Result<Value, ToolError> {
    // Decode the text - Purpose: Both formats are UTF-8
    let text = std::str::from_utf8(bytes).map_err(|_| ToolError::error_model_unreadable(format!("{name} is not UTF-8 text")))?;
    // Remove a byte order mark - Purpose: Some editors add one
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // Lower the name - Purpose: Compare endings without case
    let lower = name.to_ascii_lowercase();
    // Choose the format - Purpose: By ending, else by the first visible character
    let is_json = lower.ends_with(".json") || (!lower.ends_with(".yaml") && !lower.ends_with(".yml") && text.trim_start().starts_with(['{', '[']));
    // Read with the chosen reader - Purpose: Turn failures into schema errors
    let value = if is_json { document_reader_json(text) } else { document_reader_yaml(text) }
        // Add the file name to the message - Purpose: Tell the user which file
        .map_err(|message| ToolError::error_model_schema(format!("{name}: {message}")))?;
    // Conditional block: require an object at the top - Purpose: A configuration has named fields
    if !value.is_object() {
        // Return the error - Purpose: Schema error
        return Err(ToolError::error_model_schema(format!("{name}: the top of the document must be an object")));
    // End of the check - Purpose: It is an object
    }
    // Return the tree - Purpose: Success
    Ok(value)
// End of the function - Purpose: Close the reader
}
