//! Reducer from raw DSH session events to [`Session`] state.
//!
//! The reducer reads `serde_json::Value` rather than deserializing strict types: the event map
//! is merge-extensible across DSH versions, and unknown contributors must not break the client.

use serde_json::Value;

use super::session::{
    Item, LogEntry, NoticeLevel, Route, RunStatus, Session, ToolStatus, TurnStatus, Usage, clip,
};
mod worktree;
#[allow(unused_imports)]
pub use worktree::fold_worktree_records;

pub(super) const MAX_RESULT_CHARS: usize = 64_000;
pub(super) const MAX_ARGUMENT_CHARS: usize = 8_000;

/// Apply one `session.event` payload (the event object, not the notification envelope).
///
/// Returns whether visible state changed.
pub fn apply_event(session: &mut Session, event: &Value) -> bool {
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let data = event.get("data").unwrap_or(&Value::Null);
    let seq = event
        .get("seq")
        .and_then(Value::as_u64)
        .unwrap_or(session.seq);
    let at = event.get("time").and_then(Value::as_u64).unwrap_or(0);
    if seq > session.seq {
        session.seq = seq;
    }
    session.updated_at = session.updated_at.max(at);
    session.trajectory.push(kind, at, data);
    session.push_log(LogEntry {
        time: at,
        kind: kind.to_string(),
        summary: event_summary(kind, data),
    });

    match kind {
        "agent-preset/selected" => {
            let preset = data
                .get("agentPreset")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !preset.is_empty() && session.preset.as_deref() != Some(preset) {
                session.preset = Some(preset.to_string());
                return true;
            }
            false
        }
        "session/title" => {
            let title = data
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !title.trim().is_empty() && title != session.title {
                session.title = title.to_string();
                return true;
            }
            false
        }
        "todo/write" => {
            let todos = data
                .get("todos")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| {
                            let content = row.get("content").and_then(Value::as_str)?;
                            let status = match row
                                .get("status")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                            {
                                "completed" => super::session::TodoStatus::Completed,
                                "in_progress" => super::session::TodoStatus::InProgress,
                                _ => super::session::TodoStatus::Pending,
                            };
                            Some(super::session::TodoItem {
                                content: content.to_string(),
                                status,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            if session.todos == todos {
                return false;
            }
            session.todos = todos;
            true
        }
        "action-cards/decision" => {
            let Some(card_id) = data.get("cardId").and_then(Value::as_str) else {
                return false;
            };
            session.card_decisions.insert(
                card_id.to_string(),
                super::session::CardDecision::from_event(data),
            );
            true
        }
        "workspace-root/change" | "working-directory/change" => {
            let cwd = data
                .get("cwd")
                .or_else(|| data.get("path"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if cwd.is_empty() || cwd == session.workspace {
                return false;
            }
            session.workspace = cwd.to_string();
            true
        }
        "turn/start" => {
            let turn = turn_index(data);
            session.status = RunStatus::Running;
            session.turn_mut(turn, at);
            true
        }
        "turn/end" => {
            let turn = turn_index(data);
            let reason = data.get("reason").cloned().unwrap_or(Value::Null);
            let status = turn_status(&reason);
            let entry = session.turn_mut(turn, at);
            entry.ended_at = Some(at);
            entry.end_seq = Some(seq);
            entry.status = status.clone();
            match &status {
                TurnStatus::Error(message) if !message.is_empty() => {
                    entry
                        .items
                        .push(notice(NoticeLevel::Error, message.clone()));
                }
                TurnStatus::Aborted(reason) if !reason.is_empty() => {
                    entry
                        .items
                        .push(notice(NoticeLevel::Info, format!("Stopped · {reason}")));
                }
                TurnStatus::Blocked(reason) if !reason.is_empty() => {
                    entry
                        .items
                        .push(notice(NoticeLevel::Warning, reason.clone()));
                }
                _ => {}
            }
            if !session.has_running_turn()
                && session
                    .turns
                    .iter()
                    .all(|entry| entry.running_commands == 0)
            {
                session.status = RunStatus::Idle;
            }
            if session.queued.is_some() && !status.is_running() {
                session.queued = None;
            }
            session.provisional.settle_turn(turn);
            if matches!(status, TurnStatus::Interrupted) {
                super::workflow::mark_workflows_interrupted(session, turn);
            }
            true
        }
        "step/start" => {
            let turn = turn_index(data);
            let step = data.get("step").and_then(Value::as_u64).unwrap_or(0) as u32;
            session.turn_mut(turn, at).step = step;
            false
        }
        "user/message" => {
            let source = data
                .get("source")
                .and_then(|source| source.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            if source != "user" {
                return false;
            }
            let text = text_blocks(data.get("content"));
            if text.trim().is_empty() {
                return false;
            }
            if session.queued.as_deref().map(str::trim) == Some(text.trim()) {
                session.queued = None;
            }
            let turn = current_turn(session, at);
            let id = data
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let entry = session.turn_mut(turn, at);
            if entry.prompt.is_none() {
                entry.prompt = Some(text.clone());
            }
            entry.items.push(Item::User { id, text });
            session.ensure_title();
            true
        }
        "assistant/message" => {
            let turn = turn_index(data);
            let step = data.get("step").and_then(Value::as_u64).unwrap_or(0) as u32;
            let message = data.get("message").unwrap_or(&Value::Null);
            let (text, reasoning) = assistant_blocks(message.get("content"));
            if let Some(usage) = parse_usage(data.get("usage")) {
                session.usage.input += usage.input;
                session.usage.output += usage.output;
                session.usage.total = Some(session.usage.input + session.usage.output);
            }
            let interrupted = data
                .get("interrupted")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let id = message
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let entry = session.turn_mut(turn, at);
            entry.items.push(Item::Assistant {
                id,
                text,
                reasoning,
                interrupted,
                at_ms: at,
            });
            session.provisional.settle_step(turn, step);
            true
        }
        "assistant/attempt" => {
            let turn = turn_index(data);
            let step = data.get("step").and_then(Value::as_u64).unwrap_or(0) as u32;
            session.turn_mut(turn, at).items.push(Item::Attempt {
                text: "An attempt ended without a reply".to_string(),
            });
            session.provisional.settle_step(turn, step);
            true
        }
        "tool/call" => {
            let turn = turn_index(data);
            let call_id = data
                .get("callId")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let name = data.get("name").and_then(Value::as_str).unwrap_or("tool");
            let arguments = data
                .get("arguments")
                .and_then(Value::as_str)
                .unwrap_or("{}");
            let entry = session.turn_mut(turn, at);
            if entry
                .items
                .iter()
                .any(|item| matches!(item, Item::Tool { call_id: id, .. } if id == call_id))
            {
                return false;
            }
            entry.items.push(Item::Tool {
                call_id: call_id.to_string(),
                name: name.to_string(),
                arguments: clip(arguments, MAX_ARGUMENT_CHARS),
                status: ToolStatus::Running,
                result: None,
                error: None,
                started_ms: (at > 0).then_some(at),
                finished_ms: None,
                sub_calls: Vec::new(),
            });
            true
        }
        "tool/ptc-dispatch-start" => super::ptc::apply_dispatch_start(session, data, at),
        "tool/ptc-dispatch" => super::ptc::apply_dispatch(session, data, at),
        "tool/result" => {
            let message = data.get("message").unwrap_or(&Value::Null);
            let call_id = message
                .get("toolCallId")
                .and_then(Value::as_str)
                .or_else(|| data.get("callId").and_then(Value::as_str))
                .unwrap_or_default();
            let result = text_blocks(message.get("content"));
            let is_error = message
                .get("isError")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let error = data
                .get("error")
                .and_then(|error| error.get("reason").or_else(|| error.get("message")))
                .and_then(Value::as_str)
                .map(str::to_string);
            let mut changed = false;
            let mut meta_paths: Vec<String> = Vec::new();
            if let Some(meta) = data.get("meta") {
                let (added, paths) = session.review.add_meta_paths(meta);
                if added {
                    changed = true;
                }
                meta_paths = paths;
            }
            let result_turn = turn_index(data);
            let mut matched_turn: Option<u32> = None;
            for turn in &mut session.turns {
                for item in &mut turn.items {
                    if let Item::Tool {
                        call_id: id,
                        status,
                        result: stored,
                        error: stored_error,
                        finished_ms,
                        ..
                    } = item
                        && id == call_id
                    {
                        *status = if is_error {
                            ToolStatus::Error
                        } else {
                            ToolStatus::Ok
                        };
                        *stored = (!result.is_empty()).then(|| clip(&result, MAX_RESULT_CHARS));
                        *stored_error = error.clone();
                        *finished_ms = (at > 0).then_some(at);
                        matched_turn = Some(turn.index);
                        changed = true;
                    }
                }
            }
            if !meta_paths.is_empty() {
                let target = matched_turn.unwrap_or(result_turn);
                super::deliverables::attribute_changed(session, target, meta_paths);
            }
            changed
        }
        "deliverables/presented" => super::deliverables::apply_presented(session, data, at),
        "model/selection" => {
            let provider = data
                .get("provider")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let model = data
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if provider.is_empty() || model.is_empty() {
                return false;
            }
            let route = Route {
                provider: provider.to_string(),
                model: model.to_string(),
                effort: data
                    .get("reasoningEffort")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            if session.route.as_ref() == Some(&route) {
                return false;
            }
            session.route = Some(route);
            true
        }
        "permission/preset" => {
            let preset = data
                .get("preset")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if preset.is_empty() || session.permission.as_deref() == Some(preset) {
                return false;
            }
            session.permission = Some(preset.to_string());
            true
        }
        "sandbox/mode" => {
            let mode = data.get("mode").and_then(Value::as_str).unwrap_or_default();
            if mode.is_empty() || session.sandbox.as_deref() == Some(mode) {
                return false;
            }
            session.sandbox = Some(mode.to_string());
            true
        }
        "plan/mode" => {
            let active = data.get("active").and_then(Value::as_bool).unwrap_or(false);
            if active == session.plan {
                return false;
            }
            session.plan = active;
            true
        }
        "llm/retry-started" => {
            let turn = current_turn(session, at);
            let retry = data.get("retry").and_then(Value::as_u64).unwrap_or(1);
            session.turn_mut(turn, at).items.push(notice(
                NoticeLevel::Warning,
                format!("Retrying · attempt {retry}"),
            ));
            true
        }
        "compaction/start" | "compaction/summary" | "compaction/end" => {
            super::compaction::apply_compaction(session, kind, data, current_turn(session, at), at)
        }
        "command/run" => {
            let name = data
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("command");
            let turn = current_turn(session, at);
            session.turn_mut(turn, at).running_commands += 1;
            if session.turns.iter().all(|entry| !entry.is_running()) {
                session.status = RunStatus::Running;
            }
            session
                .turns
                .iter_mut()
                .find(|entry| entry.index == turn)
                .expect("command turn exists")
                .items
                .push(notice(NoticeLevel::Info, format!("/{name}")));
            true
        }
        "command/done" => {
            let turn = current_turn(session, at);
            if let Some(entry) = session.turns.iter_mut().find(|entry| entry.index == turn) {
                entry.running_commands = entry.running_commands.saturating_sub(1);
            }
            if session.turns.iter().all(|entry| !entry.is_running()) {
                session.status = RunStatus::Idle;
            }
            let text = data.get("text").and_then(Value::as_str).unwrap_or_default();
            if text.trim().is_empty() {
                return false;
            }
            session
                .turn_mut(turn, at)
                .items
                .push(notice(NoticeLevel::Info, clip(text.trim(), 400)));
            true
        }
        "tool-workflow/run-start"
        | "tool-workflow/agent-start"
        | "tool-workflow/agent-end"
        | "tool-workflow/run-end" => {
            super::workflow::apply_workflow(session, kind, data, current_turn(session, at), at)
        }
        "plugin:client-ui-sidechat/forked" => {
            let Some(child) = parse_sidechat_record(data, &session.id) else {
                return false;
            };
            if session
                .side_children
                .iter()
                .any(|entry| entry.id == child.id)
            {
                return false;
            }
            session.side_children.push(child);
            true
        }
        "plugin:worktree/created" => {
            let Some(created) = worktree::parse_worktree_created(data) else {
                return false;
            };
            session
                .worktree_creations
                .push(super::session::WorktreeCreation {
                    worktree: created,
                    owned: seq >= session.inherited_cut,
                    seq,
                });
            true
        }
        "plugin:worktree/entered" => {
            let Some(entered) = worktree::parse_worktree_entered(data) else {
                return false;
            };
            session
                .worktree_entered
                .retain(|existing| existing.path != entered.path);
            session.worktree_entered.push(entered);
            true
        }
        "session/end-seed" if data.get("inherited").and_then(Value::as_bool) == Some(true) => {
            session.inherited_cut = seq;
            for creation in &mut session.worktree_creations {
                creation.owned = creation.seq >= seq;
            }
            false
        }
        "approval/policy" => false,
        _ => {
            session.unsupported += 1;
            false
        }
    }
}

/// Parse one `plugin:client-ui-sidechat/forked` record payload for
/// `session_id`. Mirrors the Host projection (`projection.ts`): the
/// payload must be exactly `{sourceId, childId, childCreatedAt}` with
/// non-empty string ids and a numeric creation time, and only records
/// naming `session_id` itself as source count — a fork of this
/// session inherits the records with the rest of the log, and they
/// name the parent, so the fork lists none of them.
pub(crate) fn parse_sidechat_record(
    data: &Value,
    session_id: &str,
) -> Option<super::session::SideChild> {
    let object = data.as_object()?;
    if object.len() != 3 {
        return None;
    }
    let source = object.get("sourceId")?.as_str()?;
    let child = object.get("childId")?.as_str()?;
    let created_at = object.get("childCreatedAt")?;
    // z.number() accepts floats; the Host writes integer epoch ms.
    let created_at = created_at
        .as_u64()
        .or_else(|| {
            created_at
                .as_i64()
                .filter(|value| *value >= 0)
                .map(|value| value as u64)
        })
        .or_else(|| {
            created_at
                .as_f64()
                .filter(|value| value.is_finite())
                .map(|value| value.max(0.0) as u64)
        })?;
    if source.is_empty() || child.is_empty() || source != session_id {
        return None;
    }
    Some(super::session::SideChild {
        id: child.to_string(),
        created_at,
    })
}

/// Fold a slice of `plugin:client-ui-sidechat/forked` record payloads
/// (in log order) into the side-conversation list for `session_id`:
/// creation order preserved, first record per child wins.
///
/// The live fold in [`apply_event`] is incremental (one record at a
/// time); this batch form is the golden-testable statement of the
/// same rules.
#[allow(dead_code)]
pub fn sidechat_children(records: &[Value], session_id: &str) -> Vec<super::session::SideChild> {
    let mut children: Vec<super::session::SideChild> = Vec::new();
    for data in records {
        let Some(child) = parse_sidechat_record(data, session_id) else {
            continue;
        };
        if !children.iter().any(|entry| entry.id == child.id) {
            children.push(child);
        }
    }
    children
}

/// Apply a `session.status` notification (`running` or `idle`).
pub fn apply_status(session: &mut Session, status: &str) -> bool {
    let next = match status {
        "running" => RunStatus::Running,
        "idle" => {
            if session.turns.iter().any(|turn| turn.is_running()) {
                return false;
            }
            RunStatus::Idle
        }
        _ => return false,
    };
    if session.status == next {
        return false;
    }
    session.status = next;
    true
}

fn current_turn(session: &Session, at: u64) -> u32 {
    match session.turns.last() {
        Some(turn) => turn.index,
        None => {
            let _ = at;
            0
        }
    }
}

fn turn_index(data: &Value) -> u32 {
    data.get("turn").and_then(Value::as_u64).unwrap_or(0) as u32
}

fn turn_status(reason: &Value) -> TurnStatus {
    let kind = reason
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("completed");
    match kind {
        "completed" => TurnStatus::Completed,
        "max-tokens" => TurnStatus::MaxTokens,
        "interrupted" => TurnStatus::Interrupted,
        "aborted" => {
            let why = reason
                .get("reason")
                .and_then(|reason| {
                    reason
                        .get("kind")
                        .and_then(Value::as_str)
                        .or_else(|| reason.as_str())
                })
                .unwrap_or("interrupted");
            TurnStatus::Aborted(why.to_string())
        }
        "blocked" => {
            let why = reason
                .get("reason")
                .and_then(Value::as_str)
                .or_else(|| reason.get("message").and_then(Value::as_str))
                .unwrap_or("blocked by a dependency");
            TurnStatus::Blocked(why.to_string())
        }
        "error" => {
            let message = reason
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .or_else(|| reason.get("message").and_then(Value::as_str))
                .unwrap_or("The turn failed");
            TurnStatus::Error(friendly_failure(message))
        }
        other => TurnStatus::Error(format!("Turn ended: {other}")),
    }
}

fn parse_usage(value: Option<&Value>) -> Option<Usage> {
    let usage = value?;
    let input = usage
        .get("inputTokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let output = usage
        .get("outputTokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let total = usage.get("totalTokens").and_then(Value::as_u64);
    Some(Usage {
        input,
        output,
        total,
    })
}

fn friendly_failure(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    if lower.contains("insufficient balance") || lower.contains("insufficient_balance") {
        return "The DeepSeek account has insufficient balance. Top up the account, or switch to a route with credit.".to_string();
    }
    if lower.contains("missing_credential") || lower.contains("missing credential") {
        return "This route has no credentials. Sign in to DeepSeek, or choose the account route in Model.".to_string();
    }
    if lower.contains("account_sign_in_required") || lower.contains("sign in required") {
        return "Sign in to DeepSeek to use this route.".to_string();
    }
    if lower.contains("rate limit") || lower.contains("too many requests") {
        return "The model route is rate-limited. Wait a moment, then try again.".to_string();
    }
    message.to_string()
}

fn notice(level: NoticeLevel, text: String) -> Item {
    Item::Notice { level, text }
}

pub(super) fn text_blocks(content: Option<&Value>) -> String {
    let Some(Value::Array(blocks)) = content else {
        return String::new();
    };
    let mut text = String::new();
    for block in blocks {
        match block.get("type").and_then(Value::as_str) {
            Some("text") => {
                if let Some(chunk) = block.get("text").and_then(Value::as_str) {
                    if !text.is_empty() && !text.ends_with('\n') {
                        text.push('\n');
                    }
                    text.push_str(chunk);
                }
            }
            Some("image") => text.push_str("[image]"),
            Some("file") => {
                let name = block
                    .get("attachment")
                    .and_then(|attachment| attachment.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("file");
                text.push_str(&format!("[{name}]"));
            }
            _ => {}
        }
    }
    text
}

fn assistant_blocks(content: Option<&Value>) -> (String, Option<String>) {
    let Some(Value::Array(blocks)) = content else {
        return (String::new(), None);
    };
    let mut text = String::new();
    let mut reasoning = String::new();
    for block in blocks {
        let chunk = block
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        match block.get("type").and_then(Value::as_str) {
            Some("text") => text.push_str(chunk),
            Some("reasoning") => reasoning.push_str(chunk),
            _ => {}
        }
    }
    let reasoning = (!reasoning.trim().is_empty()).then_some(reasoning);
    (text, reasoning)
}

fn event_summary(kind: &str, data: &Value) -> String {
    let number = |field: &str| data.get(field).and_then(Value::as_u64);
    match kind {
        "user/message" | "assistant/message" => message_text(data.get("message"))
            .map(|text| clip(&text, 120))
            .unwrap_or_default(),
        "tool/call" => {
            let name = data.get("name").and_then(Value::as_str).unwrap_or("tool");
            let arguments = data
                .get("arguments")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let summary = clip(arguments, 80).replace('\n', " ");
            format!("{name} · {summary}")
        }
        "tool/result" if data.get("error").is_some() => "tool error".to_string(),
        "tool/result" => "tool result".to_string(),
        "step/start" | "step/end" => format!(
            "turn {} · step {}",
            number("turn").unwrap_or(0),
            number("step").unwrap_or(0)
        ),
        "turn/start" | "turn/end" => format!("turn {}", number("turn").unwrap_or(0)),
        "job/registered" | "job/settled" => data
            .get("label")
            .and_then(Value::as_str)
            .map(|label| clip(label, 100))
            .unwrap_or_default(),
        "team/task" => data
            .get("task")
            .and_then(|task| task.get("subject"))
            .and_then(Value::as_str)
            .map(|subject| clip(subject, 100))
            .unwrap_or_default(),
        "goal/change" => data
            .get("goal")
            .and_then(|goal| goal.get("objective"))
            .and_then(Value::as_str)
            .map(|objective| clip(objective, 100))
            .unwrap_or_default(),
        "subagent/catalog" => data
            .get("label")
            .or_else(|| data.get("name"))
            .and_then(Value::as_str)
            .map(|label| clip(label, 100))
            .unwrap_or_default(),
        "plugin:client-ui-sidechat/forked" => data
            .get("childId")
            .and_then(Value::as_str)
            .map(|child| clip(child, 100))
            .unwrap_or_default(),
        "plugin:timeline/report" => data
            .get("report")
            .and_then(|report| report.get("toolCount"))
            .and_then(Value::as_u64)
            .map(|tools| format!("{tools} tool(s)"))
            .unwrap_or_default(),
        "approval/asked" | "approval/decided" => data
            .get("decision")
            .and_then(Value::as_str)
            .unwrap_or("approval")
            .to_string(),
        _ => String::new(),
    }
}

fn message_text(message: Option<&Value>) -> Option<String> {
    let content = message?.get("content")?.as_array()?;
    let text = content.iter().find_map(|block| {
        (block.get("type")?.as_str()? == "text").then(|| block.get("text")?.as_str())?
    })?;
    (!text.trim().is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests;
