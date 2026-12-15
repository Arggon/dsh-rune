use rune::Tx;
use serde_json::Value;

use crate::model::{RunStatus, Session};

use super::types::*;

use super::App;

impl App {
    pub(super) fn handle_session_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> bool {
        if Some(id) == self.session_list_request {
            self.session_list_request = None;
            self.remote_list_pending = false;
            match result {
                Ok(value) => {
                    self.history = remote_session_summaries(&value);
                    self.try_open_pending_session();
                }
                Err(error) => self.notify(
                    crate::t!("notify.error.remote_session_list", error = error),
                    tx,
                ),
            }
            return true;
        }
        if Some(id) == self.rename_request {
            self.rename_request = None;
            match result {
                Ok(value) => {
                    let title = value
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if let Some(target) = self.rename_target.take()
                        && target == self.session.id
                    {
                        self.session.title = title.clone();
                    }
                    self.overlay = Overlay::None;
                    self.start_history();
                    self.notify(crate::t!("notify.session_renamed", title = title), tx);
                }
                Err(error) => {
                    self.notify(crate::t!("notify.error.rename_session", error = error), tx)
                }
            }
            return true;
        }
        if Some(id) == self.account_state_request {
            self.account_state_request = None;
            self.account_busy = false;
            match result {
                Ok(value) => {
                    self.account_state = crate::host_state::parse_account_state(&value);
                    self.account_error = None;
                    if self
                        .account_state
                        .as_ref()
                        .is_some_and(|state| state.status == "credential-stored")
                    {
                        self.request_account_details();
                    } else {
                        self.account_profile = None;
                        self.account_balance = None;
                        self.account_notifications.clear();
                    }
                }
                Err(error) => {
                    self.account_error =
                        Some(crate::t!("notify.error.account_status", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.account_profile_request {
            self.account_profile_request = None;
            match result {
                Ok(value) => {
                    self.account_profile = crate::host_state::parse_account_profile(&value);
                }
                Err(error) => {
                    self.account_error =
                        Some(crate::t!("notify.error.account_profile", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.account_balance_request {
            self.account_balance_request = None;
            match result {
                Ok(value) => {
                    self.account_balance = crate::host_state::parse_account_balance(&value);
                }
                Err(error) => {
                    self.account_error =
                        Some(crate::t!("notify.error.account_balance", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.account_notifications_request {
            self.account_notifications_request = None;
            match result {
                Ok(value) => {
                    self.account_notifications =
                        crate::host_state::parse_account_notifications(&value);
                }
                Err(error) => {
                    self.account_error = Some(crate::t!(
                        "notify.error.account_notifications",
                        error = error
                    ));
                }
            }
            return true;
        }
        if Some(id) == self.account_signout_request {
            self.account_signout_request = None;
            self.account_busy = false;
            match result {
                Ok(value) => {
                    self.account_state = crate::host_state::parse_account_state(&value);
                    self.account_profile = None;
                    self.account_balance = None;
                    self.account_notifications.clear();
                    self.account_error = None;
                    self.notify(crate::t!("notify.signed_out_deepseek"), tx);
                }
                Err(error) => {
                    self.account_error = Some(crate::t!("notify.error.sign_out", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.account_signin_request {
            self.account_signin_request = None;
            self.account_busy = false;
            match result {
                Ok(value) => {
                    self.account_state = crate::host_state::parse_account_state(&value);
                    self.account_error = None;
                    if self
                        .account_state
                        .as_ref()
                        .and_then(|state| state.attempt_url.as_deref())
                        .is_some()
                    {
                        self.notify(crate::t!("notify.complete_signin_browser"), tx);
                    }
                }
                Err(error) => {
                    self.account_error = Some(crate::t!("notify.error.sign_in", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.account_cancel_request {
            self.account_cancel_request = None;
            self.account_busy = false;
            match result {
                Ok(value) => {
                    self.account_state = crate::host_state::parse_account_state(&value);
                }
                Err(error) => {
                    self.account_error =
                        Some(crate::t!("notify.error.cancel_sign_in", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.commands_request {
            self.commands_request = None;
            match result {
                Ok(value) => {
                    self.commands = crate::host_state::parse_commands(&value);
                    self.commands_session = Some(self.session.id.clone());
                }
                Err(error) => {
                    self.notify(crate::t!("notify.error.commands", error = error), tx);
                }
            }
            return true;
        }
        let result = match self.fold_sidechat_response(id, result, tx) {
            Ok(()) => return true,
            Err(unhandled) => unhandled,
        };
        if Some(id) == self.feedback_list_request {
            self.feedback_list_request = None;
            if let Ok(value) = &result {
                self.feedback.clear();
                for item in crate::host_state::parse_feedback_list(value) {
                    self.feedback.insert(item.message_id.clone(), item);
                }
            }
            return true;
        }
        if Some(id) == self.feedback_action_request {
            self.feedback_action_request = None;
            match result {
                Ok(value) => {
                    if let Some(item) = crate::host_state::parse_feedback_item(&value) {
                        self.feedback.insert(item.message_id.clone(), item);
                    } else if let Some(message_id) = value.get("messageId").and_then(Value::as_str)
                    {
                        self.feedback.remove(message_id);
                    } else {
                        self.request_feedback();
                    }
                }
                Err(error) => self.notify(crate::t!("notify.error.feedback", error = error), tx),
            }
            return true;
        }
        if self
            .action_card_request
            .as_ref()
            .is_some_and(|(request, _, _)| *request == id)
        {
            let (_, _card, verb) = self.action_card_request.take().unwrap_or_default();
            match result {
                Ok(value) => match value.get("status").and_then(Value::as_str) {
                    Some("accepted") | Some("settled") => {
                        if verb == "enable" {
                            self.request_host_state();
                        }
                        self.notify(crate::t!("notify.recommendation_updated"), tx);
                    }
                    Some("refused") | Some("unconfirmed") => {
                        let reason = value
                            .get("reason")
                            .and_then(Value::as_str)
                            .unwrap_or("unavailable");
                        self.notify(crate::t!("notify.error.recommendation", error = reason), tx);
                    }
                    _ => self.notify(crate::t!("notify.recommendation_unexpected"), tx),
                },
                Err(error) => {
                    self.notify(crate::t!("notify.error.recommendation", error = error), tx)
                }
            }
            return true;
        }
        if Some(id) == self.fork_request {
            self.fork_request = None;
            match result {
                Ok(value) => {
                    let child = value
                        .get("sessionId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if child.is_empty() {
                        self.notify(crate::t!("notify.fork_no_session"), tx);
                    } else if self.fork_parent.as_deref() == Some(self.session.id.as_str())
                        || self.fork_parent.is_none()
                    {
                        let parent_title = self.session.title.clone();
                        let workspace = self.session.workspace.clone();
                        let next = Session {
                            id: child.clone(),
                            workspace,
                            title: format!("{parent_title} (fork)"),
                            status: RunStatus::Idle,
                            ..Session::default()
                        };
                        self.session = next;
                        self.revealed_secrets.clear();
                        self.needs_resume = false;
                        self.awaiting_turn = false;
                        self.pending_prompt = None;
                        self.pending_attachments = Vec::new();
                        self.overlay = Overlay::None;
                        self.view = View::Session;
                        self.set_activity_drill_down(ActivityDrillDown::Overview);
                        self.pending_session = Some(child.clone());
                        self.start_history();
                        if let Some(prompt) = self.fork_prompt.take() {
                            if let Some(bridge) = &self.bridge {
                                self.prompt_request =
                                    Some(bridge.prompt(&child, &prompt, None, None));
                                self.session.status = RunStatus::Running;
                                self.awaiting_turn = true;
                                self.notify(crate::t!("notify.replaying_edited_prompt"), tx);
                            }
                        } else {
                            self.notify(crate::t!("notify.session_forked"), tx);
                        }
                    } else {
                        self.fork_parent = None;
                        self.start_history();
                        self.notify(crate::t!("notify.session_forked"), tx);
                    }
                }
                Err(error) => {
                    self.fork_prompt = None;
                    self.notify(crate::t!("notify.error.fork", error = error), tx);
                }
            }
            return true;
        }
        if Some(id) == self.queued_request {
            self.queued_request = None;
            if let Err(error) = result {
                self.notify(crate::t!("notify.error.queued_prompt", error = error), tx);
            }
            return true;
        }
        if Some(id) == self.skills_request {
            self.skills_request = None;
            match result {
                Ok(value) => {
                    self.skills = Some(crate::host_state::parse_skills(&value));
                }
                Err(error) => {
                    self.skills = Some(Vec::new());
                    self.notify(crate::t!("notify.error.skills", error = error), tx);
                }
            }
            return true;
        }
        if Some(id) == self.skill_detail_request {
            self.skill_detail_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_skill_detail(&value) {
                    Ok(Some(detail)) => {
                        self.skill_detail = Some(detail);
                        self.skill_detail_error = None;
                    }
                    Ok(None) => {
                        self.skill_detail = None;
                        self.skill_detail_error =
                            Some("Skill not found in this workspace.".to_string());
                    }
                    Err(error) => self.skill_detail_error = Some(error),
                },
                Err(error) => {
                    self.skill_detail_error =
                        Some(crate::t!("notify.error.skill_detail", error = error));
                }
            }
            return true;
        }
        if Some(id) == self.retry_request {
            self.retry_request = None;
            if let Err(error) = result {
                self.session.status = RunStatus::Idle;
                self.awaiting_turn = false;
                self.notify(crate::t!("notify.error.retry", error = error), tx);
            }
            return true;
        }
        if Some(id) == self.stop_request {
            self.stop_request = None;
            match result {
                Ok(_) => {
                    if self.session.status != RunStatus::Running {
                        self.stop_until = None;
                        self.awaiting_turn = false;
                        self.prompt_request = None;
                    }
                }
                Err(error) => {
                    self.stop_until = None;
                    self.notify(crate::t!("notify.error.stop_failed", error = error), tx);
                    self.restart_runtime(tx);
                }
            }
            return true;
        }
        if Some(id) == self.permission_preset_request {
            self.permission_preset_request = None;
            match result {
                Ok(value) => {
                    if let Some(preset) = value.get("currentValue").and_then(Value::as_str) {
                        self.session.permission = Some(preset.to_string());
                    }
                }
                Err(error) => self.notify(
                    crate::t!("notify.error.permission_preset", error = error),
                    tx,
                ),
            }
            return true;
        }
        if Some(id) == self.file_upload_request {
            self.file_upload_request = None;
            let pending = self.pending_file_name.take().unwrap_or_default();
            match result {
                Ok(value) => {
                    let receipt = value
                        .get("receiptId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    let file = value.get("file");
                    let name = file
                        .and_then(|file| file.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or(&pending)
                        .to_string();
                    let bytes = file
                        .and_then(|file| file.get("bytes"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    if receipt.is_empty() {
                        self.notify(crate::t!("notify.upload_no_receipt"), tx);
                    } else {
                        self.attachments
                            .push(StagedAttachment::File(FileAttachment {
                                name: name.clone(),
                                receipt_id: receipt,
                                bytes,
                            }));
                        self.notify(crate::t!("notify.name_attached", name = name), tx);
                    }
                }
                Err(error) => {
                    self.notify(crate::t!("notify.error.file_upload", error = error), tx);
                }
            }
            self.start_next_file_upload();
            return true;
        }
        if Some(id) == self.cwd_request {
            self.cwd_request = None;
            match result {
                Ok(_) => {
                    if let Some(text) = self.pending_prompt.take() {
                        let attachments = std::mem::take(&mut self.pending_attachments);
                        self.dispatch_prompt(text, attachments, tx);
                    }
                }
                Err(error) => {
                    self.pending_prompt = None;
                    self.session.queued = None;
                    self.session.status = RunStatus::Idle;
                    self.awaiting_turn = false;
                    self.notify(
                        crate::t!("notify.error.could_not_open_the_workspace", error = error),
                        tx,
                    );
                }
            }
            return true;
        }
        if Some(id) == self.resume_request {
            self.resume_request = None;
            match result {
                Ok(_) => {
                    self.needs_resume = false;
                    self.open_band_watch(tx);
                    if self.fork_after_resume {
                        self.fork_after_resume = false;
                        self.fork_session(tx);
                    } else if let Some(text) = self.pending_prompt.take() {
                        let attachments = std::mem::take(&mut self.pending_attachments);
                        self.dispatch_prompt(text, attachments, tx);
                    }
                }
                Err(error) if resume_already_open(&error) => {
                    self.needs_resume = false;
                    self.open_band_watch(tx);
                    if self.fork_after_resume {
                        self.fork_after_resume = false;
                        self.fork_session(tx);
                    } else if let Some(text) = self.pending_prompt.take() {
                        let attachments = std::mem::take(&mut self.pending_attachments);
                        self.dispatch_prompt(text, attachments, tx);
                    }
                }
                Err(error) => {
                    self.pending_prompt = None;
                    self.session.queued = None;
                    self.session.status = RunStatus::Idle;
                    self.awaiting_turn = false;
                    self.notify(
                        crate::t!("notify.error.could_not_resume_the_session", error = error),
                        tx,
                    );
                }
            }
            return true;
        }
        if Some(id) == self.init_request {
            self.init_request = None;
            if let Err(error) = result {
                self.enter_failed_phase(error.to_string(), tx);
                tx.instant();
                return true;
            }
            return false;
        }
        if Some(id) == self.prompt_request {
            self.prompt_request = None;
            match result {
                Ok(value) => {
                    self.apply_pending_environment_selection(tx);
                    if let Some(message_id) = value.get("messageId").and_then(Value::as_str) {
                        self.queued_id = Some(message_id.to_string());
                        if self.busy_enter_steer_pending {
                            self.busy_enter_steer_pending = false;
                            if let Some(bridge) = &self.bridge {
                                self.queued_request =
                                    Some(bridge.queued_steer(&self.session.id, message_id));
                            }
                        }
                    }
                }
                Err(error) => {
                    self.session.queued = None;
                    self.session.status = RunStatus::Idle;
                    self.awaiting_turn = false;
                    self.notify(crate::t!("notify.error.prompt_failed", error = error), tx);
                    return true;
                }
            }
        }
        false
    }
}

fn resume_already_open(error: &crate::runtime::RpcError) -> bool {
    error.message.contains("already open or opening")
}

fn remote_session_summaries(value: &Value) -> Vec<crate::history::SessionSummary> {
    let items = value
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    items
        .iter()
        .filter_map(|row| {
            let id = row
                .get("sessionId")
                .or_else(|| row.get("id"))
                .and_then(Value::as_str)?
                .to_string();
            let values = row.get("projections").and_then(|p| p.get("values"));
            let title = values
                .and_then(|v| v.get("title"))
                .and_then(Value::as_str)
                .or_else(|| row.get("title").and_then(Value::as_str))
                .unwrap_or_default()
                .to_string();
            let created_at = values
                .and_then(|v| v.get("createdAt"))
                .and_then(Value::as_u64)
                .or_else(|| row.get("createdAt").and_then(Value::as_u64))
                .unwrap_or(0);
            let modified_at = row.get("updatedAt").and_then(Value::as_u64).unwrap_or(0);
            let workspace = row
                .get("cwd")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            Some(crate::history::SessionSummary {
                id,
                title,
                workspace,
                created_at,
                modified_at,
                path: std::path::PathBuf::new(),
            })
        })
        .collect()
}
