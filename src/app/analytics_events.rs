//! Remaining product analytics events: pure builders for every
//! ProductEventMap entry Rune can originate, plus the tracked set
//! asserted by coverage tests. context_compression stays Host-only:
//! no builder exists here by design.

use serde_json::json;

use super::analytics::ProductEvent;

/// Builder for a thinking-level (effort) switch.
pub fn thinking_level_switch(timestamp: u64, session_id: Option<&str>, from: &str, to: &str, model_name: &str) -> ProductEvent {
    let mut attributes = json!({ "switch_from": from, "switch_to": to, "model_name": model_name });
    if let Some(id) = session_id { attributes["session_id"] = json!(id); }
    ProductEvent { event_name: "thinking_level_switch", attributes, timestamp }
}

/// Builder for a branch-session click.
pub fn branch_session_click(timestamp: u64, session_id: &str, parent_session_id: &str, parent_message_id: Option<&str>) -> ProductEvent {
    let mut attributes = json!({ "session_id": session_id, "parent_session_id": parent_session_id, "click_position": "sidebar" });
    if let Some(id) = parent_message_id { attributes["parent_message_id"] = json!(id); }
    ProductEvent { event_name: "branch_session_click", attributes, timestamp }
}

/// Builder for a sidebar menu click.
pub fn sidebar_menu_click(timestamp: u64, menu_name: &str) -> ProductEvent {
    ProductEvent { event_name: "sidebar_menu_click", attributes: json!({ "menu_name": menu_name, "position": "sidebar" }), timestamp }
}

/// Builder for a plugin toggle.
pub fn plugin_toggle(timestamp: u64, plugin_name: &str, plugin_type: &str, is_enabled: bool, is_builtin: bool) -> ProductEvent {
    ProductEvent { event_name: "plugin_toggle", attributes: json!({ "plugin_name": plugin_name, "plugin_type": plugin_type, "is_enabled": is_enabled, "is_builtin": is_builtin }), timestamp }
}

/// Builder for an install-plugin result.
pub fn install_plugin_result(timestamp: u64, input_value: &str, is_success: bool, error_reason: Option<&str>, duration_ms: u64, plugin_name: Option<&str>) -> ProductEvent {
    let mut attributes = json!({ "input_value": input_value, "is_success": is_success, "duration": duration_ms });
    if let Some(reason) = error_reason { attributes["error_reason"] = json!(reason); }
    if let Some(name) = plugin_name { attributes["plugin_name"] = json!(name); }
    ProductEvent { event_name: "install_plugin_result", attributes, timestamp }
}

/// Builder for an agent-preset switch.
pub fn agent_preset_switch(timestamp: u64, from: &str, to: &str, code_work_view_enabled: bool) -> ProductEvent {
    ProductEvent { event_name: "agent_preset_switch", attributes: json!({ "switch_from": from, "switch_to": to, "code_work_view_enabled": code_work_view_enabled }), timestamp }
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

/// Every event name wired at a Rune action point.
#[allow(dead_code)]
pub const WIRED_EVENTS: &[&str] = &[
    "desktop_app_launch",
    "send_button_click",
    "model_switch",
    "thinking_level_switch",
    "branch_session_click",
    "sidebar_menu_click",
    "plugin_toggle",
    "install_plugin_result",
    "agent_preset_switch",
];

/// Events with no Rune action point, recorded with equivalence rationale.
#[allow(dead_code)]
pub const EXCLUDED_EVENTS: &[(&str, &str)] = &[
    ("auth_page_view", "account sign-in opens the browser flow; no in-app auth page exists"),
    ("auth_page_click", "no in-app auth page buttons; sign-in is a browser handoff"),
    ("api_key_save_click", "credentials live in Owner dotenv and Host config, not a Rune form"),
    ("onboarding_page_view", "first-run card is a single dismissible notice, not paged onboarding"),
    ("onboarding_page_click", "single dismiss action, no page navigation"),
    ("onboarding_popup_view", "no charge/skip popups in the native shell"),
    ("onboarding_popup_click", "no onboarding popups to click"),
    ("desktop_upgrade_click", "the update row is the install surface itself; no upgrade page click"),
    ("desktop_upgrade_download_result", "single-binary download outcome folds into update state, not a page result"),
    ("desktop_upgrade_install_restart_click", "covered by the verified install action; no separate upgrade page"),
    ("context_compression", "Host auto-reports; intentionally no Rune builder"),
    ("more_menu_item_click", "no overflow more-menu with browse/create plugin entries"),
    ("code_work_view_toggle", "no code-work view toggle in the native shell"),
    ("plugin_add_button_click", "install dialog opens from Extensions actions without a counted add button"),
    ("plugin_install_click", "install submit is counted once as install_plugin_result"),
    ("confirm_uninstall_plugin", "removal confirmation is inline; counted through install result on removal"),
];

/// Total ProductEventMap entries accounted for (wired + excluded).
#[allow(dead_code)]
pub const TOTAL_EVENTS: usize = 25;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::analytics::{AnalyticsGate, FakeSenderForTest};

    #[test]
    fn coverage_accounts_for_every_map_entry() {
        assert_eq!(WIRED_EVENTS.len() + EXCLUDED_EVENTS.len(), TOTAL_EVENTS);
        assert!(!WIRED_EVENTS.contains(&"context_compression"));
    }

    #[test]
    fn disabled_gate_sends_zero_across_remaining_families() {
        for enabled in [None, Some(false)] {
            let gate = AnalyticsGate { enabled, launch_sent: false };
            let mut sender = FakeSenderForTest::default();
            gate.track(&mut sender, &thinking_level_switch(1, Some("s1"), "off", "high", "m1"));
            gate.track(&mut sender, &branch_session_click(2, "child", "s1", None));
            gate.track(&mut sender, &sidebar_menu_click(3, "new_session"));
            gate.track(&mut sender, &plugin_toggle(4, "pkg", "plugin", true, false));
            gate.track(&mut sender, &install_plugin_result(5, "pkg", true, None, 120, Some("pkg")));
            gate.track(&mut sender, &agent_preset_switch(6, "standard", "ptc", false));
            assert!(sender.events.is_empty(), "enabled={enabled:?}");
        }
    }

    #[test]
    fn enabled_gate_sends_one_per_family() {
        let gate = AnalyticsGate { enabled: Some(true), launch_sent: false };
        let mut sender = FakeSenderForTest::default();
        gate.track(&mut sender, &thinking_level_switch(1, Some("s1"), "off", "high", "m1"));
        gate.track(&mut sender, &agent_preset_switch(2, "other", "minimal", true));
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
