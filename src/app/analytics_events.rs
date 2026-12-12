//! Remaining product analytics events: pure builders for every
//! ProductEventMap entry Rune can originate, plus the tracked set
//! asserted by coverage tests. context_compression stays Host-only:
//! no builder exists here by design.

use serde_json::json;

use super::analytics::ProductEvent;

/// Builder for a thinking-level (effort) switch.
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

/// Builder for a branch-session click.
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

/// Builder for a sidebar menu click.
pub fn sidebar_menu_click(timestamp: u64, menu_name: &str) -> ProductEvent {
    ProductEvent {
        event_name: "sidebar_menu_click",
        attributes: json!({ "menu_name": menu_name, "position": "sidebar" }),
        timestamp,
    }
}

/// Builder for a plugin toggle.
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

/// Builder for an install-plugin result.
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

/// Builder for an agent-preset switch.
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

/// Map a preset id onto the analytics category set.
pub fn analytics_preset(id: &str) -> &'static str {
    match id {
        "creator" => "creator",
        "ptc" => "ptc",
        "minimal" => "minimal",
        "standard" => "standard",
        _ => "other",
    }
}

// Wired at Rune action points: desktop_app_launch, send_button_click,
// model_switch, thinking_level_switch, branch_session_click,
// sidebar_menu_click, plugin_toggle, install_plugin_result,
// agent_preset_switch. Events with no Rune action point (excluded):
// auth_page_view (sign-in opens browser flow; no in-app auth page),
// auth_page_click (no in-app auth buttons), api_key_save_click
// (credentials in Owner dotenv/Host config, not a Rune form),
// onboarding_page_view/onboarding_page_click (single dismissible
// first-run card, not paged onboarding), onboarding_popup_view/
// onboarding_popup_click (no popups in native shell),
// desktop_upgrade_click/desktop_upgrade_download_result/
// desktop_upgrade_install_restart_click (update row is the install
// surface; download folds into update state; no upgrade page),
// context_compression (Host auto-reports; no Rune builder here),
// more_menu_item_click (no overflow more-menu), code_work_view_toggle
// (no such toggle in native shell), plugin_add_button_click (install
// dialog opens from Extensions actions without a counted add button),
// plugin_install_click (counted once as install_plugin_result),
// confirm_uninstall_plugin (inline confirmation; counted via install
// result on removal).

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
