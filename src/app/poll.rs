//! Frame polling: drain worker channels and bridge events.

use rune::{TextEdit, Tx};

use crate::model::RunStatus;

use super::types::*;

use super::App;

impl App {
    /// Drain bridge events and land them in state. Returns true when the view changed.
    pub fn poll(&mut self, time: f64, tx: &mut Tx) -> bool {
        self.now = time;
        let overlay_open = !matches!(self.overlay, Overlay::None);
        if overlay_open && !self.overlay_open_prev {
            self.focus_return_key = tx.focused().map(str::to_string);
        }
        if !overlay_open
            && self.overlay_open_prev
            && let Some(key) = self.focus_return_key.take()
        {
            tx.return_focus(key, true);
        }
        self.overlay_open_prev = overlay_open;
        let mut changed = self.sync_draft();
        changed |= self.drain_model_detection();
        if let Some((_, until)) = &self.toast
            && time >= *until
        {
            self.toast = None;
            changed = true;
        }
        // Stop watchdog: a cancel accepted by the Host settles through the
        // turn-end events; if none land within ten seconds, settle locally
        // so the composer cannot stay wedged in Running. The deadline is
        // armed at Stop with `Tx::wake_at` and re-armed here while the
        // cancel is still pending, because a resting window draws no
        // frames to run `poll` on its own.
        if self.stop_request.is_some() && time - self.stop_since < super::prompt::STOP_WATCHDOG_SECS
        {
            tx.wake_at(self.stop_since + super::prompt::STOP_WATCHDOG_SECS);
        }
        if self.connector_auth.is_some() {
            tx.wake_at(self.connector_auth_poll_at.max(time + 1.0));
            if self.connectors_request.is_none() && time >= self.connector_auth_poll_at {
                self.connector_auth_poll_at = time + 1.0;
                changed |= self.request_connector_auth_refresh();
            }
        }
        if self.stop_request.is_some()
            && time - self.stop_since > super::prompt::STOP_WATCHDOG_SECS
            && self.session.status == RunStatus::Running
        {
            self.stop_request = None;
            for turn in &mut self.session.turns {
                if turn.is_running() {
                    turn.status = crate::model::TurnStatus::Interrupted;
                }
            }
            self.session.status = RunStatus::Idle;
            self.awaiting_turn = false;
            self.prompt_request = None;
            self.notify(crate::t!("notify.turn_stopped"), tx);
            changed = true;
        }
        for terminal in &self.terminals {
            if terminal.take_dirty() {
                changed = true;
            }
        }
        if let Some(host) = self.browser.as_mut() {
            let visible: Vec<u64> = if self.view == View::Browser {
                self.browser_tab.into_iter().collect()
            } else {
                Vec::new()
            };
            host.set_visible_tabs(&visible);
            if host.poll() {
                changed = true;
            }
        }
        let mut events = Vec::new();
        if let Some(bridge) = &self.bridge {
            while let Some(event) = bridge.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            changed |= self.handle_bridge(event, tx);
        }
        changed |= self.drain_read_aloud(tx);
        changed |= self.sync_cot_live_blocks(tx);
        // Home whale: while a ripple plays, poll advances one 24fps frame per
        // tick and re-arms a wake for the next frame boundary; reduced motion
        // stops it cleanly (view-recorded preference gates play too).
        if crate::ui::home_whale::poll_wake(time, tx, crate::ui::home_whale::reduced_motion()) {
            changed = true;
        }
        // Capture level: poll folds the live capture RMS for the
        // composer mic waveform (sampled every 50 ms by the sync) and
        // drains samples on the same tick; wake on that cadence while
        // recording so the trace and elapsed readout animate on a
        // resting window.
        if self.voice.recording {
            tx.wake_at(time + crate::voice::CAPTURE_WAVEFORM_INTERVAL_SECS);
        }
        changed |= self.sync_capture_level();
        // Voice-setup preview: poll folds the preview RMS into state
        // while the dialog is open; wake briefly so the meter animates
        // even on a resting window (no new polling loop).
        if matches!(self.overlay, Overlay::VoiceSetup) {
            tx.wake_at(time + 0.15);
        }
        changed |= self.sync_mic_preview(tx);
        if changed {
            self.request_card_details();
        }
        let mut history = Vec::new();
        if let Some(rx) = &self.history_rx {
            while let Ok(event) = rx.try_recv() {
                history.push(event);
            }
        }
        for event in history {
            match event {
                HistoryEvent::Scanned(summaries) => {
                    self.history = summaries;
                    self.try_open_pending_session();
                    changed = true;
                }
                HistoryEvent::Loaded(session) => {
                    let mut session = *session;
                    for turn in &mut session.turns {
                        if turn.is_running() {
                            turn.status = crate::model::TurnStatus::Interrupted;
                        }
                    }
                    session.status = RunStatus::Idle;
                    self.session = session;
                    self.needs_resume = true;
                    self.awaiting_turn = false;
                    self.prompt_request = None;
                    self.overlay = Overlay::None;
                    self.view = View::Session;
                    self.session_tab = SessionTab::Chat;
                    self.set_activity_drill_down(ActivityDrillDown::Overview);
                    self.pending_cwd = None;
                    self.inspector_root = None;
                    self.files.clear();
                    self.file_preview = None;
                    self.file_preview_error = None;
                    self.selected_file = None;
                    self.file_tree_expanded.clear();
                    self.terminals.clear();
                    self.terminal_active = 0;
                    self.terminal_screen = None;
                    self.terminal_error = None;
                    self.feedback.clear();
                    self.feedback_list_request = None;
                    self.feedback_action_request = None;
                    tx.scroll_to_bottom("transcript");
                    tx.focus("composer", true);
                    changed = true;
                    // The local load only reads the log; the Host must own
                    // the session write handle before discovery (slash
                    // commands) or a prompt can target it. Resume here (or
                    // on Ready when the runtime is still starting) instead
                    // of deferring to the first send.
                    if self.phase.is_ready() {
                        if let Some(bridge) = &self.bridge {
                            let session_id = self.session.id.clone();
                            self.resume_request = Some(bridge.resume(&session_id));
                        }
                    } else {
                        self.resume_on_ready = Some(self.session.id.clone());
                    }
                    self.request_feedback();
                    self.fetch_context_pressure();
                    if self.inspector_open {
                        self.refresh_inspector();
                    }
                }
                HistoryEvent::Failed(message) => {
                    self.notify(message, tx);
                    changed = true;
                }
            }
        }
        let mut exchanges = Vec::new();
        if let Some(rx) = &self.remote_exchange_rx {
            while let Ok(outcome) = rx.try_recv() {
                exchanges.push(outcome);
            }
        }
        if !exchanges.is_empty() {
            self.remote_exchange_rx = None;
        }
        for outcome in exchanges {
            self.apply_remote_exchange(outcome, tx);
            changed = true;
        }
        let mut panels = Vec::new();
        if let Some(rx) = &self.panel_rx {
            while let Ok(event) = rx.try_recv() {
                panels.push(event);
            }
        }
        for event in panels {
            match event {
                PanelEvent::Loaded(loaded) => {
                    let PanelLoaded {
                        workspaces,
                        automation,
                        profile,
                        plugin_versions,
                        connectors,
                        profile_files,
                    } = *loaded;
                    self.workspaces = workspaces;
                    self.automation = automation;
                    self.profile = profile;
                    self.sanitize_stored_reasoning();
                    self.sanitize_current_route_effort();
                    self.plugin_versions = plugin_versions;
                    self.connectors = connectors;
                    self.profile_files = profile_files;
                    self.panel_busy = false;
                    changed = true;
                }
                PanelEvent::PluginFinished {
                    action,
                    package,
                    result,
                } => {
                    self.panel_busy = false;
                    self.plugin_busy = None;
                    match result {
                        Ok(_) => {
                            self.plugin_failure = None;
                            self.plugin_confirm_remove = false;
                            self.overlay = Overlay::None;
                            let verb = match action {
                                crate::dsh_state::PluginAction::Add => {
                                    crate::t!("notify.plugin_verb_installed")
                                }
                                crate::dsh_state::PluginAction::Remove => {
                                    crate::t!("notify.plugin_verb_removed")
                                }
                            };
                            self.track_install_result(&package, true, None, 0);
                            self.notify(
                                crate::t!(
                                    "notify.plugin_verb_result",
                                    verb = verb,
                                    package = package
                                ),
                                tx,
                            );
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => {
                            self.track_install_result(&package, false, Some(&error), 0);
                            self.fail_plugin_change(action, error.clone());
                            self.notify(
                                crate::t!("notify.package_error", package = package, error = error),
                                tx,
                            );
                        }
                    }
                    changed = true;
                }
                PanelEvent::Failed(error) => {
                    self.panel_error = Some(error);
                    self.panel_busy = false;
                    changed = true;
                }
            }
        }
        if let Some(rx) = &self.update_rx
            && let Ok(result) = rx.try_recv()
        {
            self.update_rx = None;
            self.update_busy = false;
            match result {
                Ok((local, latest)) => self.update_check = Some((local, latest)),
                Err(error) => self.update_error = Some(error),
            }
            changed = true;
        }
        self.poll_binary_update();
        self.land_binary_update(tx);
        if let Some(rx) = &self.prs_rx
            && let Ok(result) = rx.try_recv()
        {
            self.prs_busy = false;
            self.prs_rx = None;
            match result {
                Ok(prs) => self.pull_requests = Some(prs),
                Err(error) => self.prs_error = Some(error),
            }
            changed = true;
        }
        if let Some(rx) = &self.forge_rx
            && let Ok(readiness) = rx.try_recv()
        {
            self.forge_rx = None;
            self.forge_readiness = Some(readiness);
            changed = true;
        }
        if let Some(rx) = &self.pr_diff_rx
            && let Ok(result) = rx.try_recv()
        {
            self.pr_diff_rx = None;
            match result {
                Ok(diff) => self.pr_diff = Some(diff),
                Err(error) => {
                    self.pr_diff_error = Some(error);
                    self.overlay = Overlay::None;
                }
            }
            changed = true;
        }
        if let Some(rx) = &self.pr_review_rx
            && let Ok(result) = rx.try_recv()
        {
            self.pr_review_rx = None;
            self.pr_review_busy = false;
            match result {
                Ok(()) => {
                    self.notify(crate::t!("notify.pr_review_submitted"), tx);
                    self.load_pull_requests();
                }
                Err(error) => self.notify(crate::t!("notify.error.pr_review", error = error), tx),
            }
            changed = true;
        }
        if let Some(rx) = &self.pr_inline_rx
            && let Ok(result) = rx.try_recv()
        {
            self.pr_inline_rx = None;
            self.pr_inline_busy = false;
            match result {
                Ok(()) => {
                    self.notify(crate::t!("notify.inline_comment_added"), tx);
                    self.load_pull_requests();
                }
                Err(error) => {
                    self.notify(crate::t!("notify.error.inline_review", error = error), tx)
                }
            }
            changed = true;
        }
        if let Some(rx) = &self.updates_rx
            && let Ok(updates) = rx.try_recv()
        {
            self.plugin_updates = Some(updates);
            self.updates_busy = false;
            self.updates_rx = None;
            changed = true;
        }
        let mut inspector = Vec::new();
        if let Some(rx) = &self.inspector_rx {
            while let Ok(event) = rx.try_recv() {
                inspector.push(event);
            }
        }
        for event in inspector {
            match event {
                InspectorEvent::Loaded {
                    root,
                    files,
                    environment,
                } => {
                    self.inspector_root = Some(root);
                    self.files = files;
                    self.environment = environment;
                    self.inspector_busy = false;
                    changed = true;
                }
                InspectorEvent::Preview { relative, result } => match result {
                    Ok((preview, image)) => {
                        // Drop a preview overtaken by a newer selection; a
                        // late load must not resurrect the previous file.
                        if self.selected_file.as_deref() == Some(relative.as_str()) {
                            self.file_preview_error = None;
                            self.file_image_handle = match (&self.image_cache, &image) {
                                (Some(cache), Some(bytes)) => Some(cache.load(bytes.clone())),
                                _ => None,
                            };
                            self.file_image_ready_seen = false;
                            self.file_image = image;
                            self.file_preview = Some(FilePreview {
                                relative,
                                text: preview.text,
                                truncated: preview.truncated,
                            });
                        }
                        // The read finished on a worker thread: poll must
                        // report the change or the new preview stays
                        // unpainted until an unrelated focus change.
                        changed = true;
                    }
                    Err(error) => {
                        self.notify(error.clone(), tx);
                        if self.selected_file.as_deref() == Some(relative.as_str()) {
                            self.file_preview_error = Some(FilePreviewError {
                                relative,
                                message: error,
                            });
                        }
                        changed = true;
                    }
                },
                InspectorEvent::Rendered { result } => match result {
                    Ok(path) => {
                        let roots = path
                            .parent()
                            .map(|parent| vec![parent.display().to_string()])
                            .unwrap_or_default();
                        self.open_browser_file(&path, roots);
                        changed = true;
                    }
                    Err(error) => {
                        self.notify(crate::t!("notify.error.render_failed", error = error), tx)
                    }
                },
                InspectorEvent::Uploaded { result } => {
                    self.inspector_busy = false;
                    match result {
                        Ok(count) => {
                            self.inspector_root = None;
                            self.files.clear();
                            self.refresh_inspector();
                            self.notify(
                                if count == 1 {
                                    crate::t!("notify.uploaded_one", count = count)
                                } else {
                                    crate::t!("notify.uploaded_many", count = count)
                                },
                                tx,
                            );
                        }
                        Err(error) => {
                            self.notify(crate::t!("notify.error.upload_failed", error = error), tx)
                        }
                    }
                    changed = true;
                }
            }
        }
        let mut profile_events = Vec::new();
        if let Some(rx) = &self.profile_rx {
            while let Ok(event) = rx.try_recv() {
                profile_events.push(event);
            }
        }
        for event in profile_events {
            match event {
                ProfileEvent::Loaded(result) => {
                    self.profile_busy = false;
                    match result {
                        Ok(patch) => {
                            self.profile_draft = TextEdit::new(patch.text);
                            self.profile_error = None;
                        }
                        Err(error) => self.profile_error = Some(error),
                    }
                    changed = true;
                }
                ProfileEvent::ConnectorLoaded(result) => {
                    self.profile_busy = false;
                    match result {
                        Ok(editable) => {
                            let spec = &editable.spec;
                            self.connector_edit_id = Some(editable.id);
                            self.connector_confirm_remove = None;
                            self.connector_server = TextEdit::new(spec.server.clone());
                            self.connector_transport = match spec.transport.as_str() {
                                "streamable-http" => ConnectorTransport::Http,
                                _ => ConnectorTransport::Stdio,
                            };
                            self.connector_command =
                                TextEdit::new(spec.command.clone().unwrap_or_default());
                            self.connector_args = TextEdit::new(spec.args.join(" "));
                            self.connector_url =
                                TextEdit::new(spec.url.clone().unwrap_or_default());
                            self.connector_oauth_key =
                                TextEdit::new(spec.oauth_key.clone().unwrap_or_default());
                            self.connector_env = TextEdit::new(
                                spec.env
                                    .iter()
                                    .map(|(key, value)| format!("{key}={value}"))
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            );
                            self.profile_error = None;
                            self.overlay = Overlay::AddConnector;
                        }
                        Err(error) => {
                            self.profile_error = Some(error.clone());
                            self.notify(
                                crate::t!("notify.error.connector_edit", error = error),
                                tx,
                            );
                        }
                    }
                    changed = true;
                }
                ProfileEvent::ProviderLoaded(load) => {
                    self.profile_busy = false;
                    // A load overtaken by a provider switch (or by
                    // leaving the detail page) must not seed another
                    // provider's form under the current header.
                    if self.provider_detail.as_deref() == Some(load.provider.as_str()) {
                        match load.result {
                            Ok(editable) => {
                                self.seed_provider_form(&editable.spec);
                                self.provider_detail_spec = Some(editable.spec);
                                self.provider_error = None;
                            }
                            Err(error) => {
                                self.provider_detail_spec = None;
                                self.provider_error = Some(error);
                            }
                        }
                    }
                    changed = true;
                }
                ProfileEvent::ProviderApplied(result) => {
                    self.profile_busy = false;
                    let pending = self.provider_pending.take();
                    match result {
                        Ok(super::types::ProviderApplyOutcome::AlreadyConnected(provider)) => {
                            self.profile_error = None;
                            self.provider_error = None;
                            if matches!(pending, Some(super::types::ProviderPending::Add)) {
                                self.integrations_template = None;
                                self.integrations_error = None;
                                self.overlay = if self.integrations_from_settings {
                                    Overlay::Settings
                                } else {
                                    Overlay::Model
                                };
                                self.integrations_from_settings = false;
                            }
                            self.notify(
                                crate::t!(
                                    "dialogs.integrations.already_connected",
                                    provider = provider
                                ),
                                tx,
                            );
                        }
                        Ok(_) => {
                            self.profile_error = None;
                            self.provider_error = None;
                            match pending {
                                Some(super::types::ProviderPending::Add) => {
                                    self.integrations_template = None;
                                    self.integrations_error = None;
                                    self.overlay = if self.integrations_from_settings {
                                        Overlay::Settings
                                    } else {
                                        Overlay::Model
                                    };
                                    self.integrations_from_settings = false;
                                }
                                Some(super::types::ProviderPending::Edit) => {
                                    if let Some(spec) = self.provider_pending_spec.take() {
                                        self.provider_detail = Some(spec.provider.clone());
                                        self.seed_provider_form(&spec);
                                        self.provider_detail_spec = Some(spec);
                                    }
                                }
                                Some(super::types::ProviderPending::Remove) => {
                                    self.close_provider_detail();
                                }
                                None => {}
                            }
                            self.notify(crate::t!("notify.profile_updated_restart"), tx);
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => {
                            self.provider_pending_spec = None;
                            self.profile_error = Some(error.clone());
                            self.provider_error = Some(error.clone());
                            if matches!(pending, Some(super::types::ProviderPending::Add)) {
                                self.integrations_error = Some(error.clone());
                            }
                            self.notify(error, tx);
                        }
                    }
                    changed = true;
                }
                ProfileEvent::Applied(result) => {
                    self.profile_busy = false;
                    match result {
                        Ok(_) => {
                            self.profile_error = None;
                            self.connector_edit_id = None;
                            self.connector_confirm_remove = None;
                            self.overlay = Overlay::None;
                            self.notify(crate::t!("notify.profile_updated_restart"), tx);
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => {
                            self.profile_error = Some(error.clone());
                            self.notify(error, tx);
                        }
                    }
                    changed = true;
                }
            }
        }
        if self.file_image.is_none() {
            self.file_image_handle = None;
        } else if !self.file_image_ready_seen
            && self
                .file_image_handle
                .as_ref()
                .is_some_and(|handle| handle.is_ready())
        {
            self.file_image_ready_seen = true;
            changed = true;
        }
        changed
    }
}

#[cfg(test)]
mod tests;
