use std::sync::mpsc;

use rune::{TextEdit, Tx};
use serde_json::Value;

use super::types::*;

use super::App;

impl App {
    pub fn refresh_panels(&mut self) {
        if self.panel_busy {
            return;
        }
        if self.panel_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.panel_tx = Some(tx);
            self.panel_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.panel_tx.clone(), self.wake.clone()) else {
            return;
        };
        let home = crate::history::home();
        let repo_root = self.config.repo_root.clone();
        self.panel_busy = true;
        self.panel_error = None;
        self.request_host_state();
        let _ = std::thread::Builder::new()
            .name("dsh-panel-read".into())
            .spawn(move || {
                let workspaces = home
                    .as_deref()
                    .map(crate::dsh_state::read_workspaces)
                    .unwrap_or_default();
                let automation = home
                    .as_deref()
                    .map(crate::dsh_state::read_automation)
                    .unwrap_or_default();
                let (profile, error) =
                    match crate::dsh_state::read_profile(&repo_root, home.as_deref(), "sdk") {
                        Ok(profile) => (Some(profile), None),
                        Err(error) => (None, Some(error)),
                    };
                let plugin_versions = profile
                    .as_ref()
                    .map(|profile| crate::dsh_state::read_plugin_versions(&repo_root, profile))
                    .unwrap_or_default();
                let connectors =
                    crate::connectors::read_connectors(&repo_root, "sdk").unwrap_or_default();
                let profile_files = crate::history::home()
                    .map(|home| crate::connectors::profile_files(&home, "sdk"));
                let _ = tx.send(PanelEvent::Loaded(Box::new(PanelLoaded {
                    workspaces,
                    automation,
                    profile,
                    plugin_versions,
                    connectors,
                    profile_files,
                })));
                wake();
                if let Some(error) = error {
                    let _ = tx.send(PanelEvent::Failed(error));
                }
            });
    }

    pub(super) fn request_connector_auth_refresh(&mut self) -> bool {
        if !self.phase.is_ready() || self.connectors_request.is_some() {
            return false;
        }
        let Some(bridge) = &self.bridge else {
            return false;
        };
        self.connectors_request = Some(bridge.connectors_list());
        true
    }

    pub(super) fn sync_connector_auth_from_live(&mut self) -> bool {
        let Some(server) = self.connector_auth.as_ref().map(|auth| auth.server.clone()) else {
            return false;
        };
        let Some(row) = self
            .sdk_connectors
            .as_ref()
            .and_then(|connectors| connectors.iter().find(|row| row.name == server))
            .cloned()
        else {
            return false;
        };
        let Some(auth) = &mut self.connector_auth else {
            return false;
        };
        let mut changed = false;
        if let Some(phase) = &row.authorization
            && phase != &auth.phase
        {
            auth.phase = phase.clone();
            changed = true;
        }
        if row.url != auth.url {
            auth.url = row.url.clone();
            changed = true;
        }
        if row.state == "connected" && auth.phase != "connected" {
            auth.phase = "connected".to_string();
            changed = true;
        }
        changed
    }

    pub fn request_host_state(&mut self) {
        if !self.phase.is_ready() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.plugins_request.is_none() {
            self.plugins_request = Some(bridge.plugins_list());
        }
        if self.connectors_request.is_none() {
            self.connectors_request = Some(bridge.connectors_list());
        }
        if self.bundles_request.is_none() {
            self.bundles_request = Some(bridge.plugins_bundles());
        }
        if self.presets_request.is_none() {
            self.presets_request = Some(bridge.presets_list());
        }
        if self.schedule_catalog_request.is_none() {
            self.schedule_catalog_request = Some(bridge.schedule_catalog());
        }
        self.fetch_session_status();
        self.fetch_context_pressure();
    }

    pub fn toggle_plugin_live(
        &mut self,
        entry_id: Option<&str>,
        profile_id: String,
        package: String,
        enabled: bool,
    ) {
        if self.phase.is_ready()
            && let (Some(bridge), Some(entry_id)) = (&self.bridge, entry_id)
        {
            self.plugin_toggle_request = Some(bridge.set_plugin_enabled(entry_id, enabled));
            self.track_plugin_toggle(&package, enabled);
            return;
        }
        self.toggle_plugin(profile_id, package, enabled);
    }

    pub fn restart_connector(&mut self, name: &str) {
        if let Some(bridge) = &self.bridge {
            self.connector_restart_request = Some(bridge.restart_connector(name));
        }
    }

    pub fn authorize_connector(&mut self, name: &str) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.connector_auth_request = Some(bridge.authorize_connector(name));
        self.connector_auth = Some(ConnectorAuth {
            server: name.to_string(),
            attempt: String::new(),
            phase: "starting".into(),
            url: None,
            error: None,
        });
        self.overlay = Overlay::ConnectorAuth;
        self.connector_auth_poll_at = self.now + 1.0;
    }

    pub fn cancel_connector_auth(&mut self) {
        let Some(auth) = &self.connector_auth else {
            return;
        };
        if auth.attempt.is_empty() {
            return;
        }
        let (name, attempt) = (auth.server.clone(), auth.attempt.clone());
        if let Some(bridge) = &self.bridge {
            self.connector_auth_cancel_request =
                Some(bridge.cancel_connector_authorization(&name, &attempt));
        }
    }

    pub fn sign_out_connector(&mut self) {
        let Some(auth) = &self.connector_auth else {
            return;
        };
        self.sign_out_connector_named(&auth.server.clone());
    }

    pub fn sign_out_connector_named(&mut self, name: &str) {
        if let Some(bridge) = &self.bridge {
            self.connector_signout_request = Some(bridge.sign_out_connector(name));
        }
    }

    pub fn open_connector_auth_url(&mut self, tx: &mut Tx) {
        let Some(url) = self
            .connector_auth
            .as_ref()
            .and_then(|auth| auth.url.as_deref())
        else {
            return;
        };
        match std::process::Command::new("xdg-open").arg(url).spawn() {
            Ok(_) => self.notify(crate::t!("notify.opened_auth_page"), tx),
            Err(error) => self.notify(
                crate::t!("notify.error.could_not_open_the_browser", error = error),
                tx,
            ),
        }
    }

    pub fn toggle_bundle(&mut self, name: &str, enabled: bool) {
        if !self.phase.is_ready() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.bundle_busy = Some(name.to_string());
            self.bundle_error = None;
            self.bundle_toggle_request = Some(bridge.set_bundle_enabled(name, enabled));
        }
    }

    pub fn act_action_card(&mut self, card_id: &str, verb: &str, tx: &mut Tx) {
        if self.action_card_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        };
        let request = bridge.action_card_act(&self.session.id, card_id, verb, None);
        self.action_card_request = Some((request, card_id.to_string(), verb.to_string()));
        self.notify(
            if verb == "enable" {
                crate::t!("notify.enabling_recommended_plugin")
            } else {
                crate::t!("notify.dismissing_recommendation")
            },
            tx,
        );
    }

    pub fn request_settings(&mut self) {
        if !self.phase.is_ready() || self.settings_describe_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.settings_describe_request = Some(bridge.settings_describe());
            self.settings_error = None;
        }
    }

    pub fn request_credentials(&mut self) {
        if !self.phase.is_ready() || self.credential_describe_request.is_some() {
            return;
        }
        let refs = self
            .settings_namespaces
            .as_deref()
            .map(crate::settings_form::credential_refs)
            .unwrap_or_default();
        if refs.is_empty() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.credential_describe_request = Some(bridge.credentials_describe(&refs));
        }
    }

    pub fn open_credential(&mut self, reference: &str, tx: &mut Tx) {
        self.credential_value = TextEdit::new("");
        self.credential_target = Some(reference.to_string());
        self.overlay = Overlay::Credential {
            reference: reference.to_string(),
        };
        tx.focus("credential-value", true);
    }

    pub fn save_credential(&mut self, tx: &mut Tx) {
        let Some(reference) = self.credential_target.clone() else {
            return;
        };
        let value = self.credential_value.text.trim().to_string();
        if value.is_empty() {
            self.notify(crate::t!("notify.enter_credential_value"), tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.credential_write_request = Some(bridge.credential_set(&reference, &value));
            if self.provider_detail.is_some() {
                self.view = View::Settings;
                self.overlay = Overlay::None;
            } else {
                self.overlay = Overlay::None;
            }
            self.notify(crate::t!("notify.saved_value", value = reference), tx);
        }
    }

    pub fn remove_credential(&mut self, reference: &str, tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            self.credential_write_request = Some(bridge.credential_unset(reference));
            self.notify(crate::t!("notify.removed_value", value = reference), tx);
        }
    }

    pub fn settings_loading(&self) -> bool {
        self.settings_describe_request.is_some()
    }

    pub fn settings_plugin_owners(&self) -> Vec<crate::settings_form::PluginOwner> {
        let mut owners = Vec::new();
        if let Some(profile) = &self.profile {
            for plugin in &profile.plugins {
                owners.push(crate::settings_form::PluginOwner {
                    id: plugin.id.clone(),
                    package: plugin.package.clone(),
                });
            }
        }
        if let Some(plugins) = &self.sdk_plugins {
            for plugin in plugins {
                if owners.iter().any(|owner| owner.package == plugin.module) {
                    continue;
                }
                owners.push(crate::settings_form::PluginOwner {
                    id: plugin.id.clone(),
                    package: plugin.module.clone(),
                });
            }
        }
        owners
    }

    pub(super) fn seed_settings_edits(&mut self) {
        self.settings_edits.clear();
        self.settings_resets.clear();
        let Some(rows) = self.settings_namespaces.as_ref() else {
            return;
        };
        let wanted: Vec<String> = match &self.extensions_detail {
            Some(detail) if !detail.namespaces.is_empty() => detail.namespaces.clone(),
            _ => rows
                .get(self.settings_selected)
                .map(|row| row.ns.clone())
                .into_iter()
                .collect(),
        };
        let mut drafts = Vec::new();
        for namespace in rows.iter().filter(|row| wanted.contains(&row.ns)) {
            for field in crate::settings_form::fields(namespace) {
                drafts.push((
                    field.key.clone(),
                    TextEdit::new(crate::settings_form::edit_text(&field.value)),
                ));
            }
        }
        self.settings_edits.extend(drafts);
    }

    pub fn toggle_settings_reset(&mut self, key: &str) {
        if self.settings_resets.remove(key) {
            if let Some(field) = self.current_settings_field(key) {
                self.settings_edits.insert(
                    key.to_string(),
                    TextEdit::new(crate::settings_form::edit_text(&field.value)),
                );
            }
            return;
        }
        let Some(field) = self.current_settings_field(key) else {
            return;
        };
        if field.secret || !field.overridden {
            return;
        }
        self.settings_resets.insert(key.to_string());
        self.settings_edits.insert(
            key.to_string(),
            TextEdit::new(crate::settings_form::edit_text(&field.base_value)),
        );
    }

    pub fn edit_settings_field(&mut self, key: &str, text: &str) {
        self.settings_resets.remove(key);
        if let Some(edit) = self.settings_edits.get_mut(key) {
            *edit = TextEdit::new(text);
        }
    }

    fn current_settings_field(&self, key: &str) -> Option<crate::settings_form::SettingsField> {
        let rows = self.settings_namespaces.as_ref()?;
        rows.iter()
            .flat_map(crate::settings_form::fields)
            .find(|field| field.key == key)
    }

    pub fn save_settings_namespace(&mut self, name: &str, tx: &mut Tx) {
        let Some(namespace) = self
            .settings_namespaces
            .as_ref()
            .and_then(|rows| rows.iter().find(|row| row.ns == name))
        else {
            return;
        };
        let drafts: std::collections::BTreeMap<String, String> = self
            .settings_edits
            .iter()
            .map(|(key, edit)| (key.clone(), edit.text.clone()))
            .collect();
        let ops = match crate::settings_form::save_ops(namespace, &drafts, &self.settings_resets) {
            Ok(ops) => ops,
            Err(error) => {
                let field_key = crate::settings_form::fields(namespace)
                    .into_iter()
                    .find(|field| error.starts_with(field.label.as_str()))
                    .map(|field| field.key);
                self.settings_error = Some(error);
                if let Some(field_key) = field_key {
                    tx.focus(format!("settings-field-{field_key}"), true);
                }
                return;
            }
        };
        if ops.is_empty() {
            self.notify(crate::t!("notify.no_settings_changes"), tx);
            return;
        }
        let ns = namespace.ns.clone();
        let revision = namespace.revision;
        if let Some(bridge) = &self.bridge {
            self.settings_save_request = Some(bridge.settings_mutate(&ns, &ops, revision));
            self.settings_busy = true;
            self.settings_error = None;
        }
    }

    pub fn select_permission_default(&mut self, preset: &str, tx: &mut Tx) {
        use crate::settings_form::PermissionAction;
        match crate::settings_form::permission_selection_action(
            preset,
            self.permission_confirm_danger,
        ) {
            PermissionAction::NeedsConfirm => {
                self.permission_confirm_danger = true;
                return;
            }
            PermissionAction::Proceed => {}
        }
        self.permission_confirm_danger = false;
        let ops = vec![crate::settings_form::permission_set_op(preset)];
        self.mutate_permission_default(ops, tx);
    }

    pub fn select_permission_default_from_menu(&mut self, preset: &str, tx: &mut Tx) {
        self.select_permission_default(preset, tx);
        if !self.permission_confirm_danger {
            self.close_permission_menu();
        }
    }

    pub fn reset_permission_default_from_menu(&mut self, tx: &mut Tx) {
        self.reset_permission_default(tx);
        self.close_permission_menu();
    }

    pub fn reset_permission_default(&mut self, tx: &mut Tx) {
        self.permission_confirm_danger = false;
        let ops = vec![crate::settings_form::permission_unset_op()];
        self.mutate_permission_default(ops, tx);
    }

    fn mutate_permission_default(&mut self, ops: Vec<Value>, tx: &mut Tx) {
        let Some(namespace) = self
            .settings_namespaces
            .as_ref()
            .and_then(|rows| crate::settings_form::permission_namespace(rows))
        else {
            self.settings_error =
                Some("Permission defaults are not served by this runtime.".into());
            return;
        };
        let ns = namespace.ns.clone();
        let revision = namespace.revision;
        if let Some(bridge) = &self.bridge {
            self.settings_save_request = Some(bridge.settings_mutate(&ns, &ops, revision));
            self.settings_busy = true;
            self.settings_error = None;
        } else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
        }
    }

    pub fn save_subagent_models(
        &mut self,
        enabled: bool,
        allowed: &[crate::settings_form::ModelRoute],
        default: &Option<crate::settings_form::ModelRoute>,
        _tx: &mut Tx,
    ) {
        if let Err(error) = crate::settings_form::subagent_validate(enabled, allowed) {
            self.settings_error = Some(error);
            return;
        }
        let Some(namespace) = self
            .settings_namespaces
            .as_ref()
            .and_then(|rows| crate::settings_form::subagent_namespace(rows))
        else {
            self.settings_error =
                Some("Subagent model settings are not mounted in this runtime.".into());
            return;
        };
        let ns = namespace.ns.clone();
        let revision = namespace.revision;
        let ops = crate::settings_form::subagent_ops(enabled, allowed, default);
        if let Some(bridge) = &self.bridge {
            self.settings_save_request = Some(bridge.settings_mutate(&ns, &ops, revision));
            self.settings_busy = true;
            self.settings_error = None;
        }
    }
}
