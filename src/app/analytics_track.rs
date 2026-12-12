//! Analytics action points: track helpers called at submit, route,
//! effort, preset, plugin, sidebar, and fork sites. Every helper goes
//! through the policy gate; disabled or unreadable sends nothing.

use super::App;
use super::analytics::{SendButtonClick, now_ms, send_button_click};
use super::analytics_events::{analytics_preset, thinking_level_switch};
use crate::model::RunStatus;

impl App {
    /// Track one send-button click at the composer submit site.
    pub(super) fn track_send(&mut self) {
        let busy = matches!(self.session.status, RunStatus::Running) || self.awaiting_turn;
        let msg_type = if busy {
            if self.busy_enter_steers() {
                "steer"
            } else {
                "queue"
            }
        } else {
            "default"
        };
        let run_mode = if self.session.plan {
            "plan"
        } else if crate::app::current_goal(&self.session).is_some() {
            "goal"
        } else {
            "default"
        };
        let is_new = self.session.turns.is_empty();
        let preset = if is_new {
            self.staged_preset.clone()
        } else {
            self.session.preset.clone()
        };
        let session_id = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        let event = send_button_click(
            now_ms(),
            SendButtonClick {
                session_id: session_id.as_deref(),
                model_name: Some(&self.config.model),
                thinking_effort: self.config.effort.as_deref(),
                run_mode,
                msg_type,
                is_new_session: is_new,
                agent_preset: preset.as_deref().map(analytics_preset),
            },
        );
        self.track_product_event(&event);
    }

    /// Track a model route switch (provider or model change).
    pub(super) fn track_model_switch(&mut self, from_model: &str, to_model: &str) {
        if from_model == to_model {
            return;
        }
        let session_id = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        let event =
            super::analytics::model_switch(now_ms(), session_id.as_deref(), from_model, to_model);
        self.track_product_event(&event);
    }

    /// Track a reasoning-effort switch at the current model.
    pub(super) fn track_thinking_switch(&mut self, from: &str, to: &str) {
        if from == to {
            return;
        }
        let session_id = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        let model = self.config.model.clone();
        let event = thinking_level_switch(now_ms(), session_id.as_deref(), from, to, &model);
        self.track_product_event(&event);
    }

    /// Track a sidebar menu click.
    pub fn track_sidebar_click(&mut self, menu_name: &str) {
        let event = super::analytics_events::sidebar_menu_click(now_ms(), menu_name);
        self.track_product_event(&event);
    }

    /// Track a plugin enable/disable toggle.
    pub(super) fn track_plugin_toggle(&mut self, package: &str, enabled: bool) {
        let kind = if package.starts_with('@') || package.contains('/') {
            "plugin"
        } else {
            "bundle"
        };
        let event = super::analytics_events::plugin_toggle(now_ms(), package, kind, enabled, false);
        self.track_product_event(&event);
    }

    /// Track an install/remove outcome.
    pub(super) fn track_install_result(
        &mut self,
        input: &str,
        success: bool,
        reason: Option<&str>,
        duration_ms: u64,
    ) {
        let event = super::analytics_events::install_plugin_result(
            now_ms(),
            input,
            success,
            reason,
            duration_ms,
            Some(input),
        );
        self.track_product_event(&event);
    }

    /// Track a branch (fork) click from the sidebar.
    pub(super) fn track_branch_click(&mut self, parent_id: &str) {
        let event =
            super::analytics_events::branch_session_click(now_ms(), parent_id, parent_id, None);
        self.track_product_event(&event);
    }

    /// Track an agent-preset switch.
    pub(super) fn track_preset_switch(&mut self, from: Option<&str>, to: &str) {
        let from_cat = from.map(analytics_preset).unwrap_or("other");
        let to_cat = analytics_preset(to);
        if from_cat == to_cat && from.is_some() {
            return;
        }
        let event = super::analytics_events::agent_preset_switch(now_ms(), from_cat, to_cat, false);
        self.track_product_event(&event);
    }
}
