use serde_json::Value;

use crate::runtime::{bool_or, opt_str, req_str, rows_req};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPresetDocument {
    pub agent_preset: String,
    pub content: String,
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetRowEnabled {
    Enabled,
    Disabled,
    Conditional,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPresetCompositionRow {
    pub entry_id: Option<String>,
    pub module_name: String,
    pub enabled: PresetRowEnabled,
    pub condition: Option<String>,
    pub fiber_state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPresetComposition {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub is_default: bool,
    pub broken: Option<String>,
    pub rows: Vec<SdkPresetCompositionRow>,
}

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
