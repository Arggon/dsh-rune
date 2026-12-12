//! Session lifecycle, history loading, and early actions.

use std::path::PathBuf;
use std::sync::mpsc;

use rune::{TextEdit, Tx, Waker};

use crate::model::{RunStatus, Session};
use crate::runtime::{Bridge, Options};
use crate::session_state::FontRole;
use crate::theme::Theme;

use super::types::*;

use super::App;

impl App {
    /// The appearance for this frame.
    pub fn theme(&self, system_dark: bool) -> Theme {
        let mut theme = Theme::resolve(self.scheme, system_dark);
        let accent = match self.session_state.accent {
            1 => Some(("#8b5cf6", "#7c3aed")),
            2 => Some(("#10b981", "#059669")),
            3 => Some(("#f59e0b", "#d97706")),
            _ => None,
        };
        if let Some((accent, hover)) = accent {
            if let Some(accent) = rune::color::hex(accent) {
                theme.accent = accent;
            }
            if let Some(hover) = rune::color::hex(hover) {
                theme.accent_hover = hover;
            }
        }
        let state = &self.session_state;
        theme.text_font = Theme::text_style(
            state.font_size(FontRole::Text),
            crate::theme::resolve_family(state.font_family(FontRole::Text), rune::Family::Sans),
        );
        theme.code_font = Theme::code_style(
            state.font_size(FontRole::Code),
            crate::theme::resolve_family(state.font_family(FontRole::Code), rune::Family::Mono),
        );
        theme.terminal_font = Theme::terminal_style(
            state.font_size(FontRole::Terminal),
            crate::theme::resolve_family(state.font_family(FontRole::Terminal), rune::Family::Mono),
        );
        theme
    }

    /// Step one per-role font size and persist it.
    pub fn bump_font_size(&mut self, role: FontRole, delta: f32, tx: &mut Tx) {
        self.session_state.bump_font_size(role, delta);
        tx.instant();
    }

    /// Advance one per-role font family choice and persist it.
    pub fn cycle_font_family(&mut self, role: FontRole, tx: &mut Tx) {
        self.session_state.cycle_font_family(role);
        tx.instant();
    }

    /// Switch the accent preset and persist it.
    pub fn set_accent(&mut self, accent: u8, tx: &mut Tx) {
        self.session_state.accent = accent;
        self.session_state.save();
        tx.instant();
    }

    /// Open a fresh session, keeping the current one when it has content.
    pub fn new_session(&mut self) {
        self.track_sidebar_click("new_session");
        if !self.session.turns.is_empty() {
            let previous = std::mem::take(&mut self.session);
            self.saved.insert(0, previous);
        } else {
            self.session = Session::default();
        }
        self.session.workspace = self.config.workspace.display().to_string();
        self.clear_live_jobs();
        self.session.status = if self.phase.is_ready() {
            RunStatus::Idle
        } else {
            RunStatus::Starting
        };
        self.draft = TextEdit::new("");
        self.feedback.clear();
        self.feedback_list_request = None;
        self.feedback_action_request = None;
        self.overlay = Overlay::None;
        self.awaiting_turn = false;
        self.needs_resume = false;
        self.feedback.clear();
        self.feedback_list_request = None;
        self.feedback_action_request = None;
        self.pending_cwd = None;
        self.pending_prompt = None;
        self.pending_attachments = Vec::new();
        self.session_tab = SessionTab::Chat;
        self.set_activity_drill_down(ActivityDrillDown::Overview);
    }

    /// Switch to a session from this process's history.
    pub fn open_saved(&mut self, index: usize) {
        if index >= self.saved.len() {
            return;
        }
        let mut next = self.saved.remove(index);
        std::mem::swap(&mut self.session, &mut next);
        if !next.turns.is_empty() {
            self.saved.insert(0, next);
        }
        self.overlay = Overlay::None;
        self.awaiting_turn = false;
        self.needs_resume = false;
        self.clear_live_jobs();
        self.set_activity_drill_down(ActivityDrillDown::Overview);
    }

    /// Close one saved-session tab, parking it back to the history list.
    ///
    /// Only saved sessions render a close control; the current session
    /// stays open until another tab or history row replaces it.
    pub fn close_session_tab(&mut self, index: usize) {
        if index < self.saved.len() {
            self.saved.remove(index);
        }
    }

    /// Start the SDK runtime (called from `setup`, never from the view).
    /// The current route effort is dropped first when the known
    /// inventory proves the current model does not support it, so a
    /// reconnect cannot resend an effort `initialize` will reject.
    pub fn start_runtime(&mut self) {
        self.sanitize_current_route_effort();
        self.analytics = super::analytics::AnalyticsGate::default();
        self.analytics_enabled_request = None;
        self.clear_failure_report();
        let Some(wake) = self.wake.clone() else {
            self.enter_failed_phase_silent("No UI waker was installed".into());
            return;
        };
        self.remote_env_override = std::env::var_os("DSH_RUNE_REMOTE_URL").is_some_and(|value| !value.is_empty());
        let env_url = std::env::var("DSH_RUNE_REMOTE_URL").ok();
        let env_token = std::env::var("DSH_RUNE_REMOTE_TOKEN").ok();
        match crate::remote_profile::select_launch(env_url.as_deref(), env_token.as_deref(), &self.remote_doc) {
            Err(error) => {
                self.enter_failed_phase_silent(error.to_string());
                return;
            }
            Ok(Some(plan)) => {
                self.start_remote(plan, wake);
                return;
            }
            Ok(None) => {}
        }
        let opts = Options {
            repo_root: self.config.repo_root.clone(),
            provider: self.config.provider.clone(),
            model: self.config.model.clone(),
            cwd: self.config.workspace.clone(),
            reasoning_effort: self.config.effort.clone(),
            dsh_home: crate::history::home(),
        };
        match Bridge::spawn(opts, Box::new(move || wake())) {
            Ok(bridge) => {
                let init = bridge.initialize(true, true);
                self.bridge = Some(bridge);
                self.init_request = Some(init);
                self.phase = RuntimePhase::Starting;
            }
            Err(error) => {
                self.enter_failed_phase_silent(error.to_string());
            }
        }
    }


    /// Attach through a gateway remote plan (env exchange or stored profile).
    ///
    /// The env-token exchange runs here on the setup path with the connect
    /// timeout bounding any stall; stored profiles skip straight to spawn.
    fn start_remote(&mut self, plan: crate::remote_profile::LaunchPlan, wake: Waker) {
        let (origin, cookie_pair, profile_id) = match plan {
            crate::remote_profile::LaunchPlan::Stored { profile_id, origin, cookie_pair } => (origin, cookie_pair, Some(profile_id)),
            crate::remote_profile::LaunchPlan::Exchange { origin, token } => {
                match crate::runtime::remote_connect(&origin, &token) {
                    Ok(cookie_pair) => (origin, cookie_pair, self.remote_doc.active_id.clone()),
                    Err(message) => {
                        self.enter_failed_phase_silent(format!("Could not pair with {origin}: {message}. Paste a fresh dsh web URL in Settings > Runtime to re-pair."));
                        return;
                    }
                }
            }
        };
        let opts = Options {
            repo_root: self.config.repo_root.clone(),
            provider: self.config.provider.clone(),
            model: self.config.model.clone(),
            cwd: self.config.workspace.clone(),
            reasoning_effort: self.config.effort.clone(),
            dsh_home: std::env::var_os("DSH_HOME").map(PathBuf::from),
        };
        match Bridge::spawn_remote(&origin, &cookie_pair, opts, Box::new(move || wake())) {
            Ok(bridge) => {
                let init = bridge.initialize(true, true);
                self.bridge = Some(bridge);
                self.init_request = Some(init);
                self.phase = RuntimePhase::Starting;
                self.remote_origin = Some(origin.clone());
                self.remote_profile_id = profile_id;
                self.remote_status = Some(format!("Remote host {origin}"));
                self.remote_list_pending = true;
            }
            Err(error) => {
                self.enter_failed_phase_silent(error.to_string());
            }
        }
    }

    /// Ask the remote host for its session list (remote mode only).
    pub(super) fn request_session_list(&mut self) {
        if self.session_list_request.is_some() {
            self.remote_list_pending = false;
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.session_list_request = Some(bridge.session_list());
            self.remote_list_pending = false;
        }
    }
    /// Scan persisted sessions on a worker thread; the sidebar fills in when it lands.
    pub fn start_history(&mut self) {
        if self.remote_origin.is_some() {
            self.remote_list_pending = true;
            if self.phase.is_ready() {
                self.request_session_list();
            }
            return;
        }
        let Some(home) = crate::history::home() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.history_tx = Some(tx.clone());
        self.history_rx = Some(rx);
        let wake = self.wake.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-history-scan".into())
            .spawn(move || {
                let summaries = crate::history::scan(&home);
                let _ = tx.send(HistoryEvent::Scanned(summaries));
                if let Some(wake) = wake {
                    wake();
                }
            });
    }

    /// Open a `dsh://` launch link.
    ///
    /// Session links open once the history scan reaches them. Any other
    /// first segment is treated as a view name and routed through
    /// `open_view_name`, so `dsh://extensions/<tab>`, `dsh://plugins`,
    /// `dsh://discover`, `dsh://market`, `dsh://skills`, `dsh://connectors`,
    /// and `dsh://profile` land on the matching Extensions tab.
    pub fn open_deep_link(&mut self, link: &str) {
        if let Some(rest) = link.strip_prefix("dsh://") {
            let mut parts = rest.split('/').filter(|part| !part.is_empty());
            if let Some(first) = parts.next()
                && first != "session"
                && first != "sessions"
            {
                let name = if first == "extensions" || first == "extension" {
                    parts.next().unwrap_or(first)
                } else {
                    first
                };
                if self.open_view_name(name) {
                    return;
                }
            }
        }
        let id = link
            .strip_prefix("dsh://session/")
            .or_else(|| link.strip_prefix("dsh://sessions/"))
            .unwrap_or(link)
            .trim();
        if id.is_empty() {
            return;
        }
        self.pending_session = Some(id.to_string());
        self.try_open_pending_session();
    }

    pub(super) fn try_open_pending_session(&mut self) {
        let Some(id) = self.pending_session.clone() else {
            return;
        };
        if let Some(index) = self.history.iter().position(|summary| summary.id == id) {
            self.pending_session = None;
            self.open_history(index);
        } else if let Some(index) = self.saved.iter().position(|session| session.id == id) {
            self.pending_session = None;
            self.open_saved(index);
        }
    }

    /// Load one persisted session on a worker thread.
    pub fn open_history(&mut self, index: usize) {
        let Some(summary) = self.history.get(index) else {
            return;
        };
        self.session_state
            .mark_read(&summary.id, summary.modified_at);
        self.push_session_status_ack(&summary.id);
        if self.remote_origin.is_some() {
            let summary = summary.clone();
            let mut session = Session::new(summary.id.clone(), summary.workspace.clone());
            session.title = summary.title.clone();
            session.status = RunStatus::Idle;
            self.session = session;
            self.overlay = Overlay::None;
            self.awaiting_turn = false;
            self.needs_resume = true;
            self.feedback.clear();
            self.feedback_list_request = None;
            self.feedback_action_request = None;
            self.pending_cwd = None;
            self.inspector_root = None;
            self.files.clear();
            self.file_preview = None;
            self.selected_file = None;
            self.file_tree_expanded.clear();
            self.terminals.clear();
            self.terminal_active = 0;
            self.terminal_screen = None;
            self.terminal_error = None;
            self.view = View::Session;
            self.session_tab = SessionTab::Chat;
            self.set_activity_drill_down(ActivityDrillDown::Overview);
            if self.phase.is_ready() {
                if let Some(bridge) = &self.bridge {
                    self.resume_request = Some(bridge.resume(&summary.id));
                }
            } else {
                self.resume_on_ready = Some(summary.id.clone());
            }
            return;
        }
        let (Some(tx), Some(wake)) = (self.history_tx.clone(), self.wake.clone()) else {
            return;
        };
        let path = summary.path.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-history-load".into())
            .spawn(move || {
                let event = match crate::history::load(&path) {
                    Ok(session) => HistoryEvent::Loaded(Box::new(session)),
                    Err(error) => HistoryEvent::Failed(error.to_string()),
                };
                let _ = tx.send(event);
                wake();
            });
    }

    /// Open one persisted session in a separate Rune process.
    pub fn open_session_window(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if let Ok(executable) = std::env::current_exe() {
            let _ = std::process::Command::new(executable)
                .arg("--session")
                .arg(id)
                .spawn();
        }
    }

    /// Toggle a session pin.
    pub fn toggle_session_pin(&mut self, id: &str) {
        self.session_state.toggle_pin(id);
    }

    /// Toggle a session archive mark; the active session cannot be archived.
    pub fn toggle_session_archive(&mut self, id: &str) {
        if id == self.session.id {
            return;
        }
        self.session_state.toggle_archive(id);
    }

    /// Write the active session to a Markdown export.
    pub fn export_session(&mut self, tx: &mut Tx) {
        if self.session.id.is_empty() {
            self.notify(crate::t!("notify.no_session_to_export"), tx);
            return;
        }
        match crate::export::write(&self.session) {
            Ok(path) => self.notify(crate::t!("notify.exported_to", path = path.display()), tx),
            Err(error) => self.notify(crate::t!("notify.error.export", error = error), tx),
        }
    }

    /// Copy the persisted session log into the export directory.
    pub fn export_session_archive(&mut self, tx: &mut Tx) {
        let id = self.session.id.clone();
        self.export_session_archive_by_id(&id, tx);
    }

    /// Export the persisted log for any session by id.
    pub fn export_session_archive_by_id(&mut self, id: &str, tx: &mut Tx) {
        if id.is_empty() {
            self.notify(crate::t!("notify.no_session_to_export"), tx);
            return;
        }
        match crate::export::archive(id) {
            Ok(path) => self.notify(crate::t!("notify.archive_exported_to", path = path.display()), tx),
            Err(error) => self.notify(crate::t!("notify.error.archive_export", error = error), tx),
        }
    }

    /// Start capturing the next key press for one shortcut command.
    pub fn begin_recording_shortcut(&mut self, id: &str, tx: &mut Tx) {
        self.recording_shortcut = Some(id.to_string());
        self.shortcut_error = None;
        tx.instant();
    }

    /// Finish shortcut capture with the captured binding.
    ///
    /// A conflicting binding is rejected with `shortcut_error` and capture
    /// stays active so another chord can be pressed.
    pub fn complete_recording_shortcut(&mut self, binding: crate::keymap::Binding, tx: &mut Tx) {
        let Some(id) = self.recording_shortcut.clone() else {
            return;
        };
        match self.session_state.set_shortcut(&id, binding) {
            Ok(()) => {
                self.recording_shortcut = None;
                self.shortcut_error = None;
            }
            Err(error) => self.shortcut_error = Some(error),
        }
        tx.instant();
    }

    /// Restore one shortcut to its catalog default and persist.
    pub fn reset_shortcut(&mut self, id: &str, tx: &mut Tx) {
        self.session_state.reset_shortcut(id);
        if self.recording_shortcut.as_deref() == Some(id) {
            self.recording_shortcut = None;
        }
        self.shortcut_error = None;
        tx.instant();
    }

    /// Clear one shortcut binding and persist.
    pub fn clear_shortcut(&mut self, id: &str, tx: &mut Tx) {
        self.session_state.clear_shortcut(id);
        if self.recording_shortcut.as_deref() == Some(id) {
            self.recording_shortcut = None;
        }
        self.shortcut_error = None;
        tx.instant();
    }

    /// Toggle desktop notifications and persist the choice.
    pub fn toggle_notifications(&mut self) {
        self.session_state.notifications = !self.session_state.notifications;
        self.session_state.save();
    }

    /// Dismiss the first-run onboarding card.
    pub fn dismiss_onboarding(&mut self) {
        self.session_state.onboarding_done = true;
        self.session_state.save();
    }

    /// Toggle attention sounds and persist the choice.
    pub fn toggle_sounds(&mut self) {
        self.session_state.sounds = !self.session_state.sounds;
        self.session_state.save();
    }

    /// Persist terminal shell and scrollback settings for new tabs.
    pub fn save_terminal_settings(&mut self, tx: &mut Tx) {
        let shell = self.terminal_shell_draft.text.trim().to_string();
        let scrollback = self
            .terminal_scrollback_draft
            .text
            .trim()
            .parse::<usize>()
            .unwrap_or(self.session_state.terminal_scrollback)
            .clamp(500, 50_000);
        self.session_state.terminal_shell = shell;
        self.session_state.terminal_scrollback = scrollback;
        self.session_state.save();
        self.notify(crate::t!("notify.terminal_settings_saved"), tx);
    }

    pub(super) fn notify_event(&self, event: crate::notify::NotifyEvent) {
        let focus = if self.window_focused {
            crate::notify::WindowFocus::Focused
        } else {
            crate::notify::WindowFocus::Unfocused
        };
        let Some(pending) = crate::notify::notification_for(event, focus) else {
            return;
        };
        if self.session_state.notifications {
            crate::notify::post(&pending, self.session_state.sounds);
        } else if self.session_state.sounds {
            crate::notify::play_sound();
        }
    }

    /// Play the attention sound regardless of the toggles, for the settings test button.
    pub fn play_test_sound(&mut self, tx: &mut Tx) {
        crate::notify::play_sound();
        self.notify(crate::t!("notify.test_sound_played"), tx);
    }

    /// Open the rename dialog for one session.
    pub fn open_rename_session(&mut self, id: &str, title: &str, tx: &mut Tx) {
        if self.block_if_held(id, tx) {
            return;
        }
        self.rename_field = TextEdit::new(title);
        self.rename_target = Some(id.to_string());
        self.overlay = Overlay::RenameSession { id: id.to_string() };
        tx.focus("rename-session", true);
    }

    /// Submit the rename dialog.
    pub fn save_rename_session(&mut self, tx: &mut Tx) {
        let Some(id) = self.rename_target.clone() else {
            return;
        };
        let title = self.rename_field.text.trim().to_string();
        if title.is_empty() {
            self.notify(crate::t!("notify.session_title_required"), tx);
            return;
        }
        if self.block_if_held(&id.clone(), tx) {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.rename_request = Some(bridge.rename_session(&id, &title));
        }
    }

    /// Fork the active session and prepare to open its persisted prefix.
    pub fn fork_session(&mut self, tx: &mut Tx) {
        if self.needs_resume && !self.session.id.is_empty() {
            if let Some(bridge) = &self.bridge {
                self.fork_after_resume = true;
                self.resume_request = Some(bridge.resume(&self.session.id.clone()));
                self.notify(crate::t!("notify.forking_session"), tx);
                return;
            }
        }
        let id = self.session.id.clone();
        self.fork_session_by_id(&id, tx);
    }

    /// Fork any session by id (active or saved-but-not-current).
    pub fn fork_session_by_id(&mut self, id: &str, tx: &mut Tx) {
        if id.is_empty() {
            self.notify(crate::t!("notify.start_before_fork"), tx);
            return;
        }
        if id == self.session.id && self.needs_resume {
            if let Some(bridge) = &self.bridge {
                self.fork_after_resume = true;
                self.resume_request = Some(bridge.resume(id));
                self.notify(crate::t!("notify.forking_session"), tx);
                return;
            }
        }
        self.track_branch_click(id);
        if let Some(bridge) = &self.bridge {
            self.fork_parent = Some(id.to_string());
            self.fork_request = Some(bridge.fork_session(id));
            self.notify(crate::t!("notify.forking_session"), tx);
        }
    }

    /// Boundary seq before one turn: the prior turn's closing event, or 0.
    pub(super) fn turn_boundary(&self, position: usize) -> Option<u64> {
        let turn = self.session.turns.get(position)?;
        if turn.is_running() {
            return None;
        }
        Some(
            position
                .checked_sub(1)
                .and_then(|previous| self.session.turns.get(previous))
                .and_then(|previous| previous.end_seq)
                .unwrap_or(0),
        )
    }

    /// Edit one turn's prompt and replay it on a fork of the prior prefix.
    pub fn edit_prompt_at(&mut self, position: usize, tx: &mut Tx) {
        let Some(text) = self
            .session
            .turns
            .get(position)
            .and_then(|turn| turn.prompt.clone())
        else {
            self.notify(crate::t!("notify.no_editable_prompt"), tx);
            return;
        };
        let Some(boundary) = self.turn_boundary(position) else {
            self.notify(crate::t!("notify.wait_turn_finish"), tx);
            return;
        };
        self.prompt_edit = TextEdit::new(&text);
        self.fork_boundary = Some(boundary);
        self.overlay = Overlay::EditPrompt;
        tx.focus("prompt-edit", true);
    }

    /// Regenerate one completed turn on a fork of the prior prefix.
    pub fn regenerate_turn_at(&mut self, position: usize, tx: &mut Tx) {
        let Some(text) = self
            .session
            .turns
            .get(position)
            .and_then(|turn| turn.prompt.clone())
        else {
            self.notify(crate::t!("notify.no_prompt_to_regenerate"), tx);
            return;
        };
        let Some(boundary) = self.turn_boundary(position) else {
            self.notify(crate::t!("notify.wait_turn_finish"), tx);
            return;
        };
        self.start_fork_prompt(text, boundary, tx);
    }

    /// Submit the edited latest prompt on a fork.
    pub fn submit_prompt_edit(&mut self, tx: &mut Tx) {
        let text = self.prompt_edit.text.trim().to_string();
        if text.is_empty() {
            self.notify(crate::t!("notify.enter_prompt"), tx);
            return;
        }
        let Some(boundary) = self.fork_boundary else {
            return;
        };
        self.overlay = Overlay::None;
        self.start_fork_prompt(text, boundary, tx);
    }

    pub(super) fn start_fork_prompt(&mut self, text: String, boundary: u64, tx: &mut Tx) {
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            self.notify(crate::t!("notify.start_before_edit_prompt"), tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.fork_prompt = Some(text);
            self.fork_request = Some(bridge.fork_session_at(&session_id, boundary));
            self.notify(crate::t!("notify.forking_before_turn"), tx);
        }
    }

    /// Open the queued-prompt editor.
    pub fn open_edit_queued(&mut self, tx: &mut Tx) {
        let (Some(item), Some(text)) = (self.queued_id.clone(), self.session.queued.clone()) else {
            return;
        };
        self.queued_edit = TextEdit::new(text);
        self.queued_edit_item = Some(item.clone());
        self.overlay = Overlay::EditQueued { item };
        tx.focus("queued-edit", true);
    }

    /// Save the edited queued prompt.
    pub fn save_queued_edit(&mut self, tx: &mut Tx) {
        let current_id = self.session.id.clone();
        if self.block_if_held(&current_id, tx) {
            return;
        }
        let Some(item) = self.queued_edit_item.clone() else {
            return;
        };
        let text = self.queued_edit.text.trim().to_string();
        if text.is_empty() {
            self.notify(crate::t!("notify.queued_empty"), tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.queued_request = Some(bridge.queued_edit(&self.session.id, &item, &text));
        }
        self.session.queued = Some(text);
        self.overlay = Overlay::None;
    }

    /// Remove the queued prompt.
    pub fn remove_queued(&mut self, tx: &mut Tx) {
        let current_id = self.session.id.clone();
        if self.block_if_held(&current_id, tx) {
            return;
        }
        let Some(item) = self.queued_id.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.queued_request = Some(bridge.queued_remove(&self.session.id, &item));
        }
        self.session.queued = None;
        self.queued_id = None;
        self.overlay = Overlay::None;
        self.notify(crate::t!("notify.queued_removed"), tx);
    }

    /// Ask the Host to steer the running turn toward the queued prompt.
    pub fn steer_queued(&mut self, tx: &mut Tx) {
        let current_id = self.session.id.clone();
        if self.block_if_held(&current_id, tx) {
            return;
        }
        let Some(item) = self.queued_id.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.queued_request = Some(bridge.queued_steer(&self.session.id, &item));
            self.notify(crate::t!("notify.steering_turn"), tx);
        }
    }

    /// Refresh account status, then profile and balances when a grant is stored.
    pub fn request_account(&mut self) {
        if !self.phase.is_ready() || self.account_state_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.account_state_request = Some(bridge.account_state());
            self.account_busy = true;
            self.account_error = None;
        }
    }

    pub(super) fn request_account_details(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.account_profile_request.is_none() {
            self.account_profile_request = Some(bridge.account_profile("en", 0));
        }
        if self.account_balance_request.is_none() {
            self.account_balance_request = Some(bridge.account_balance("en", 0));
        }
        if self.account_notifications_request.is_none() {
            self.account_notifications_request = Some(bridge.account_notifications("en", 0));
        }
    }

    /// Remove the local account grant.
    pub fn sign_out_account(&mut self) {
        if let Some(bridge) = &self.bridge {
            self.account_signout_request = Some(bridge.account_sign_out("en", 0));
            self.account_busy = true;
        }
    }

    /// Start browser sign-in for the DeepSeek account.
    pub fn sign_in_account(&mut self) {
        if let Some(bridge) = &self.bridge {
            self.account_signin_request = Some(bridge.account_sign_in("en", 0));
            self.account_busy = true;
            self.account_error = None;
        }
    }

    /// Cancel the pending sign-in attempt.
    pub fn cancel_account_signin(&mut self) {
        let Some(attempt) = self
            .account_state
            .as_ref()
            .and_then(|state| state.attempt_id.as_deref())
        else {
            return;
        };
        let attempt = attempt.to_string();
        if let Some(bridge) = &self.bridge {
            self.account_cancel_request = Some(bridge.account_cancel_sign_in(&attempt));
            self.account_busy = true;
        }
    }

    /// Dismiss one account notification and report it.
    pub fn dismiss_account_notification(&mut self, id: &str) {
        if let Some(bridge) = &self.bridge {
            let _ = bridge.account_notification_event(id, "dismissed", "en", 0);
        }
        self.account_notifications
            .retain(|notification| notification.id != id);
    }

    /// Report one notification action and consume it locally.
    pub fn act_account_notification(&mut self, id: &str, target: &str, tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            let event = if target == "dismiss" {
                "dismissed"
            } else {
                "cta_clicked"
            };
            let _ = bridge.account_notification_event(id, event, "en", 0);
        }
        self.account_notifications
            .retain(|notification| notification.id != id);
        if target == "account" {
            self.open_settings(SettingsTab::Account);
            self.notify(crate::t!("notify.opened_account_settings"), tx);
        }
    }

    /// Open an external URL in the desktop browser.
    pub fn open_url(&mut self, url: &str, tx: &mut Tx) {
        match std::process::Command::new("xdg-open").arg(url).spawn() {
            Ok(_) => self.notify(crate::t!("notify.opened_browser"), tx),
            Err(error) => self.notify(crate::t!("notify.error.could_not_open_the_browser", error = error), tx),
        }
    }
}
