//! Agent preset document and composition wire types.

use serde_json::Value;

/// One preset declaration returned by `presets/read`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPresetDocument {
    /// Stable preset id.
    pub agent_preset: String,
    /// Declared child plugin list as entry-list YAML.
    pub content: String,
    /// Published display name.
    pub name: Option<String>,
    /// One-sentence description.
    pub description: Option<String>,
}

/// Effective enablement of one composition row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetRowEnabled {
    /// The row mounts (including under an enabled group).
    Enabled,
    /// The row or an ancestor group disables it.
    Disabled,
    /// A `!!js` condition decides at mount time.
    Conditional,
}

/// One plugin row returned by `presets/composition`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPresetCompositionRow {
    /// Entry id relative to the preset, when declared or mounted.
    pub entry_id: Option<String>,
    /// Module specifier the row names.
    pub module_name: String,
    /// Effective enablement including ancestor groups.
    pub enabled: PresetRowEnabled,
    /// The row's own `!!js` disabled expression, as text.
    pub condition: Option<String>,
    /// Root-fiber state name for a mounted revision row.
    pub fiber_state: Option<String>,
}

/// One preset beside its composition rows, returned by `presets/composition`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPresetComposition {
    /// Stable preset id.
    pub id: String,
    /// Published display name.
    pub name: Option<String>,
    /// One-sentence description.
    pub description: Option<String>,
    /// Whether a session naming no preset composes this one.
    pub is_default: bool,
    /// Why the preset's rows cannot be read.
    pub broken: Option<String>,
    /// Composition rows in composition order.
    pub rows: Vec<SdkPresetCompositionRow>,
}

/// Parse the `presets/read` result.
pub fn parse_preset_document(value: &Value) -> Result<SdkPresetDocument, String> {
    let agent_preset = value
        .get("agentPreset")
        .and_then(Value::as_str)
        .ok_or_else(|| "presets/read returned no agentPreset".to_string())?;
    let content = value
        .get("content")
        .and_then(Value::as_str)
        .ok_or_else(|| "presets/read returned no content".to_string())?;
    Ok(SdkPresetDocument {
        agent_preset: agent_preset.to_string(),
        content: content.to_string(),
        name: value.get("name").and_then(Value::as_str).map(str::to_string),
        description: value.get("description").and_then(Value::as_str).map(str::to_string),
    })
}

fn parse_row_enabled(value: Option<&Value>) -> Result<PresetRowEnabled, String> {
    match value {
        Some(Value::Bool(true)) => Ok(PresetRowEnabled::Enabled),
        Some(Value::Bool(false)) => Ok(PresetRowEnabled::Disabled),
        Some(Value::String(text)) if text == "conditional" => Ok(PresetRowEnabled::Conditional),
        _ => Err("presets/composition returned an unknown enablement".to_string()),
    }
}

/// Parse the `presets/composition` result.
pub fn parse_preset_composition(value: &Value) -> Result<Vec<SdkPresetComposition>, String> {
    let rows = value
        .get("presets")
        .and_then(Value::as_array)
        .ok_or_else(|| "presets/composition returned no presets array".to_string())?;
    let mut presets = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = row.get("id").and_then(Value::as_str) else {
            continue;
        };
        let mut composition_rows = Vec::new();
        if let Some(entries) = row.get("rows").and_then(Value::as_array) {
            for entry in entries {
                let Some(module_name) = entry.get("moduleName").and_then(Value::as_str) else {
                    continue;
                };
                composition_rows.push(SdkPresetCompositionRow {
                    entry_id: entry.get("entryId").and_then(Value::as_str).map(str::to_string),
                    module_name: module_name.to_string(),
                    enabled: parse_row_enabled(entry.get("enabled"))?,
                    condition: entry.get("condition").and_then(Value::as_str).map(str::to_string),
                    fiber_state: entry.get("fiberState").and_then(Value::as_str).map(str::to_string),
                });
            }
        }
        presets.push(SdkPresetComposition {
            id: id.to_string(),
            name: row.get("name").and_then(Value::as_str).map(str::to_string),
            description: row.get("description").and_then(Value::as_str).map(str::to_string),
            is_default: row.get("isDefault").and_then(Value::as_bool).unwrap_or(false),
            broken: row.get("broken").and_then(Value::as_str).map(str::to_string),
            rows: composition_rows,
        });
    }
    Ok(presets)
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_preset_document_and_composition() {
                assert!(parse_preset_document(&json!({})).is_err());
                assert!(parse_preset_composition(&json!({})).is_err());
                let document = parse_preset_document(&json!({"agentPreset": "minimal", "content": "- name: x\n"})).unwrap();
                assert_eq!(document.agent_preset, "minimal");
                let composition = parse_preset_composition(&json!({"presets": [{"id": "minimal", "isDefault": false, "rows": [{"entryId": "tool-x", "moduleName": "pkg-x", "enabled": "conditional", "condition": "process.platform === 'win32'"}]}]})).unwrap();
                assert_eq!(composition[0].rows[0].enabled, PresetRowEnabled::Conditional);
                assert_eq!(composition[0].rows[0].condition.as_deref(), Some("process.platform === 'win32'"));
    }
}
