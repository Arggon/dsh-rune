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
                    && let Some(bridge) = &self.bridge {
                        self.resume_request = Some(bridge.resume(&session));
                    }
                if self.session.status == RunStatus::Starting {
                    self.session.status = RunStatus::Idle;
                }
                self.request_host_state();
                if self.preset_editor_id.is_some() {
                    self.refresh_preset_editor();
                }
                if self.settings_tab == SettingsTab::Config {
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
                self.phase = RuntimePhase::Failed { message };
                self.session.status = RunStatus::Failed;
                self.session.provisional.clear();
                tx.instant();
                true
            }
            Event::Session { session_id, event } => {
                if session_id != self.session.id {
                    return false;
                }
                let changed = crate::model::events::apply_event(&mut self.session, &event);
                if self.session.queued.is_none() {
                    self.queued_id = None;
                }
                if changed {
                    tx.scroll_to_bottom("transcript");
                }
                if event.get("type").and_then(Value::as_str) == Some("assistant/message") {
                    self.request_feedback();
                }
                if event.get("type").and_then(Value::as_str) == Some("turn/end")
                    && event
                        .get("data")
                        .and_then(|data| data.get("reason"))
                        .and_then(|reason| reason.get("kind"))
                        .and_then(Value::as_str)
                        == Some("error")
                {
                    self.desktop_notification("Turn failed", &self.session.title);
                }
                changed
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
                crate::model::events::apply_status(&mut self.session, &status)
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
                self.desktop_notification(
                    "Approval needed",
                    &format!(
                        "{} · {}",
                        request.tool_name,
                        request.reason.as_deref().unwrap_or("")
                    ),
                );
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
                    && open.request_id == request_id {
                        self.overlay = Overlay::None;
                        return true;
                    }
                false
            }
            Event::QueryCompleted { .. } => false,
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
            Event::Response { id, result } => match self.handle_response_host(id, result, tx) {
                Ok(changed) => changed,
                Err(result) => self.handle_session_response(id, result, tx),
            },
            Event::Disconnected {
                message,
                stderr_tail,
            } => {
                self.stderr_tail = stderr_tail;
                self.session.status = RunStatus::Failed;
                self.session.provisional.clear();
                self.phase = RuntimePhase::Failed { message };
                self.queued_stop();
                tx.instant();
                true
            }
        }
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

    pub(super) fn queued_stop(&mut self) {
        self.awaiting_turn = false;
        self.session.queued = None;
    }
}
