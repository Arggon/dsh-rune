//! SDK-shaped result synthesis for gateway values that differ by wrapper.
//! Extracted from mapping.rs (line cap); `apply_shape` is re-exported there.

use serde_json::{Value, json};

use super::Shape;

/// Reshape one successful gateway result into the value the corresponding
/// Bridge response handler parses. Unknown shapes pass through untouched.
pub(crate) fn apply_shape(shape: Shape, value: Value) -> Value {
    match shape {
        Shape::Passthrough => value,
        Shape::Wrap { key } => {
            if value
                .as_object()
                .is_some_and(|object| object.contains_key(key))
            {
                value
            } else {
                json!({ key: value })
            }
        }
        Shape::CommandList => {
            if value.is_array() {
                json!({ "commands": value })
            } else {
                value
            }
        }
        Shape::ConnectorList => {
            let rows = value.as_array().cloned().unwrap_or_default();
            let connectors: Vec<Value> = rows
                .iter()
                .map(|row| {
                    let authorization = row.get("authorization").map(|auth| {
                        json!({
                            "phase": auth.get("phase").cloned().unwrap_or(Value::Null),
                            "url": auth.get("authorizationUrl").cloned().or_else(|| auth.get("url").cloned()).unwrap_or(Value::Null),
                        })
                    });
                    let mut shaped = json!({
                        "name": row.get("name").cloned().unwrap_or(Value::Null),
                        "configured": row.get("configured").cloned().unwrap_or_else(|| json!(true)),
                        "state": row.get("state").cloned().or_else(|| row.get("status").cloned()).unwrap_or_else(|| json!("unknown")),
                    });
                    if let Some(authorization) = authorization {
                        shaped["authorization"] = authorization;
                    }
                    shaped
                })
                .collect();
            json!({ "connectors": connectors })
        }
        Shape::PluginChange => {
            let mut value = value;
            let target = value.get("target").cloned();
            if let (Some(object), Some(target)) = (value.as_object_mut(), target) {
                object.entry("bundle".to_string()).or_insert(target);
            }
            value
        }
        Shape::PluginInstallWait => {
            if value.is_null() {
                json!({ "result": null })
            } else {
                json!({ "result": apply_shape(Shape::PluginChange, value) })
            }
        }
        Shape::PresetSelection => {
            if let Some(text) = value.as_str() {
                json!({ "agentPreset": text })
            } else {
                value
            }
        }
        Shape::AccountProfile => {
            if value.is_null() {
                json!({ "status": "unavailable" })
            } else {
                json!({ "status": "ready", "value": value })
            }
        }
        Shape::AccountBalance => {
            if value.is_null() {
                json!({ "status": "unavailable" })
            } else {
                json!({
                    "status": "ready",
                    "value": value.get("wallets").cloned().unwrap_or_else(|| json!([])),
                    "bonusWallets": value.get("bonusWallets").cloned().unwrap_or_else(|| json!([])),
                })
            }
        }
        Shape::AccountNotifications => {
            if value.is_null() {
                json!({ "notifications": [] })
            } else if value
                .as_object()
                .is_some_and(|object| object.contains_key("notifications"))
            {
                value
            } else {
                json!({ "notifications": value })
            }
        }
        Shape::ConnectorAuthorization => {
            let mut authorization = json!({
                "id": value.get("id").cloned().unwrap_or(Value::Null),
                "phase": value.get("phase").cloned().unwrap_or(Value::Null),
            });
            if let Some(url) = value.get("authorizationUrl").or_else(|| value.get("url")) {
                authorization["url"] = url.clone();
            }
            if let Some(error) = value.get("lastError").or_else(|| value.get("error")) {
                authorization["error"] = error.clone();
            }
            authorization
        }
        Shape::PresetComposition => {
            const FIBER_STATES: [&str; 6] = [
                "PENDING",
                "LOADING",
                "ACTIVE",
                "FAILED",
                "DISPOSED",
                "UNLOADING",
            ];
            let rows = value.as_array().cloned().unwrap_or_default();
            let presets: Vec<Value> = rows
                .iter()
                .map(|row| {
                    let mut preset = json!({
                        "id": row.get("id").cloned().unwrap_or(Value::Null),
                        "isDefault": row.get("isDefault").cloned().unwrap_or_else(|| json!(false)),
                    });
                    for key in ["name", "description", "broken"] {
                        if let Some(field) = row.get(key) {
                            preset[key] = field.clone();
                        }
                    }
                    let composition_rows: Vec<Value> = row
                        .get("rows")
                        .and_then(Value::as_array)
                        .map(|entries| {
                            entries
                                .iter()
                                .map(|entry| {
                                    let mut shaped = json!({
                                        "entryId": entry.get("entryId").cloned().unwrap_or(Value::Null),
                                        "moduleName": entry.get("moduleName").cloned().unwrap_or(Value::Null),
                                        "enabled": entry.get("enabled").cloned().unwrap_or(Value::Null),
                                    });
                                    if let Some(condition) = entry.get("condition") {
                                        shaped["condition"] = condition.clone();
                                    }
                                    if let Some(state) = entry.get("fiberState") {
                                        if let Some(index) = state.as_u64() {
                                            if let Some(name) = FIBER_STATES.get(index as usize) {
                                                shaped["fiberState"] = json!(name);
                                            }
                                        } else {
                                            shaped["fiberState"] = state.clone();
                                        }
                                    }
                                    shaped
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    preset["rows"] = Value::Array(composition_rows);
                    preset
                })
                .collect();
            json!({ "presets": presets })
        }
        Shape::SessionStatusList => {
            let items = value.get("items").cloned().unwrap_or_else(|| json!([]));
            json!({ "items": items })
        }
        Shape::FeedbackValue => json!({ "value": value }),
        Shape::ContextPressure => value
            .get("values")
            .and_then(|values| values.get("contextPressure"))
            .cloned()
            .unwrap_or_else(|| json!({})),
    }
}
