//! Shared General preferences: Host-backed reads, revision-fenced writes,
//! and the local behaviors they drive (busy-Enter steering, chat links).

use rune::Tx;
use serde_json::Value;

use crate::settings_form;

use super::App;

impl App {
    fn general_row(&self, ns: &str) -> Option<&crate::settings_form::SettingsNamespace> {
        self.settings_namespaces
            .as_deref()
            .and_then(|rows| settings_form::general_namespace(rows, ns))
    }

    /// Persist the interface language, switch the catalog, and repaint.
    pub fn set_language(&mut self, id: &str, tx: &mut Tx) {
        self.session_state.language = Some(id.to_string());
        self.session_state.save();
        crate::i18n::activate_saved(Some(id));
        tx.instant();
    }

    /// Whether developer tools are enabled; absent namespace keeps them
    /// visible until a describe lands.
    pub fn developer_tools_enabled(&self) -> bool {
        settings_form::bool_pref(
            self.general_row(settings_form::DEVELOPER_TOOLS_NS),
            "enabled",
            true,
        )
    }

    /// Whether action-card offers are enabled on the Host.
    pub fn action_cards_enabled(&self) -> bool {
        settings_form::bool_pref(
            self.general_row(settings_form::ACTION_CARDS_NS),
            "enabled",
            true,
        )
    }

    /// Busy-Enter delivery mode (`queue` or `steer`).
    pub fn busy_enter(&self) -> String {
        settings_form::enum_pref(
            self.general_row(settings_form::CONVERSATION_NS),
            "busyEnter",
            &settings_form::BUSY_ENTERS,
            "queue",
        )
    }

    /// Whether plain Enter while busy steers instead of queueing.
    pub fn busy_enter_steers(&self) -> bool {
        self.busy_enter() == "steer"
    }

    /// Chat link destination (`sidebar` embedded browser or `new-tab` external).
    pub fn link_opening(&self) -> String {
        settings_form::enum_pref(
            self.general_row(settings_form::CHAT_NS),
            "linkOpening",
            &settings_form::LINK_OPENINGS,
            "sidebar",
        )
    }

    /// Performance and usage detail level (`compact` or `detailed`).
    pub fn performance_usage(&self) -> String {
        settings_form::enum_pref(
            self.general_row(settings_form::CHAT_NS),
            "performanceUsage",
            &settings_form::PERFORMANCE_USAGES,
            "detailed",
        )
    }

    /// Transcript work-details mode.
    pub fn transcript_view(&self) -> String {
        settings_form::transcript_view(self.general_row(settings_form::CHAT_NS))
    }

    /// Write one General preference through the revision-fenced settings
    /// mutate; the response folds back into `settings_namespaces`.
    pub fn set_general_pref(&mut self, ns: &str, field: &str, value: Value, tx: &mut Tx) {
        let Some(namespace) = self.general_row(ns).cloned() else {
            self.settings_error = Some(format!("{ns} settings are not served by this runtime."));
            return;
        };
        let ops = vec![settings_form::pref_set_op(field, value)];
        if let Some(bridge) = &self.bridge {
            self.settings_save_request = Some(bridge.settings_mutate(ns, &ops, namespace.revision));
            self.settings_busy = true;
            self.settings_error = None;
        } else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
        }
    }

    /// Open a chat link at the configured destination: the embedded browser
    /// pane for `sidebar`, the system browser otherwise (and whenever the
    /// embedded browser is unavailable).
    pub fn open_chat_link(&mut self, url: &str, tx: &mut Tx) {
        let web = url.starts_with("http://") || url.starts_with("https://");
        if web && self.link_opening() == "sidebar" && self.browser.is_some() {
            self.open_browser_url(url, tx);
        } else {
            self.open_url(url, tx);
        }
    }
}
