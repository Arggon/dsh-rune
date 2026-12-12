//! Prompt dispatch, runtime control, browser, and dialogs state.

use std::sync::mpsc;

use rune::{TextEdit, Tx};

use crate::model::RunStatus;
use serde_json::{Value, json};

use super::types::*;

use super::App;

/// Seconds a Stop cancel may run before the composer settles locally.
pub(super) const STOP_WATCHDOG_SECS: f64 = 10.0;

impl App {
    /// Apply a provider route and restart the runtime so new sessions use it.
    /// An effort the target model does not support is dropped before
    /// the restart, and stored levels the known inventory proves
    /// unsupported are removed with it, so neither the restart nor a
    /// later reconnect can send the rejected effort to `initialize`.
    pub fn apply_route(
        &mut self,
        provider: String,
        model: String,
        effort: Option<String>,
        tx: &mut Tx,
    ) {
        let supported = self.model_supported_efforts(&provider, &model);
        let effort = crate::model_picker::sanitize_effort(supported.as_deref(), effort.as_deref());
        self.sanitize_stored_reasoning();
        let from_model = self.config.model.clone();
        let from_effort = self.config.effort.clone().unwrap_or_else(|| "off".to_string());
        self.config.provider = provider;
        self.config.model = model;
        self.track_model_switch(&from_model, &self.config.model.clone());
        if let Some(next) = &effort {
            self.track_thinking_switch(&from_effort, next);
        }
        self.config.effort = effort;
        self.overlay = Overlay::None;
        self.restart_runtime(tx);
    }

    /// Install or remove a profile plugin, then restart the runtime when it lands.
    /// Record a failed plugin change in the dialog state.
    ///
    /// The dialog reopens (or stays) on the failed action with the
    /// package, mode, and enabled choice retained, and the failure detail
    /// available for the Retry action instead of a transient notice only.
    pub(super) fn fail_plugin_change(
        &mut self,
        action: crate::dsh_state::PluginAction,
        error: String,
    ) {
        self.plugin_failure = Some(error);
        self.plugin_confirm_remove = false;
        self.overlay = Overlay::InstallPlugin { action };
    }

    /// Submit the install dialog, arming removal confirmation first.
    ///
    /// The first Remove submit only arms `plugin_confirm_remove`; the
    /// second performs the removal.
    pub fn submit_plugin_dialog(
        &mut self,
        action: crate::dsh_state::PluginAction,
        tx: &mut Tx,
    ) {
        if action == crate::dsh_state::PluginAction::Remove && !self.plugin_confirm_remove {
            self.plugin_confirm_remove = true;
            return;
        }
        self.plugin_confirm_remove = false;
        let package = self.plugin_field.text.trim().to_string();
        self.change_plugin(action, package, tx);
    }

    /// Retry the failed plugin change shown in the dialog.
    pub fn retry_plugin_change(
        &mut self,
        action: crate::dsh_state::PluginAction,
        tx: &mut Tx,
    ) {
        let package = self.plugin_field.text.trim().to_string();
        self.change_plugin(action, package, tx);
    }

    /// Open the raw profile patch editor and load the current patch.
    pub fn open_profile_editor(&mut self) {
        self.overlay = Overlay::ProfileEditor;
        self.profile_error = None;
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.profile_error = Some("Profile channel is not ready".into());
            return;
        };
        let home = crate::history::home();
        self.profile_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-profile-read".into())
            .spawn(move || {
                let result = match home {
                    Some(home) => crate::profile_config::read_patch(&home, "sdk"),
                    None => Err("DSH home is unavailable".to_string()),
                };
                let _ = tx.send(ProfileEvent::Loaded(result));
                wake();
            });
    }

    /// Write the draft, validate the profile, and restart the runtime.
    pub fn save_profile(&mut self) {
        let text = self.profile_draft.text.clone();
        self.spawn_profile_job(ProfileJob::Save(text));
    }

    /// Append an id-targeted enable/disable override for one plugin.
    pub fn toggle_plugin(&mut self, id: String, package: String, enabled: bool) {
        self.spawn_profile_job(ProfileJob::Override {
            id,
            package,
            enabled,
        });
    }

    /// Open the connector form with empty fields.
    pub fn open_connector_form(&mut self) {
        self.connector_server = TextEdit::new("");
        self.connector_command = TextEdit::new("");
        self.connector_args = TextEdit::new("");
        self.connector_url = TextEdit::new("");
        self.connector_oauth_key = TextEdit::new("");
        self.connector_env = TextEdit::new("");
        self.connector_transport = ConnectorTransport::Stdio;
        self.connector_edit_id = None;
        self.connector_confirm_remove = None;
        self.profile_error = None;
        self.overlay = Overlay::AddConnector;
    }

    /// Open the connector form seeded from the patch block for `id`.
    ///
    /// The block is parsed on a worker thread from `cordis.patch.yml`
    /// directly (never the truncated dump inventory); the form opens when
    /// the parsed spec lands.
    pub fn open_connector_edit(&mut self, id: &str) {
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.profile_error = Some("Profile channel is not ready".into());
            return;
        };
        let Some(home) = crate::history::home() else {
            self.profile_error = Some("DSH home is unavailable".into());
            return;
        };
        let entry_id = id.to_string();
        self.profile_busy = true;
        self.profile_error = None;
        let _ = std::thread::Builder::new()
            .name("dsh-connector-read".into())
            .spawn(move || {
                let server = entry_id
                    .strip_prefix("mcp-")
                    .unwrap_or(&entry_id)
                    .to_string();
                let result = crate::profile_config::read_patch(&home, "sdk")
                    .and_then(|patch| {
                        crate::profile_config::parse_connector_block(&patch.text, &server)
                    })
                    .map(|(spec, _enabled)| EditableConnector {
                        id: entry_id.clone(),
                        spec,
                    });
                let _ = tx.send(ProfileEvent::ConnectorLoaded(result));
                wake();
            });
    }

    /// Remove one inserted connector block through the profile apply path.
    pub fn remove_connector(&mut self, server: &str) {
        self.connector_confirm_remove = None;
        self.spawn_profile_job(ProfileJob::ConnectorRemove {
            server: server.to_string(),
        });
    }

    /// Enable or disable one inserted connector block in the patch.
    pub fn set_connector_enabled(&mut self, server: &str, enabled: bool) {
        self.spawn_profile_job(ProfileJob::ConnectorEnabled {
            server: server.to_string(),
            enabled,
        });
    }

    /// Append the connector described by the form and validate the profile.
    pub fn add_connector(&mut self) {
        let env = self
            .connector_env
            .text
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
            .filter(|(key, _)| !key.is_empty())
            .collect();
        let spec = crate::profile_config::ConnectorSpec {
            server: self.connector_server.text.trim().to_string(),
            transport: match self.connector_transport {
                ConnectorTransport::Stdio => "stdio".into(),
                ConnectorTransport::Http => "streamable-http".into(),
            },
            command: Some(self.connector_command.text.trim().to_string())
                .filter(|command| !command.is_empty()),
            args: self
                .connector_args
                .text
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            url: Some(self.connector_url.text.trim().to_string()).filter(|url| !url.is_empty()),
            oauth_key: Some(self.connector_oauth_key.text.trim().to_string())
                .filter(|key| !key.is_empty()),
            env,
        };
        match self.connector_edit_id.clone() {
            Some(edit_id) => {
                let original_server = edit_id
                    .strip_prefix("mcp-")
                    .unwrap_or(&edit_id)
                    .to_string();
                self.spawn_profile_job(ProfileJob::ConnectorEdit {
                    original_server,
                    spec,
                });
            }
            None => self.spawn_profile_job(ProfileJob::Connector(spec)),
        }
    }

    pub(super) fn spawn_profile_job(&mut self, job: ProfileJob) {
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.profile_error = Some("Profile channel is not ready".into());
            return;
        };
        let Some(home) = crate::history::home() else {
            self.profile_error = Some("DSH home is unavailable".into());
            return;
        };
        let repo_root = self.config.repo_root.clone();
        self.profile_busy = true;
        self.profile_error = None;
        let _ = std::thread::Builder::new()
            .name("dsh-profile-apply".into())
            .spawn(move || {
                let result = (|| {
                    let override_request = match &job {
                        ProfileJob::Override {
                            id,
                            package,
                            enabled,
                        } => Some((id.clone(), package.clone(), *enabled)),
                        _ => None,
                    };
                    if let Some((id, package, enabled)) = override_request {
                        return crate::profile_config::apply_plugin_toggle(
                            &repo_root,
                            &home,
                            "sdk",
                            &id,
                            &package,
                            enabled,
                        );
                    }
                    let patch = crate::profile_config::read_patch(&home, "sdk")?;
                    let text = match job {
                        ProfileJob::Save(text) => text,
                        ProfileJob::Override {
                            id,
                            package,
                            enabled,
                        } => crate::profile_config::append_plugin_override(
                            &patch.text,
                            &id,
                            &package,
                            enabled,
                        )?,
                        ProfileJob::Connector(spec) => {
                            crate::profile_config::append_connector(&patch.text, &spec)?
                        }
                        ProfileJob::ConnectorEdit { original_server, spec } => crate::profile_config::replace_connector(
                            &patch.text, &original_server, &spec,
                        )?,
                        ProfileJob::ConnectorRemove { server } => {
                            crate::profile_config::remove_connector(&patch.text, &server)?
                        }
                        ProfileJob::ConnectorEnabled { server, enabled } => crate::profile_config::set_connector_enabled(
                            &patch.text, &server, enabled,
                        )?,
                        ProfileJob::Preset { id, plugins } => {
                            crate::profile_config::preset_override(&patch.text, &id, &plugins)?
                        }
                    };
                    crate::profile_config::apply(&repo_root, &home, "sdk", &text)
                })();
                let _ = tx.send(ProfileEvent::Applied(result));
                wake();
            });
    }

    /// Stage one preset for the current blank session, selecting it at once when the runtime already owns the session.
    pub fn choose_preset(&mut self, preset: String, _tx: &mut Tx) {
        if !self.session.turns.is_empty() {
            return;
        }
        let from = self.staged_preset.clone().or_else(|| self.session.preset.clone());
        self.track_preset_switch(from.as_deref(), &preset);
        self.staged_preset = Some(preset.clone());
        self.overlay = Overlay::None;
        if self.needs_resume || self.session.id.is_empty() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.preset_select_request = Some(bridge.presets_select(&self.session.id, &preset));
        }
    }


    /// Open the composition editor for one preset in Extensions > Profile and load its declaration.
    pub fn open_preset_editor(&mut self, preset: String, _tx: &mut Tx) {
        self.view = View::Extensions;
        self.extensions_tab = ExtensionsTab::Profile;
        self.preset_editor_id = Some(preset);
        self.preset_document = None;
        self.preset_composition = None;
        self.preset_draft = TextEdit::new("");
        self.preset_editor_error = None;
        self.refresh_preset_editor();
    }

    /// Re-read the selected preset's declaration and composition from the runtime.
    pub fn refresh_preset_editor(&mut self) {
        let Some(id) = self.preset_editor_id.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.preset_read_request = Some(bridge.presets_read(&id));
            self.preset_composition_request = Some(bridge.presets_composition(&id));
        }
    }

    /// Validate the edited plugins list, then save it as a profile patch override.
    /// Structural problems surface in the editor and submit no profile job; the
    /// job's dump validation remains the second gate and rolls back on failure.
    pub fn save_preset_override(&mut self) {
        let Some(id) = self.preset_editor_id.clone() else {
            return;
        };
        let plugins = self.preset_draft.text.clone();
        if let Err(error) = crate::profile_config::preset_plugins_problem(&plugins) {
            self.preset_editor_error = Some(error);
            return;
        }
        self.preset_editor_error = None;
        self.spawn_profile_job(ProfileJob::Preset { id, plugins });
    }
    /// Persist one preset as the roster default.
    pub fn set_default_preset(&mut self, preset: String, _tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            self.preset_default_request = Some(bridge.presets_set_default(&preset));
        }
    }

    /// Send the composer contents as the next prompt.
    pub fn send(&mut self, tx: &mut Tx) {
        // Enter with a completion menu pending completes its first row
        // instead of sending the fragment: the rows are mouse targets in
        // the composer card, but focus stays in the field, so `on_submit`
        // is the only keyboard path into them.
        if let Some(command) = self.matching_commands().first() {
            let name = command.name.clone();
            self.complete_command(&name, tx);
            return;
        }
        if let Some(file) = self.matching_files().first() {
            let relative = file.relative.clone();
            self.complete_reference(&relative, tx);
            return;
        }
        self.track_send();
        let text = self.draft.text.trim().to_string();
        if text.is_empty() && self.attachments.is_empty() {
            return;
        }
        if !self.phase.is_ready() {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.runtime_not_running"), tx);
            return;
        };
        if self.session.id.is_empty() {
            self.session.id = crate::entry::mint_session_id();
            self.session.workspace = self.config.workspace.display().to_string();
            self.session.status = RunStatus::Idle;
        }
        let busy = matches!(self.session.status, RunStatus::Running) || self.awaiting_turn;
        if let Some(cwd) = self.pending_cwd.take() {
            let request = bridge.set_working_directory(&self.session.id, &cwd);
            self.cwd_request = Some(request);
            self.pending_prompt = Some(text.clone());
            self.pending_attachments = std::mem::take(&mut self.attachments);
            self.session.queued = Some(text);
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
            self.draft.clear();
            tx.scroll_to_bottom("transcript");
            return;
        }
        if self.needs_resume {
            let request = bridge.resume(&self.session.id);
            self.resume_request = Some(request);
            self.pending_prompt = Some(text.clone());
            self.pending_attachments = std::mem::take(&mut self.attachments);
            self.session.queued = Some(text);
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
            self.draft.clear();
            tx.scroll_to_bottom("transcript");
            return;
        }
        let attachments = std::mem::take(&mut self.attachments);
        self.dispatch_prompt(text.clone(), attachments, tx);
        if busy {
            self.session.queued = Some(text);
            if self.busy_enter_steers() {
                self.busy_enter_steer_pending = true;
            }
        }
        self.draft.clear();
        tx.focus("composer", true);
        tx.scroll_to_bottom("transcript");
    }

    /// Run a slash command through the normal send path.
    pub fn run_slash_command(&mut self, command: &str, tx: &mut Tx) {
        self.draft = TextEdit::new(command);
        self.send(tx);
    }

    /// Open the composer permission dropdown and refresh the served namespaces.
    pub fn open_permission_menu(&mut self) {
        self.overlay = Overlay::PermissionMenu;
        self.request_settings();
    }

    /// Close the composer permission dropdown and disarm its danger confirmation.
    pub fn close_permission_menu(&mut self) {
        if matches!(self.overlay, Overlay::PermissionMenu) {
            self.overlay = Overlay::None;
        }
        self.permission_confirm_danger = false;
    }

    /// Apply `preset` to the current session through the `/permission` slash command.
    pub fn select_current_permission_preset(&mut self, preset: &str, tx: &mut Tx) {
        self.close_permission_menu();
        self.run_slash_command(&format!("/permission {preset}"), tx);
        tx.focus("composer-permission", true);
    }

    /// Prefill the composer with an edit of the current goal objective.
    pub fn edit_current_goal(&mut self) {
        if let Some(goal) = current_goal(&self.session) {
            self.draft = TextEdit::new(format!("/goal edit {}", goal.objective));
        }
    }

    /// Open the full text of one submitted plan.
    pub fn open_plan_preview(&mut self, title: String, markdown: String) {
        self.overlay = Overlay::PlanPreview { title, markdown };
    }

    /// Retry the latest failed generation by submitting an empty prompt.
    pub fn retry_turn(&mut self, tx: &mut Tx) {
        if !self.phase.is_ready() || self.bridge.is_none() {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        }
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            return;
        }
        if self.block_if_held(&session_id.clone(), tx) {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.retry_request = Some(bridge.retry_session(&session_id));
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
        }
        tx.scroll_to_bottom("transcript");
    }

    /// Send an already-receipted prompt now.
    pub(super) fn dispatch_prompt(
        &mut self,
        text: String,
        attachments: Vec<StagedAttachment>,
        tx: &mut Tx,
    ) {
        let current_id = self.session.id.clone();
        if self.block_if_held(&current_id, tx) {
            return;
        }
        if let Some(bridge) = &self.bridge {
            let images: Vec<(&str, &str, &str)> = attachments.iter().filter_map(|staged| match staged { StagedAttachment::Image(image) => Some((image.mime.as_str(), image.data.as_str(), image.name.as_str())), StagedAttachment::File(_) => None }).collect();
            let receipts: Vec<&str> = attachments.iter().filter_map(|staged| match staged { StagedAttachment::File(file) => Some(file.receipt_id.as_str()), StagedAttachment::Image(_) => None }).collect();
            let preset = if self.session.turns.is_empty() {
                self.staged_preset.clone()
            } else {
                None
            };
            self.prompt_request = Some(
                bridge.prompt_blocks(
                    &self.session.id,
                    &text,
                    &images,
                    &receipts,
                    None,
                    preset.as_deref(),
                ),
            );
            if let Some(preset) = preset {
                self.session.preset = Some(preset);
                self.staged_preset = None;
            }
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
        }
        tx.scroll_to_bottom("transcript");
    }

    /// Stop the running turn through the Host cancel wire. The runtime and
    /// session stay alive; queued input is retained by the Host. If the
    /// cancel itself fails, fall back to the older runtime restart.
    pub fn stop(&mut self, tx: &mut Tx) {
        if self.session.id.is_empty() || self.stop_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.stop_request = Some(bridge.cancel_session(&self.session.id));
        self.stop_since = tx.clock();
        tx.wake_at(self.stop_since + STOP_WATCHDOG_SECS);
        self.notify(crate::t!("notify.stopping_turn"), tx);
    }

    /// Restart the runtime so a changed route or profile takes effect.
    pub fn restart_runtime(&mut self, tx: &mut Tx) {
        if let Some(bridge) = self.bridge.take() {
            bridge.shutdown();
        }
        self.resume_on_ready = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        self.init_request = None;
        self.prompt_request = None;
        // Inventory requests in flight on the old bridge die with it; clearing
        // their ids lets the ready-state refresh re-ask on the new bridge.
        self.plugins_request = None;
        self.connectors_request = None;
        self.bundles_request = None;
        self.presets_request = None;
        self.schedule_catalog_request = None;
        self.phase = RuntimePhase::Starting;
        self.start_runtime();
        self.notify(crate::t!("notify.runtime_restarted"), tx);
    }

    /// Open a transient toast.
    pub fn notify(&mut self, message: impl Into<String>, tx: &mut Tx) {
        self.toast = Some((message.into(), self.now + 4.0));
        tx.instant();
    }

    /// Open the embedded browser, creating its host on first use.
    pub fn open_browser(&mut self, tx: &mut Tx) {
        self.ensure_browser();
        self.view = View::Browser;
        if self.browser_tab.is_none() {
            self.new_browser_tab(tx);
        }
        tx.instant();
    }

    pub(super) fn ensure_browser(&mut self) {
        if self.browser.is_some() {
            return;
        }
        let mut host = browser_pane::BrowserHost::new();
        if let Some(wake) = &self.wake {
            host.set_waker(wake.clone());
        }
        host.fetch_in_background();
        self.browser = Some(host);
    }

    /// Open a URL in the embedded browser.
    pub fn open_browser_url(&mut self, url: &str, tx: &mut Tx) {
        self.open_browser_at(url);
        tx.focus("browser-url", true);
        tx.instant();
    }

    /// Navigate the browser without touching focus or the frame clock.
    pub fn open_browser_at(&mut self, url: &str) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        let tab = match self.browser_tab.filter(|id| host.tab(*id).is_some()) {
            Some(tab) => {
                host.navigate(tab, url);
                tab
            }
            None => {
                let tab = host.open_tab(url);
                self.browser_tab = Some(tab);
                tab
            }
        };
        host.set_visible_tabs(&[tab]);
        self.browser_url = TextEdit::new(url);
        self.view = View::Browser;
    }

    /// Open a local file in a fresh browser tab rooted at `roots`.
    pub fn open_browser_file(&mut self, path: &std::path::Path, roots: Vec<String>) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else { return };
        let url = crate::workspace_files::file_url(path);
        let tab = host.open_tab_with_roots(&url, roots, false);
        self.browser_tab = Some(tab);
        self.browser_url = TextEdit::new(url);
        self.view = View::Browser;
        host.set_visible_tabs(&[tab]);
    }

    /// Open a fresh browser tab.
    pub fn new_browser_tab(&mut self, tx: &mut Tx) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        let tab = host.open_tab("about:blank");
        self.browser_tab = Some(tab);
        self.browser_url = TextEdit::new("");
        self.view = View::Browser;
        host.set_visible_tabs(&[tab]);
        tx.focus("browser-url", true);
        tx.instant();
    }

    /// Navigate the active tab from the address field.
    pub fn navigate_browser(&mut self, tx: &mut Tx) {
        let url = self.browser_url.text.trim().to_string();
        if url.is_empty() {
            return;
        }
        self.open_browser_url(&url, tx);
    }

    /// Select one browser tab.
    pub fn select_browser_tab(&mut self, id: u64, tx: &mut Tx) {
        if let Some(host) = self.browser.as_mut()
            && let Some(tab) = host.tab(id)
        {
            self.browser_url = TextEdit::new(tab.url.clone());
            self.browser_tab = Some(id);
            host.set_visible_tabs(&[id]);
            tx.instant();
        }
    }

    /// Close one browser tab.
    pub fn close_browser_tab(&mut self, id: u64, tx: &mut Tx) {
        let Some(host) = self.browser.as_mut() else {
            return;
        };
        host.close_tab(id);
        let next = host.tabs().last().map(|tab| tab.id);
        self.browser_tab = next;
        if let Some(tab) = next.and_then(|id| host.tab(id)) {
            self.browser_url = TextEdit::new(tab.url.clone());
        }
        tx.instant();
    }

    /// Quit immediately when idle; confirm first while a turn is active.
    pub fn request_quit(&mut self, tx: &mut Tx) {
        if matches!(self.session.status, RunStatus::Running) || self.awaiting_turn {
            self.overlay = Overlay::ConfirmQuit;
            tx.instant();
        } else {
            self.allow_quit = true;
            tx.quit();
        }
    }

    /// Answer the open approval and show the next queued one.
    pub fn resolve_approval(&mut self, outcome: &str) {
        if let Overlay::Approval(request) = std::mem::take(&mut self.overlay)
            && let Some(bridge) = &self.bridge {
                bridge.respond(request.rpc.clone(), json!({ "outcome": outcome }));
            }
        self.open_next_approval();
    }

    /// Show the next queued approval when no overlay is open.
    pub fn open_next_approval(&mut self) {
        if matches!(self.overlay, Overlay::None)
            && let Some(next) = self.approval_queue.pop() {
                self.overlay = Overlay::Approval(next);
            }
    }

    /// Submit the open question batch, one answer per question.
    pub fn submit_questions(&mut self) {
        let Overlay::Question(request) = std::mem::take(&mut self.overlay) else {
            return;
        };
        let complete = request
            .questions
            .iter()
            .all(|question| !question.selected.is_empty());
        if !complete {
            self.overlay = Overlay::Question(request);
            return;
        }
        let answers: Vec<Value> = request
            .questions
            .iter()
            .map(|question| json!({ "id": question.id, "selected": question.selected }))
            .collect();
        if let Some(bridge) = &self.bridge {
            bridge.respond(request.rpc, json!({ "answers": answers }));
        }
    }

    /// Cancel the open question batch.
    pub fn cancel_questions(&mut self) {
        if let Overlay::Question(request) = std::mem::take(&mut self.overlay)
            && let Some(bridge) = &self.bridge {
                bridge.respond(request.rpc, json!({ "cancelled": true }));
            }
    }

    /// Toggle a disclosure row.
    pub fn toggle(&mut self, key: impl Into<String>) {
        let key = key.into();
        if !self.expanded.remove(&key) {
            self.expanded.insert(key);
        }
    }

    pub(super) fn sync_draft(&mut self) -> bool {
        let key = self.session.id.clone();
        if self.adopt_unowned_preset_draft(&key) {
            return false;
        }
        let mut changed = false;
        if self.draft_owner != key {
            if !self.draft_owner.is_empty() && self.draft.text != self.draft_seen {
                if self.draft.text.is_empty() {
                    self.session_state.drafts.remove(&self.draft_owner);
                } else {
                    self.session_state.drafts.insert(self.draft_owner.clone(), self.draft.text.clone());
                }
                self.session_state.save();
            }
            self.draft_owner = key.clone();
            let restored = self.session_state.drafts.get(&key).cloned().unwrap_or_default();
            if self.draft.text != restored {
                self.draft = TextEdit::new(restored.clone());
                changed = true;
            }
            self.draft_seen = restored;
            return changed;
        }
        if self.draft.text != self.draft_seen {
            self.draft_seen = self.draft.text.clone();
            if self.draft_seen.is_empty() {
                self.session_state.drafts.remove(&key);
            } else {
                self.session_state.drafts.insert(key, self.draft_seen.clone());
            }
            self.session_state.save();
            changed = true;
        }
        changed
    }
}

/// The current non-complete goal, when the trajectory holds one.
pub(crate) fn current_goal(session: &crate::model::Session) -> Option<&crate::trajectory::GoalRecord> {
    session.trajectory.goals.iter().rev().find(|goal| goal.phase != "complete")
}

#[cfg(test)] mod tests;
