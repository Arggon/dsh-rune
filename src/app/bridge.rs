//! Runtime bridge event handling.

use rune::Tx;
use serde_json::Value;

use crate::model::{Item, RunStatus};
use crate::runtime::Event;

use super::helpers::parse_question;

use super::types::*;

use super::App;

impl App {
    /// Apply one runtime event.
    pub(super) fn handle_bridge(&mut self, event: Event, tx: &mut Tx) -> bool {
        match event {
            Event::Ready { .. } => {
                self.phase = RuntimePhase::Ready;
                self.stderr_tail.clear();
                if let Some(session) = self.resume_on_ready.take()
                    && let Some(bridge) = &self.bridge
                {
                    self.resume_request = Some(bridge.resume(&session));
                }
                if self.session.status == RunStatus::Starting {
                    self.session.status = RunStatus::Idle;
                }
                self.open_band_watch(tx);
                self.request_host_state();
                self.request_jobs();
                self.request_analytics_policy();
                if self.remote_list_pending && self.remote_origin.is_some() {
                    self.request_session_list();
                }
                if self.preset_editor_id.is_some() {
                    self.refresh_preset_editor();
                }
                if self.settings_tab == SettingsTab::General
                    || matches!(self.overlay, Overlay::PermissionMenu)
                    || self.extensions_detail.is_some()
                    || (self.view == View::Extensions
                        && self.extensions_tab == ExtensionsTab::Installed)
                {
                    self.request_settings();
                }
                if self.settings_tab == SettingsTab::Account {
                    self.request_account();
                }
                tx.focus("composer", true);
                tx.instant();
                true
            }
            Event::StartFailed { message } => {
                self.enter_failed_phase(message, tx);
                self.session.status = RunStatus::Failed;
                self.session.provisional.clear();
                tx.instant();
                true
            }
            Event::Session { session_id, event } => {
                if let Some(text) = schedule_delivery_text(&event) {
                    self.invalidate_schedule_catalog();
                    self.notify_event(crate::notify::NotifyEvent::ScheduleDelivered(text));
                }
                if session_id != self.session.id {
                    return false;
                }
                let changed = crate::model::events::apply_event(&mut self.session, &event);
                // A rename appends its title event before the RPC response
                // lands; close the dialog in that same transition, but only
                // while the submitted title is still what the field shows.
                let rename_overlay_open = matches!(&self.overlay, Overlay::RenameSession { id } if id == &self.session.id);
                let mut rename_applied = false;
                if event.get("type").and_then(Value::as_str) == Some("session/title")
                    && rename_overlay_open
                    && self.rename_request.is_some()
                    && self.rename_target.as_deref() == Some(self.session.id.as_str())
                    && self.session.title == self.rename_field.text.trim()
                {
                    self.overlay = Overlay::None;
                    rename_applied = true;
                }
                if self.session.queued.is_none() {
                    self.queued_id = None;
                }
                if changed {
                    tx.scroll_to_bottom("transcript");
                }
                if event.get("type").and_then(Value::as_str) == Some("assistant/message") {
                    self.request_feedback();
                }
                match event.get("type").and_then(Value::as_str) {
                    Some("turn/end") => {
                        let failed = event
                            .get("data")
                            .and_then(|data| data.get("reason"))
                            .and_then(|reason| reason.get("kind"))
                            .and_then(Value::as_str)
                            == Some("error");
                        self.notify_event(if failed {
                            crate::notify::NotifyEvent::TurnFailed
                        } else {
                            crate::notify::NotifyEvent::TurnComplete
                        });
                    }
                    Some("tool/call")
                        if event
                            .get("data")
                            .and_then(|data| data.get("name"))
                            .and_then(Value::as_str)
                            == Some("exit_plan_mode") =>
                    {
                        self.notify_event(crate::notify::NotifyEvent::PlanReview);
                    }
                    Some("job/settled") => {
                        let ok = event
                            .get("data")
                            .and_then(|data| data.get("status"))
                            .and_then(Value::as_str)
                            == Some("completed");
                        self.notify_event(crate::notify::NotifyEvent::JobSettled { ok });
                    }
                    _ => {}
                }
                changed || rename_applied
            }
            Event::AssistantStream { session_id, frame } => {
                if session_id != self.session.id {
                    return false;
                }
                let changed =
                    crate::model::provisional::apply_frame(&mut self.session.provisional, &frame);
                if changed {
                    tx.scroll_to_bottom("transcript");
                }
                changed
            }
            Event::SessionStatus { session_id, status } => {
                if session_id != self.session.id {
                    return false;
                }
                let changed = crate::model::events::apply_status(&mut self.session, &status);
                self.fetch_context_pressure();
                changed
            }
            Event::ApprovalRequest {
                id,
                tool_name,
                call_id,
                reason,
                ..
            } => {
                let request = ApprovalRequest {
                    rpc: id,
                    tool_name,
                    call_id,
                    reason,
                };
                self.notify_event(crate::notify::NotifyEvent::ApprovalNeeded);
                if matches!(self.overlay, Overlay::None) {
                    self.overlay = Overlay::Approval(request);
                } else {
                    self.approval_queue.push(request);
                }
                tx.instant();
                true
            }
            Event::UserQuestion {
                id,
                request_id,
                questions,
                ..
            } => {
                self.notify_event(crate::notify::NotifyEvent::UserQuestion);
                let questions = questions.iter().filter_map(parse_question).collect();
                self.overlay = Overlay::Question(QuestionRequest {
                    rpc: id,
                    request_id,
                    questions,
                });
                tx.instant();
                true
            }
            Event::UserQuestionCancelled { request_id } => {
                if let Overlay::Question(open) = &self.overlay
                    && open.request_id == request_id
                {
                    self.overlay = Overlay::None;
                    return true;
                }
                false
            }
            Event::ApprovalCancelled { id } => {
                let mut cleared = false;
                if let Overlay::Approval(open) = &self.overlay
                    && open.rpc == id
                {
                    self.overlay = Overlay::None;
                    cleared = true;
                }
                let before = self.approval_queue.len();
                self.approval_queue.retain(|queued| queued.rpc != id);
                cleared || self.approval_queue.len() != before
            }
            Event::QueryCompleted { .. } => false,
            Event::PluginInstallState {
                request_id,
                phase,
                attempt_index,
                attempt_total,
            } => {
                self.note_plugin_install_progress(&request_id, &phase, attempt_index, attempt_total)
            }
            Event::HostEmit { name, args: _ } => self.handle_host_emit(&name, tx),
            Event::ScheduleChanged => {
                self.invalidate_schedule_catalog();
                true
            }
            Event::JobsChanged {
                session_id,
                job_id,
                kind,
            } => {
                let observed = self
                    .jobs
                    .observed
                    .as_ref()
                    .is_some_and(|obs| obs.job_id == job_id);
                if kind == "output" {
                    if observed {
                        self.refresh_job_observe();
                    }
                    return observed;
                }
                let mine =
                    session_id.is_none() || session_id.as_deref() == Some(self.session.id.as_str());
                if !mine && !observed {
                    return false;
                }
                if mine {
                    self.invalidate_jobs();
                }
                if observed {
                    self.refresh_job_observe();
                }
                true
            }
            Event::SubagentStarted {
                child_session_id, ..
            } => {
                self.push_notice("Subagent started", Some(&child_session_id));
                true
            }
            Event::SubagentFinished {
                child_session_id,
                status,
                ..
            } => {
                let label = if status == "ok" {
                    "Subagent finished"
                } else {
                    "Subagent failed"
                };
                self.push_notice(label, Some(&child_session_id));
                true
            }
            Event::Response { id, result } => {
                if let Err(error) = &result {
                    self.note_writer_held(error, tx);
                }
                match self.handle_response_host(id, result, tx) {
                    Ok(changed) => changed,
                    Err(result) => self.handle_session_response(id, result, tx),
                }
            }
            Event::Disconnected {
                message,
                stderr_tail,
            } => {
                self.stderr_tail = stderr_tail;
                self.session.status = RunStatus::Failed;
                self.session.provisional.clear();
                self.enter_failed_phase(message, tx);
                self.queued_stop();
                tx.instant();
                true
            }
        }
    }

    /// Refetch the automation catalog after a Host schedule change; when a
    /// catalog request is already in flight, refetch again when it lands.
    pub(super) fn invalidate_schedule_catalog(&mut self) {
        if !self.phase.is_ready() {
            return;
        }
        if self.schedule_catalog_request.is_some() {
            self.schedule_refresh_pending = true;
            return;
        }
        self.request_host_state();
    }

    /// Refresh the surfaces visible now, mirroring the Ready-arm gating.
    fn gated_settings_refresh(&mut self) -> bool {
        let mut dispatched = false;
        if self.settings_tab == SettingsTab::General
            || matches!(self.overlay, Overlay::PermissionMenu)
            || self.extensions_detail.is_some()
            || (self.view == View::Extensions && self.extensions_tab == ExtensionsTab::Installed)
        {
            self.request_settings();
            dispatched = true;
        }
        if self.settings_tab == SettingsTab::Account {
            self.request_account();
            dispatched = true;
        }
        dispatched
    }

    /// HostEmit dispatch detection: a request slot newly occupied.
    fn host_state_routed(&self) -> bool {
        self.plugins_request.is_some()
            || self.connectors_request.is_some()
            || self.bundles_request.is_some()
            || self.presets_request.is_some()
            || self.schedule_catalog_request.is_some()
    }

    /// Refresh host state when no part of it is already in flight.
    fn refresh_host_state_once(&mut self) -> bool {
        let before = self.host_state_routed();
        self.request_host_state();
        self.host_state_routed() && !before
    }

    /// Map one $events emit to existing refreshes. Unknown or deliberately
    /// unhandled names are a silent no-op.
    fn handle_host_emit(&mut self, name: &str, tx: &mut Tx) -> bool {
        let cot = matches!(
            name,
            "settings/document-updated"
                | "llm/adapters-updated"
                | "deepseek-account/session-expired"
                | "deepseek-account/model-sign-in-required"
                | "credentials/record-updated"
                | "credentials/reference-updated"
        );
        let mut dispatched = false;
        if cot {
            dispatched = self.invalidate_cot_limits(tx) || dispatched;
        }
        match host_emit_invalidation(name) {
            HostEmitInvalidation::Settings => {
                dispatched = self.gated_settings_refresh() || dispatched;
            }
            HostEmitInvalidation::SettingsAndHost => {
                dispatched = self.gated_settings_refresh() || dispatched;
                dispatched = self.refresh_host_state_once() || dispatched;
            }
            HostEmitInvalidation::Host => {
                dispatched = self.refresh_host_state_once() || dispatched;
            }
            HostEmitInvalidation::Schedule => {
                self.invalidate_schedule_catalog();
                dispatched = dispatched
                    || self.schedule_catalog_request.is_some()
                    || self.schedule_refresh_pending;
            }
            HostEmitInvalidation::NoOp => {}
        }
        if dispatched {
            tx.instant();
        }
        dispatched
    }

    pub(super) fn push_notice(&mut self, text: &str, child: Option<&str>) {
        let label = match child {
            Some(id) => format!("{text} · {}", crate::model::session::clip(id, 18)),
            None => text.to_string(),
        };
        if let Some(turn) = self.session.turns.last_mut() {
            turn.items.push(Item::Notice {
                level: crate::model::NoticeLevel::Info,
                text: label,
            });
        }
    }

    /// Record a session/writer-held failure: the session stays readable but
    /// prompt, rename, and queue actions refuse locally from now on.
    pub(super) fn note_writer_held(&mut self, error: &crate::runtime::RpcError, tx: &mut Tx) {
        let Some(session_id) = writer_held_session(error, &self.session.id) else {
            return;
        };
        if self.held_sessions.contains(&session_id) {
            return;
        }
        self.held_sessions.push(session_id);
        self.notify(crate::t!("notify.session_held_prompting_disabled"), tx);
    }

    /// Whether session_id is writer-held on a remote host.
    pub(super) fn session_held(&self, session_id: &str) -> bool {
        self.held_sessions.iter().any(|held| held == session_id)
    }

    /// Refuse a mutating action on a held session with an explanation.
    /// Returns true when the action was refused.
    pub(super) fn block_if_held(&mut self, session_id: &str, tx: &mut Tx) -> bool {
        if self.session_held(session_id) {
            self.notify(crate::t!("notify.session_held_reading"), tx);
            true
        } else {
            false
        }
    }

    pub(super) fn queued_stop(&mut self) {
        self.awaiting_turn = false;
        self.session.queued = None;
    }
}

/// The delivered prompt text when `event` is a schedule-sourced user
/// message, else `None`. Schedule deliveries arrive as user messages with
/// `source.kind == "schedule"` carrying text content blocks.
pub(super) fn schedule_delivery_text(event: &Value) -> Option<String> {
    if event.get("type").and_then(Value::as_str) != Some("user/message") {
        return None;
    }
    let data = event.get("data")?;
    if data
        .get("source")
        .and_then(|source| source.get("kind"))
        .and_then(Value::as_str)
        != Some("schedule")
    {
        return None;
    }
    let text: String = data
        .get("content")?
        .as_array()?
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    let text = text.trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

/// What a host `$events` emit invalidates. Pure mapping; unknown and
/// deliberately unhandled names are `NoOp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostEmitInvalidation {
    /// Settings surfaces visible now (Ready-arm gating).
    Settings,
    /// Settings surfaces plus host state (plugins/presets/schedule).
    SettingsAndHost,
    /// Host state only.
    Host,
    /// Automation catalog refetch via `invalidate_schedule_catalog`.
    Schedule,
    /// Deliberate no-op (see `host_emit_invalidation`).
    NoOp,
}

/// Map a Cordis `$events` name to the refreshes Rune already owns.
///
/// No-op groups, deliberately: `approval/request` and
/// `user-questions/request` arrive as waterfall frames (never emits);
/// `plugin-manager/install-*`, `schedule/changed`, and `jobs.changed`
/// are already typed for stdio and names differ on the remote path;
/// `agent-preset/selected`, `commands/change`, `goal/activation-changed`,
/// `web/providers-changed`, `api-session/*`, and `cordis/inspect-query*` /
/// `cordis/request-run*` have no single existing refresh callable here
/// (their Web handlers re-read bespoke stores Rune folds from responses
/// and polls).
pub(super) fn host_emit_invalidation(name: &str) -> HostEmitInvalidation {
    match name {
        // The six CoT events: the handler invalidates cot limits first,
        // then applies the surface refresh. `settings/document-updated`
        // also refreshes settings; the LLM/account/credentials five
        // (`llm/models-updated` is not one of the six) refresh settings
        // surfaces plus host state when visible.
        "settings/document-updated" => HostEmitInvalidation::Settings,
        "llm/adapters-updated"
        | "credentials/record-updated"
        | "credentials/reference-updated"
        | "deepseek-account/session-expired"
        | "deepseek-account/model-sign-in-required" => HostEmitInvalidation::SettingsAndHost,
        "llm/models-updated" => HostEmitInvalidation::SettingsAndHost,
        "plugin-manager/changed"
        | "plugin-market/changed"
        | "cordis/dynamic-package"
        | "cordis/dynamic-retract" => HostEmitInvalidation::Host,
        "permission-presets/catalog-changed" => HostEmitInvalidation::SettingsAndHost,
        "schedule/changed" => HostEmitInvalidation::Schedule,
        // Already typed on stdio / already waterfall-handled / bespoke Web
        // store with no single existing refresh: deliberate no-op.
        "approval/request"
        | "user-questions/request"
        | "schedule.changed"
        | "jobs.changed"
        | "plugins.install-state"
        | "plugin-manager/install-state"
        | "plugin-manager/install-log"
        | "plugin-manager/update-state"
        | "agent-preset/selected"
        | "commands/change"
        | "goal/activation-changed"
        | "web/providers-changed" => HostEmitInvalidation::NoOp,
        _ if name.starts_with("api-session/")
            || name.starts_with("cordis/inspect-query")
            || name.starts_with("cordis/request-run") =>
        {
            HostEmitInvalidation::NoOp
        }
        _ => HostEmitInvalidation::NoOp,
    }
}

/// Extract the held session id from a writer-held Response error, if any.
/// Gateway failures carry data.remoteCode=session/writer-held (plus
/// data.sessionId); follow-stream failures carry the code as message prefix.
pub(super) fn writer_held_session(
    error: &crate::runtime::RpcError,
    current: &str,
) -> Option<String> {
    let data = error.data.as_ref();
    let remote_code = data
        .and_then(|value| value.get("remoteCode"))
        .and_then(Value::as_str);
    let is_held = remote_code == Some("session/writer-held")
        || error.message.starts_with("session/writer-held");
    if !is_held {
        return None;
    }
    let from_data = data
        .and_then(|value| value.get("sessionId"))
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty());
    match from_data {
        Some(id) => Some(id.to_owned()),
        None if !current.is_empty() => Some(current.to_owned()),
        None => None,
    }
}

#[cfg(test)]
mod tests;
