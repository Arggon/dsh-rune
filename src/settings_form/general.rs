//! General-settings preference helpers over the settings form model.
//!
//! The Web General settings rows edit Host-backed namespaces shared with
//! every client: `ui-settings` (developer tools), `action-cards` (card
//! offers), `ui-chat` (transcript view, performance usage, link opening),
//! and `ui-conversation` (busy-Enter delivery). Values read from the raw
//! user layer first, then the resolved value, mirroring the permission
//! helpers; absent namespaces and fields fall back to the shipped defaults.

use serde_json::{Value, json};

use super::SettingsNamespace;

/// Namespace carrying the shared developer-tools switch.
pub const DEVELOPER_TOOLS_NS: &str = "ui-settings";
/// Namespace carrying the action-card offers switch.
pub const ACTION_CARDS_NS: &str = "action-cards";
/// Namespace carrying transcript, performance, and link-opening preferences.
pub const CHAT_NS: &str = "ui-chat";
/// Namespace carrying the busy-Enter delivery preference.
pub const CONVERSATION_NS: &str = "ui-conversation";

/// Transcript work-details modes the General row offers.
pub const TRANSCRIPT_VIEWS: [&str; 4] = ["compact", "standard", "detailed", "verbose"];
/// Performance and usage detail levels the General row offers.
pub const PERFORMANCE_USAGES: [&str; 2] = ["compact", "detailed"];
/// Chat link destinations the General row offers.
pub const LINK_OPENINGS: [&str; 2] = ["sidebar", "new-tab"];
/// Busy-Enter delivery modes the General row offers.
pub const BUSY_ENTERS: [&str; 2] = ["queue", "steer"];

/// The named namespace in a described set, when the runtime serves it.
pub fn general_namespace<'a>(
    namespaces: &'a [SettingsNamespace],
    ns: &str,
) -> Option<&'a SettingsNamespace> {
    namespaces.iter().find(|row| row.ns == ns)
}

fn field_value<'a>(namespace: &'a SettingsNamespace, field: &str) -> Option<&'a Value> {
    namespace
        .user
        .as_ref()
        .and_then(|user| user.get(field))
        .or_else(|| namespace.value.get(field))
}

/// Boolean preference: the hosted value when bool, else the default.
pub fn bool_pref(namespace: Option<&SettingsNamespace>, field: &str, default: bool) -> bool {
    namespace
        .and_then(|row| field_value(row, field))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

/// Enum preference: the hosted value when it is one of `allowed`, else the default.
pub fn enum_pref(
    namespace: Option<&SettingsNamespace>,
    field: &str,
    allowed: &[&str],
    default: &str,
) -> String {
    let hosted = namespace
        .and_then(|row| field_value(row, field))
        .and_then(Value::as_str);
    match hosted {
        Some(value) if allowed.contains(&value) => value.to_string(),
        _ => default.to_string(),
    }
}

/// Transcript view with the legacy two-mode values read as `detailed`
/// (matching the Web policy, which never writes them back).
pub fn transcript_view(namespace: Option<&SettingsNamespace>) -> String {
    let hosted = namespace
        .and_then(|row| field_value(row, TRANSCRIPT_VIEW_FIELD))
        .and_then(Value::as_str);
    match hosted {
        Some("normal" | "expanded") => "detailed".to_string(),
        Some(value) if TRANSCRIPT_VIEWS.contains(&value) => value.to_string(),
        _ => "detailed".to_string(),
    }
}

/// Field carrying the transcript view in the `ui-chat` namespace.
pub const TRANSCRIPT_VIEW_FIELD: &str = "transcriptView";

/// The choice after `current` in a cycle list, wrapping at the end; an
/// unknown current value starts at the first choice.
pub fn next_choice(current: &str, choices: &[&str]) -> String {
    match choices.iter().position(|choice| *choice == current) {
        Some(index) => choices[(index + 1) % choices.len()].to_string(),
        None => choices.first().unwrap_or(&"").to_string(),
    }
}

/// Path operation writing one General preference field.
pub fn pref_set_op(field: &str, value: Value) -> Value {
    json!({"op": "set", "path": [field], "value": value})
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ns(name: &str, value: Value, user: Option<Value>) -> SettingsNamespace {
        SettingsNamespace {
            ns: name.into(),
            revision: 3,
            value,
            base: json!({}),
            user,
            secrets: vec![],
            schema: json!({}),
        }
    }

    #[test]
    fn absent_namespace_uses_shipped_defaults() {
        assert!(bool_pref(None, "enabled", true));
        assert_eq!(
            enum_pref(None, "linkOpening", &LINK_OPENINGS, "sidebar"),
            "sidebar"
        );
        assert_eq!(transcript_view(None), "detailed");
        assert_eq!(enum_pref(None, "busyEnter", &BUSY_ENTERS, "queue"), "queue");
    }

    #[test]
    fn user_layer_wins_over_resolved_value() {
        let row = ns(
            "ui-chat",
            json!({"linkOpening": "sidebar"}),
            Some(json!({"linkOpening": "new-tab"})),
        );
        assert_eq!(
            enum_pref(Some(&row), "linkOpening", &LINK_OPENINGS, "sidebar"),
            "new-tab"
        );
        let dev = ns(
            "ui-settings",
            json!({"enabled": true}),
            Some(json!({"enabled": false})),
        );
        assert!(!bool_pref(Some(&dev), "enabled", true));
    }

    #[test]
    fn invalid_hosted_values_fall_back() {
        let row = ns(
            "ui-chat",
            json!({"performanceUsage": "loud", "transcriptView": 7}),
            None,
        );
        assert_eq!(
            enum_pref(
                Some(&row),
                "performanceUsage",
                &PERFORMANCE_USAGES,
                "detailed"
            ),
            "detailed"
        );
        assert_eq!(transcript_view(Some(&row)), "detailed");
    }

    #[test]
    fn legacy_transcript_values_read_as_detailed() {
        for legacy in ["normal", "expanded"] {
            let row = ns("ui-chat", json!({"transcriptView": legacy}), None);
            assert_eq!(transcript_view(Some(&row)), "detailed");
        }
        let row = ns("ui-chat", json!({"transcriptView": "verbose"}), None);
        assert_eq!(transcript_view(Some(&row)), "verbose");
    }

    #[test]
    fn next_choice_cycles_and_wraps() {
        assert_eq!(next_choice("queue", &BUSY_ENTERS), "steer");
        assert_eq!(next_choice("steer", &BUSY_ENTERS), "queue");
        assert_eq!(next_choice("bogus", &LINK_OPENINGS), "sidebar");
        assert_eq!(
            pref_set_op("enabled", json!(false)),
            json!({"op": "set", "path": ["enabled"], "value": false})
        );
    }
}
