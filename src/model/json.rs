use serde_json::Value;

mod tokens;

pub const MAX_JSON_BYTES: usize = 8_000_000;

pub fn parse<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_value(parse_value(text)?).map_err(|e| e.to_string())
}

pub fn parse_value(text: &str) -> Result<Value, String> {
    parse_value_with_limit(text, MAX_JSON_BYTES)
}

/// Serializes a Scene value for content identity without changing array order.
pub fn canonical_bytes(mut value: Value) -> Result<Vec<u8>, serde_json::Error> {
    value.sort_all_objects();
    serde_json::to_vec(&value)
}

pub fn parse_value_with_limit(text: &str, max_bytes: usize) -> Result<Value, String> {
    if text.len() > max_bytes {
        return Err("JSON size limit exceeded".into());
    }
    // Read numbers as tokens so downstream serde_json feature unification cannot turn them into objects.
    tokens::parse(text)
}
