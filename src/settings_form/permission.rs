//! Permission namespace helpers over the settings form model.

use serde_json::{Value, json};

use super::SettingsNamespace;
use super::reset::overridden;

/// Settings namespace key for the permission presets service.
pub const PERMISSION_NS: &str = "permission";

/// Shipped permission preset keys offered when the describe value carries
/// no `presets` table.
pub const SHIPPED_PERMISSION_PRESETS: [&str; 3] =
    ["read-only", "workspace-write", "danger-full-access"];

/// Preset requiring a two-step confirmation before it is written.
pub const DANGER_PERMISSION_PRESET: &str = "danger-full-access";

/// The permission namespace in a described set, when the runtime serves it.
pub fn permission_namespace(namespaces: &[SettingsNamespace]) -> Option<&SettingsNamespace> {
    namespaces.iter().find(|row| row.ns == PERMISSION_NS)
}

/// Durable default preset: the raw user layer wins over the resolved value.
pub fn permission_current(namespace: &SettingsNamespace) -> String {
    let from_user = namespace
        .user
        .as_ref()
        .and_then(|user| user.get("defaultPreset"))
        .and_then(Value::as_str);
    let from_value = namespace.value.get("defaultPreset").and_then(Value::as_str);
    from_user
        .or(from_value)
        .unwrap_or("workspace-write")
        .to_string()
}

/// Composition base default preset a reset reverts to.
pub fn permission_base(namespace: &SettingsNamespace) -> String {
    namespace
        .base
        .get("defaultPreset")
        .and_then(Value::as_str)
        .unwrap_or("workspace-write")
        .to_string()
}

/// Selectable default presets: keys of the `presets` table in the describe
/// value when present, else the shipped keys. The current default is
/// always included, even when the table does not advertise it.
pub fn permission_options(namespace: &SettingsNamespace) -> Vec<String> {
    let table = namespace
        .value
        .get("presets")
        .and_then(Value::as_object)
        .filter(|table| !table.is_empty());
    let mut options: Vec<String> = match table {
        Some(table) => table.keys().cloned().collect(),
        None => SHIPPED_PERMISSION_PRESETS
            .iter()
            .map(|preset| preset.to_string())
            .collect(),
    };
    let current = permission_current(namespace);
    if !options.contains(&current) {
        options.push(current);
    }
    options
}

/// Whether the durable default is user-overridden (resettable to base).
pub fn permission_is_overridden(namespace: &SettingsNamespace) -> bool {
    overridden(namespace, &["defaultPreset".to_string()])
}

/// What a preset selection click should do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PermissionAction {
    /// Write the preset now.
    Proceed,
    /// Show the confirmation step first (danger preset, not yet confirmed).
    NeedsConfirm,
}

/// Decide whether selecting `preset` writes now or needs confirmation.
pub fn permission_selection_action(preset: &str, confirm_pending: bool) -> PermissionAction {
    if preset == DANGER_PERMISSION_PRESET && !confirm_pending {
        PermissionAction::NeedsConfirm
    } else {
        PermissionAction::Proceed
    }
}

/// Path operation writing the durable default preset.
pub fn permission_set_op(preset: &str) -> Value {
    json!({"op": "set", "path": ["defaultPreset"], "value": preset})
}

/// Path operation unsetting the durable default preset (reset to base).
pub fn permission_unset_op() -> Value {
    json!({"op": "unset", "path": ["defaultPreset"]})
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn permission_ns(value: Value, base: Value, user: Option<Value>) -> SettingsNamespace {
        SettingsNamespace {
            ns: PERMISSION_NS.into(),
            revision: 5,
            value,
            base,
            user,
            secrets: vec![],
            schema: json!({}),
        }
    }

    #[test]
    fn permission_options_fall_back_to_shipped_presets_and_include_current() {
        let namespace = permission_ns(
            json!({"defaultPreset": "workspace-write"}),
            json!({"defaultPreset": "read-only"}),
            None,
        );
        assert_eq!(
            permission_options(&namespace),
            vec!["read-only", "workspace-write", "danger-full-access"]
        );
        assert_eq!(permission_current(&namespace), "workspace-write");
        assert!(!permission_is_overridden(&namespace));
    }

    #[test]
    fn permission_options_derive_from_presets_table_and_always_include_current() {
        let namespace = permission_ns(
            json!({
                "defaultPreset": "ops-only",
                "presets": {"alpha": {}, "beta": {}}
            }),
            json!({"defaultPreset": "alpha"}),
            Some(json!({"defaultPreset": "ops-only"})),
        );
        let options = permission_options(&namespace);
        assert!(options.contains(&"alpha".to_string()));
        assert!(options.contains(&"beta".to_string()));
        assert!(
            options.contains(&"ops-only".to_string()),
            "current always included"
        );
        assert_eq!(permission_current(&namespace), "ops-only");
        assert!(permission_is_overridden(&namespace));
        assert_eq!(permission_base(&namespace), "alpha");
    }

    #[test]
    fn permission_user_layer_wins_over_resolved_value_for_current() {
        let namespace = permission_ns(
            json!({"defaultPreset": "danger-full-access"}),
            json!({"defaultPreset": "read-only"}),
            Some(json!({"defaultPreset": "workspace-write"})),
        );
        assert_eq!(permission_current(&namespace), "workspace-write");
    }

    #[test]
    fn permission_danger_selection_needs_confirmation_once() {
        assert_eq!(
            permission_selection_action("danger-full-access", false),
            PermissionAction::NeedsConfirm
        );
        assert_eq!(
            permission_selection_action("danger-full-access", true),
            PermissionAction::Proceed
        );
        assert_eq!(
            permission_selection_action("read-only", false),
            PermissionAction::Proceed
        );
        assert_eq!(
            permission_set_op("read-only"),
            json!({"op": "set", "path": ["defaultPreset"], "value": "read-only"})
        );
        assert_eq!(
            permission_unset_op(),
            json!({"op": "unset", "path": ["defaultPreset"]})
        );
    }
}
