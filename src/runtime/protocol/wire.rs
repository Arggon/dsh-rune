//! JSON field accessors shared by protocol consumers.

use serde_json::Value;

/// One required string field, owned; `None` when absent or not a string.
pub fn req_str(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// One optional string field, owned; empty strings count as absent.
pub fn opt_str(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// String field with a fallback default.
pub fn str_or<'a>(value: &'a Value, key: &str, fallback: &'a str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or(fallback)
}

/// Bool field with a fallback default.
pub fn bool_or(value: &Value, key: &str, fallback: bool) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(fallback)
}

/// Required array under `key`; `Err(message)` when absent or not an array.
pub fn rows_req<'a>(value: &'a Value, key: &str, message: &str) -> Result<&'a [Value], String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| message.to_string())
}

/// Optional u64 field.
pub fn u64_field(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

/// u64 field with a fallback default.
pub fn u64_or(value: &Value, key: &str, fallback: u64) -> u64 {
    u64_field(value, key).unwrap_or(fallback)
}
