//! Small pure helpers shared by app modules.

use serde_json::Value;

use super::types::{Question, QuestionOption};

pub(super) fn parse_question(value: &Value) -> Option<Question> {
    let id = value.get("id")?.as_str()?.to_string();
    let question = value.get("question")?.as_str()?.to_string();
    let options = value
        .get("options")
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .filter_map(|option| {
                    Some(QuestionOption {
                        label: option.get("label")?.as_str()?.to_string(),
                        description: option
                            .get("description")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Question {
        id,
        question,
        detail: value
            .get("detail")
            .and_then(Value::as_str)
            .map(str::to_string),
        header: value
            .get("header")
            .and_then(Value::as_str)
            .map(str::to_string),
        options,
        multi: value
            .get("multiSelect")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        selected: Vec::new(),
    })
}

pub(super) fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let bits = (first << 16) | (second << 8) | third;
        encoded.push(ALPHABET[(bits >> 18) as usize & 63] as char);
        encoded.push(ALPHABET[(bits >> 12) as usize & 63] as char);
        encoded.push(if chunk.len() > 1 {
            ALPHABET[(bits >> 6) as usize & 63] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            ALPHABET[bits as usize & 63] as char
        } else {
            '='
        });
    }
    encoded
}
