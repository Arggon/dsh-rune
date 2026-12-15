use serde_json::json;

use super::analytics::ProductEvent;

pub fn thinking_level_switch(
    timestamp: u64,
    session_id: Option<&str>,
    from: &str,
    to: &str,
    model_name: &str,
) -> ProductEvent {
    let mut attributes = json!({ "switch_from": from, "switch_to": to, "model_name": model_name });
    if let Some(id) = session_id {
        attributes["session_id"] = json!(id);
    }
    ProductEvent {
        event_name: "thinking_level_switch",
        attributes,
        timestamp,
    }
}

pub fn branch_session_click(
    timestamp: u64,
    session_id: &str,
    parent_session_id: &str,
    parent_message_id: Option<&str>,
) -> ProductEvent {
    let mut attributes = json!({ "session_id": session_id, "parent_session_id": parent_session_id, "click_position": "sidebar" });
    if let Some(id) = parent_message_id {
        attributes["parent_message_id"] = json!(id);
    }
    ProductEvent {
        event_name: "branch_session_click",
        attributes,
        timestamp,
    }
}

pub fn sidebar_menu_click(timestamp: u64, menu_name: &str) -> ProductEvent {
    ProductEvent {
        event_name: "sidebar_menu_click",
        attributes: json!({ "menu_name": menu_name, "position": "sidebar" }),
        timestamp,
    }
}

pub fn plugin_toggle(
    timestamp: u64,
    plugin_name: &str,
    plugin_type: &str,
    is_enabled: bool,
    is_builtin: bool,
) -> ProductEvent {
    ProductEvent {
        event_name: "plugin_toggle",
        attributes: json!({ "plugin_name": plugin_name, "plugin_type": plugin_type, "is_enabled": is_enabled, "is_builtin": is_builtin }),
        timestamp,
    }
}

pub fn install_plugin_result(
    timestamp: u64,
    input_value: &str,
    is_success: bool,
    error_reason: Option<&str>,
    duration_ms: u64,
    plugin_name: Option<&str>,
) -> ProductEvent {
    let mut attributes =
        json!({ "input_value": input_value, "is_success": is_success, "duration": duration_ms });
    if let Some(reason) = error_reason {
        attributes["error_reason"] = json!(reason);
    }
    if let Some(name) = plugin_name {
        attributes["plugin_name"] = json!(name);
    }
    ProductEvent {
        event_name: "install_plugin_result",
        attributes,
        timestamp,
    }
}

pub fn agent_preset_switch(
    timestamp: u64,
    from: &str,
    to: &str,
    code_work_view_enabled: bool,
) -> ProductEvent {
    ProductEvent {
        event_name: "agent_preset_switch",
        attributes: json!({ "switch_from": from, "switch_to": to, "code_work_view_enabled": code_work_view_enabled }),
        timestamp,
    }
}

pub fn analytics_preset(id: &str) -> &'static str {
    match id {
        "creator" => "creator",
        "ptc" => "ptc",
        "minimal" => "minimal",
        "standard" => "standard",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::analytics::{AnalyticsGate, FakeSenderForTest};

    #[test]
    fn disabled_gate_sends_zero_across_remaining_families() {
        for enabled in [None, Some(false)] {
            let gate = AnalyticsGate {
                enabled,
                launch_sent: false,
            };
            let mut sender = FakeSenderForTest::default();
            gate.track(
                &mut sender,
                &thinking_level_switch(1, Some("s1"), "off", "high", "m1"),
            );
            gate.track(&mut sender, &branch_session_click(2, "child", "s1", None));
            gate.track(&mut sender, &sidebar_menu_click(3, "new_session"));
            gate.track(&mut sender, &plugin_toggle(4, "pkg", "plugin", true, false));
            gate.track(
                &mut sender,
                &install_plugin_result(5, "pkg", true, None, 120, Some("pkg")),
            );
            gate.track(
                &mut sender,
                &agent_preset_switch(6, "standard", "ptc", false),
            );
            assert!(sender.events.is_empty(), "enabled={enabled:?}");
        }
    }

    #[test]
    fn enabled_gate_sends_one_per_family() {
        let gate = AnalyticsGate {
            enabled: Some(true),
            launch_sent: false,
        };
        let mut sender = FakeSenderForTest::default();
        gate.track(
            &mut sender,
            &thinking_level_switch(1, Some("s1"), "off", "high", "m1"),
        );
        gate.track(
            &mut sender,
            &agent_preset_switch(2, "other", "minimal", true),
        );
        assert_eq!(sender.events.len(), 2);
        assert_eq!(sender.events[0].event_name, "thinking_level_switch");
        assert_eq!(sender.events[0].attributes["model_name"], json!("m1"));
    }

    #[test]
    fn preset_categories_map_builtins_and_other() {
        assert_eq!(analytics_preset("ptc"), "ptc");
        assert_eq!(analytics_preset("custom-thing"), "other");
    }
}
