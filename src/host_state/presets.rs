//! Agent preset document and composition wire types.

use serde_json::Value;

use crate::runtime::{bool_or, opt_str, req_str, rows_req};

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
    let agent_preset = req_str(value, "agentPreset")
        .ok_or_else(|| "presets/read returned no agentPreset".to_string())?;
    let content =
        req_str(value, "content").ok_or_else(|| "presets/read returned no content".to_string())?;
    Ok(SdkPresetDocument {
        agent_preset,
        content,
        name: opt_str(value, "name"),
        description: opt_str(value, "description"),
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
    let rows = rows_req(
        value,
        "presets",
        "presets/composition returned no presets array",
    )?;
    let mut presets = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = req_str(row, "id") else {
            continue;
        };
        let mut composition_rows = Vec::new();
        if let Some(entries) = row.get("rows").and_then(Value::as_array) {
            for entry in entries {
                let Some(module_name) = req_str(entry, "moduleName") else {
                    continue;
                };
                composition_rows.push(SdkPresetCompositionRow {
                    entry_id: opt_str(entry, "entryId"),
                    module_name,
                    enabled: parse_row_enabled(entry.get("enabled"))?,
                    condition: opt_str(entry, "condition"),
                    fiber_state: opt_str(entry, "fiberState"),
                });
            }
        }
        presets.push(SdkPresetComposition {
            id,
            name: opt_str(row, "name"),
            description: opt_str(row, "description"),
            is_default: bool_or(row, "isDefault", false),
            broken: opt_str(row, "broken"),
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
        let document =
            parse_preset_document(&json!({"agentPreset": "minimal", "content": "- name: x\n"}))
                .unwrap();
        assert_eq!(document.agent_preset, "minimal");
        let composition = parse_preset_composition(&json!({"presets": [{"id": "minimal", "isDefault": false, "rows": [{"entryId": "tool-x", "moduleName": "pkg-x", "enabled": "conditional", "condition": "process.platform === 'win32'"}]}]})).unwrap();
        assert_eq!(
            composition[0].rows[0].enabled,
            PresetRowEnabled::Conditional
        );
        assert_eq!(
            composition[0].rows[0].condition.as_deref(),
            Some("process.platform === 'win32'")
        );
    }
}
