//! Pull requests, host panels, connectors, and settings requests.

use std::sync::mpsc;

use rune::{TextEdit, Tx};
use serde_json::Value;

use super::types::*;

use super::App;

impl App {
    /// Load open GitHub pull requests for the repository on a worker thread.
    pub fn load_pull_requests(&mut self) {
        if self.prs_busy {
            return;
        }
        if self.forge_readiness.as_ref().is_some_and(|readiness| readiness.kind() == crate::forge::ForgeKind::GitLab) {
            self.prs_error = Some(crate::t!("review.gitlab_mr_unavailable").to_string());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.prs_rx = Some(rx);
        self.prs_busy = true;
        self.prs_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pull-requests".into())
            .spawn(move || {
                let output = std::process::Command::new("gh")
                    .args([
                        "pr",
                        "list",
                        "--json",
                        "number,title,author,headRefName,isDraft,reviewDecision,url",
                        "--limit",
                        "30",
                    ])
                    .current_dir(&repo)
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        serde_json::from_slice::<serde_json::Value>(&output.stdout)
                            .map(|value| crate::review::parse_pull_requests(&value))
                            .map_err(|error| format!("cannot parse gh output: {error}"))
                    }
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(crate::t!("notify.cannot_run_gh", error = error)),
                };
                let _ = tx.send(result);
                wake();
            });
    }

    /// Load one pull request's unified diff and open it.
    pub fn open_pull_diff(&mut self, number: u64, tx: &mut Tx) {
        if self.pr_diff_rx.is_some() {
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_diff_rx = Some(rx);
        self.pr_diff_number = Some(number);
        self.pr_diff = None;
        self.pr_diff_error = None;
        self.overlay = Overlay::PullDiff;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-diff".into())
            .spawn(move || {
                let output = std::process::Command::new("gh")
                    .args(["pr", "diff", &number.to_string()])
                    .current_dir(&repo)
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
                    }
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(crate::t!("notify.cannot_run_gh", error = error)),
                };
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(crate::t!("notify.loading_diff", number = number), tx);
    }

    /// Open the approve or comment review dialog for one pull request.
    pub fn open_pr_review(&mut self, number: u64, approve: bool, tx: &mut Tx) {
        self.pr_review_body = TextEdit::new("");
        self.overlay = Overlay::PrReview { number, approve };
        if !approve {
            tx.focus("pr-review-body", true);
        }
    }

    /// Submit the pending PR review with `gh pr review`.
    pub fn submit_pr_review(&mut self, number: u64, approve: bool, tx: &mut Tx) {
        if self.pr_review_busy || self.pr_review_rx.is_some() {
            return;
        }
        let body = self.pr_review_body.text.trim().to_string();
        if !approve && body.is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_review_rx = Some(rx);
        self.pr_review_busy = true;
        self.overlay = Overlay::None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-review".into())
            .spawn(move || {
                let mut command = std::process::Command::new("gh");
                command.args(["pr", "review", &number.to_string()]);
                if approve {
                    command.arg("--approve");
                } else {
                    command.args(["--comment", "--body", &body]);
                }
                let result = match command.current_dir(&repo).output() {
                    Ok(output) if output.status.success() => Ok(()),
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(crate::t!("notify.cannot_run_gh", error = error)),
                };
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(
            if approve {
                crate::t!("notify.approving_pr", number = number)
            } else {
                crate::t!("notify.commenting_pr", number = number)
            },
            tx,
        );
    }

    /// Open the inline review-comment dialog for one pull request.
    pub fn open_pr_inline(&mut self, number: u64, tx: &mut Tx) {
        self.pr_inline_body = TextEdit::new("");
        self.pr_inline_path = TextEdit::new("");
        self.pr_inline_line = TextEdit::new("");
        self.overlay = Overlay::PrInline { number };
        tx.focus("pr-inline-body", true);
    }

    /// Open the inline editor prefilled from a diff line.
    pub fn open_pr_inline_at(&mut self, number: u64, path: &str, line: u64, tx: &mut Tx) {
        self.open_pr_inline(number, tx);
        self.pr_inline_path = TextEdit::new(path);
        self.pr_inline_line = TextEdit::new(line.to_string());
    }

    /// Submit one line-level review comment through the GitHub API.
    pub fn submit_pr_inline(&mut self, number: u64, tx: &mut Tx) {
        if self.pr_inline_busy || self.pr_inline_rx.is_some() {
            return;
        }
        let body = self.pr_inline_body.text.trim().to_string();
        let path = self.pr_inline_path.text.trim().to_string();
        let line = self.pr_inline_line.text.trim().parse::<u64>();
        if body.is_empty() || path.is_empty() {
            self.notify(crate::t!("notify.enter_path_comment"), tx);
            return;
        }
        let Ok(line) = line else {
            self.notify(crate::t!("notify.line_positive_number"), tx);
            return;
        };
        if line == 0 {
            self.notify(crate::t!("notify.line_positive_number"), tx);
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_inline_rx = Some(rx);
        self.pr_inline_busy = true;
        self.overlay = Overlay::None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-inline".into())
            .spawn(move || {
                let output = |args: &[&str]| {
                    std::process::Command::new("gh")
                        .args(args)
                        .current_dir(&repo)
                        .output()
                };
                let result = (|| -> Result<(), String> {
                    let sha = output(&[
                        "pr",
                        "view",
                        &number.to_string(),
                        "--json",
                        "headRefOid",
                        "--jq",
                        ".headRefOid",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if !sha.status.success() {
                        return Err(String::from_utf8_lossy(&sha.stderr).trim().to_string());
                    }
                    let sha = String::from_utf8_lossy(&sha.stdout).trim().to_string();
                    let repo_name = output(&[
                        "repo",
                        "view",
                        "--json",
                        "nameWithOwner",
                        "--jq",
                        ".nameWithOwner",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if !repo_name.status.success() {
                        return Err(String::from_utf8_lossy(&repo_name.stderr)
                            .trim()
                            .to_string());
                    }
                    let repo_name = String::from_utf8_lossy(&repo_name.stdout)
                        .trim()
                        .to_string();
                    let path_arg = format!("repos/{repo_name}/pulls/{number}/comments");
                    let line_arg = line.to_string();
                    let created = output(&[
                        "api",
                        &path_arg,
                        "-f",
                        &format!("body={body}"),
                        "-f",
                        &format!("commit_id={sha}"),
                        "-f",
                        &format!("path={path}"),
                        "-F",
                        &format!("line={line_arg}"),
                        "-f",
                        "side=RIGHT",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if created.status.success() {
                        Ok(())
                    } else {
                        Err(String::from_utf8_lossy(&created.stderr).trim().to_string())
                    }
                })();
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(crate::t!("notify.adding_inline_comment", number = number), tx);
    }

    /// Open a pull request in the desktop browser.
    pub fn open_pull_request(&self, url: &str) {
        if !url.is_empty() {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    /// Start a session asking the agent to review one pull request.
    pub fn review_pull_request(&mut self, number: u64, title: &str) {
        self.new_session();
        self.draft = TextEdit::new(format!(
            "Review GitHub pull request #{number} ({title}). Check the diff for correctness, edge cases, and tests. List findings by file with severity."
        ));
        self.view = View::Session;
    }

    /// Refresh workspaces, automation tasks, and the profile inventory on a worker thread.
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
                let (profile, error) = match crate::dsh_state::read_profile(&repo_root, home.as_deref(), "sdk") {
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

    /// Refresh only the live connector list while an OAuth dialog is open.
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

    /// Sync the visible authorization dialog from the latest connector row.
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

    /// Ask the live runtime for plugin and connector inventories when it is ready.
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

    /// Toggle a plugin through the SDK manager, falling back to the profile patch.
    pub fn toggle_plugin_live(
        &mut self,
        entry_id: Option<&str>,
        profile_id: String,
        package: String,
        enabled: bool,
    ) {
        if self.phase.is_ready()
            && let (Some(bridge), Some(entry_id)) = (&self.bridge, entry_id) {
                self.plugin_toggle_request = Some(bridge.set_plugin_enabled(entry_id, enabled));
                self.track_plugin_toggle(&package, enabled);
                return;
            }
        self.toggle_plugin(profile_id, package, enabled);
    }

    /// Restart one managed MCP connector through the SDK host method.
    pub fn restart_connector(&mut self, name: &str) {
        if let Some(bridge) = &self.bridge {
            self.connector_restart_request = Some(bridge.restart_connector(name));
        }
    }

    /// Start or join OAuth authorization for one connector.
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

    /// Cancel the attempt shown by the authorization dialog.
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

    /// Delete the connector's local grant.
    pub fn sign_out_connector(&mut self) {
        let Some(auth) = &self.connector_auth else {
            return;
        };
        self.sign_out_connector_named(&auth.server.clone());
    }

    /// Delete one connector's local grant by server name.
    pub fn sign_out_connector_named(&mut self, name: &str) {
        if let Some(bridge) = &self.bridge {
            self.connector_signout_request = Some(bridge.sign_out_connector(name));
        }
    }

    /// Open the authorization page in the desktop browser.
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
            Err(error) => self.notify(crate::t!("notify.error.could_not_open_the_browser", error = error), tx),
        }
    }

    /// Select or deselect one bundle through the SDK plugin manager.
    ///
    /// Marks the bundle busy and clears its last error only once a request
    /// is actually issued, so a not-ready runtime leaves no stuck state.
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

    /// Enable one plugin recommended by an action card.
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

    /// Request the Host's redacted settings namespaces.
    pub fn request_settings(&mut self) {
        if !self.phase.is_ready() || self.settings_describe_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.settings_describe_request = Some(bridge.settings_describe());
            self.settings_error = None;
        }
    }

    /// Load credential presence for the references declared by the settings schemas.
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

    /// Open the write-only credential editor.
    pub fn open_credential(&mut self, reference: &str, tx: &mut Tx) {
        self.credential_value = TextEdit::new("");
        self.credential_target = Some(reference.to_string());
        self.overlay = Overlay::Credential {
            reference: reference.to_string(),
        };
        tx.focus("credential-value", true);
    }

    /// Store the credential draft.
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
            // From a provider detail page, return to Settings so the
            // masked status refreshes in place.
            self.overlay = if self.provider_detail.is_some() {
                Overlay::Settings
            } else {
                Overlay::None
            };
            self.notify(crate::t!("notify.saved_value", value = reference), tx);
        }
    }

    /// Remove one credential reference.
    pub fn remove_credential(&mut self, reference: &str, tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            self.credential_write_request = Some(bridge.credential_unset(reference));
            self.notify(crate::t!("notify.removed_value", value = reference), tx);
        }
    }

    /// Whether a settings describe request is in flight.
    pub fn settings_loading(&self) -> bool {
        self.settings_describe_request.is_some()
    }

    /// Plugin rows that can own settings namespaces, profile rows first.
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

    /// Stage or unstage a field reset against the user layer.
    ///
    /// Staging shows the composition base value in the draft; unstaging
    /// restores the effective value. Secret and non-overridden fields
    /// cannot be reset.
    pub fn toggle_settings_reset(&mut self, key: &str) {
        if self.settings_resets.remove(key) {
            if let Some(field) = self.current_settings_field(key) {
                self.settings_edits
                    .insert(key.to_string(), TextEdit::new(crate::settings_form::edit_text(&field.value)));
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
        self.settings_edits
            .insert(key.to_string(), TextEdit::new(crate::settings_form::edit_text(&field.base_value)));
    }

    /// Edit one settings draft, unstaging any reset staged for that field.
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

    /// Apply the changed field drafts to one namespace by name.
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

    /// Persist `preset` as the durable default for new sessions.
    ///
    /// The danger preset needs a two-step confirmation: the first selection
    /// only arms `permission_confirm_danger`; selecting it again writes.
    /// Writes go through the existing revision-fenced `settings/mutate`
    /// transport against the `permission` namespace.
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

    /// Persist the durable default from the composer permission dropdown.
    ///
    /// The dropdown closes once the write proceeds; a danger preset first
    /// click only arms confirmation, so the dropdown stays open for it.
    pub fn select_permission_default_from_menu(&mut self, preset: &str, tx: &mut Tx) {
        self.select_permission_default(preset, tx);
        if !self.permission_confirm_danger {
            self.close_permission_menu();
        }
    }

    /// Reset the durable default from the composer permission dropdown.
    pub fn reset_permission_default_from_menu(&mut self, tx: &mut Tx) {
        self.reset_permission_default(tx);
        self.close_permission_menu();
    }

    /// Reset the durable default to the composition base via `unset`.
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

    /// Save one subagent model selection state through the settings controller.
    /// Validation runs before any request, mirroring the host setting rules.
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
            self.settings_error = Some("Subagent model settings are not mounted in this runtime.".into());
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
