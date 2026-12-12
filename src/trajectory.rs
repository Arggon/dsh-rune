//! Per-session trajectory: turns, steps, tools, usage, timeline, and environment records.
//!
//! [`Trajectory::push`] folds one persisted or live session event at a time. Payloads are read
//! as [`serde_json::Value`] because the event map is merge-extensible: unknown kinds and
//! malformed payloads are ignored. Every collection is bounded, so replaying a long Session
//! drops the oldest records instead of growing without limit.

use serde_json::Value;

/// Turns retained before the oldest is dropped.
const MAX_TURNS: usize = 500;
/// Steps retained per turn.
const MAX_STEPS: usize = 500;
/// Tools retained per step.
const MAX_TOOLS: usize = 500;
/// Timeline reports retained.
const MAX_TIMELINE: usize = 500;
/// Progress lines retained from one timeline report.
const MAX_TIMELINE_SUMMARY_LINES: usize = 200;
/// Goals retained.
const MAX_GOALS: usize = 50;
/// Subagents retained.
const MAX_SUBAGENTS: usize = 200;
/// Team tasks retained.
const MAX_TASKS: usize = 500;
/// Background jobs retained.
const MAX_JOBS: usize = 500;
/// Longest tool summary kept, in characters.
const MAX_SUMMARY_CHARS: usize = 120;
/// Longest tool result text kept for the Activity drill-down, in characters.
const MAX_TOOL_OUTPUT_CHARS: usize = 64_000;

/// Lifecycle state of a turn or step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    /// The turn or step started and has not recorded a terminal event.
    Running,
    /// The terminal event reported normal completion.
    Completed,
    /// The terminal event reported a provider or harness failure.
    Failed,
    /// The turn was interrupted before completion.
    Interrupted,
}

/// Provider token accounting for one assistant message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageRecord {
    /// Uncached input tokens.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Cache-read tokens, reported separately from uncached input.
    pub cache_read: u64,
    /// Provider total when reported, otherwise input plus output.
    pub total: u64,
}

/// One model-requested tool invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRecord {
    /// Provider call id, used to correlate the result.
    pub call_id: String,
    /// Tool name as recorded on the call.
    pub name: String,
    /// First line of the call arguments, whitespace-collapsed and clipped to 120 characters.
    pub summary: String,
    /// Event time of the call, in Unix epoch milliseconds.
    pub started_ms: u64,
    /// Event time of the result, or `None` while the call is running.
    pub finished_ms: Option<u64>,
    /// Whether the call returned without an error member; `false` until a result arrives.
    pub ok: bool,
    /// Text blocks of the result message, clipped; empty until a result arrives.
    pub output: String,
}

/// One turn step and everything recorded inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRecord {
    /// Turn number containing this step.
    pub turn: u64,
    /// Step number inside the turn.
    pub step: u64,
    /// Event time of `step/start`, in Unix epoch milliseconds.
    pub started_ms: u64,
    /// Event time of `step/end`, or `None` while running.
    pub finished_ms: Option<u64>,
    /// Lifecycle state, completed once `step/end` arrives.
    pub status: StepStatus,
    /// Usage of the step's assistant message; replaced rather than accumulated.
    pub usage: UsageRecord,
    /// Tool invocations of this step in call order.
    pub tools: Vec<ToolRecord>,
}

/// One user turn with its steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnRecord {
    /// Turn number as recorded by the harness.
    pub turn: u64,
    /// Event time of `turn/start`, in Unix epoch milliseconds.
    pub started_ms: u64,
    /// Event time of `turn/end`, or `None` while running.
    pub finished_ms: Option<u64>,
    /// Lifecycle state derived from `turn/end`.
    pub status: StepStatus,
    /// Steps of this turn in arrival order.
    pub steps: Vec<StepRecord>,
}

/// One timeline report emitted by the timeline plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineEntry {
    /// Report id; later reports with the same id replace the entry in place.
    pub id: String,
    /// Report nesting level.
    pub level: u32,
    /// Covered interval start, in Unix epoch milliseconds.
    pub start_ms: u64,
    /// Covered interval end, in Unix epoch milliseconds.
    pub end_ms: u64,
    /// Number of tools the report covered.
    pub tools: u32,
    /// Progress lines from the report summary.
    pub summary: Vec<String>,
}

/// The current session goal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoalRecord {
    /// Goal id; revisions of the same id replace the record.
    pub id: String,
    /// Human-requested objective.
    pub objective: String,
    /// Durable lifecycle phase (`active`, `paused`, `blocked`, `complete`).
    pub phase: String,
    /// CAS revision from the goal snapshot; zero when the event carried none.
    pub revision: u64,
    /// Blocker explanation (`code: message`), present exactly while blocked.
    pub blocked_reason: Option<String>,
}

/// One direct child agent found in the parent catalog.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubagentRecord {
    /// Child session id.
    pub id: String,
    /// Durable creation label; later catalog revisions may extend it.
    pub label: String,
    /// Agent name; absent on catalogs older than version 3.
    pub name: String,
    /// Child creation time, in Unix epoch milliseconds.
    pub created_ms: u64,
}

/// One shared Team task snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskRecord {
    /// Task id.
    pub id: String,
    /// Task subject.
    pub subject: String,
    /// Task status (`pending`, `in_progress`, `completed`).
    pub status: String,
    /// Assigned owner, when the snapshot records one.
    pub owner: Option<String>,
    /// Snapshot revision; lower revisions never replace a newer record.
    pub revision: u64,
    /// Task description text.
    pub description: String,
    /// Immutable agent path captured at assignment, when recorded.
    pub owner_name: Option<String>,
    /// Blocker task ids from the snapshot.
    pub blocked_by: Vec<String>,
    /// Whether pending with every blocker completed (or no blockers).
    pub ready: bool,
}

/// One background job registration and its settlement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobRecord {
    /// Unique execution id.
    pub id: String,
    /// Producer kind (`bash`, `subagent`, `workflow`, ...).
    pub kind: String,
    /// Producer-supplied label.
    pub label: String,
    /// Registration time, in Unix epoch milliseconds.
    pub started_ms: u64,
    /// Settlement time, or `None` while running.
    pub finished_ms: Option<u64>,
    /// Whether settlement reported `completed`; `false` until settled.
    pub ok: bool,
    /// Terminal reason recorded at settlement.
    pub detail: String,
    /// Settlement status (`completed`, `killed`, `failed`); empty while running.
    pub status: String,
    /// Process exit code, when the producer reported one.
    pub exit_code: Option<i64>,
    /// Producer live progress line while running; empty in the session-log fold, which records none.
    pub progress: String,
    /// Retained output bytes reported by the live roster; zero in the session-log fold.
    pub output_total: u64,
}

/// Everything derived from the events of one Session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trajectory {
    /// Turns in arrival order.
    pub turns: Vec<TurnRecord>,
    /// Timeline reports in arrival order.
    pub timeline: Vec<TimelineEntry>,
    /// Goals by id.
    pub goals: Vec<GoalRecord>,
    /// Direct child agents by id.
    pub subagents: Vec<SubagentRecord>,
    /// Shared Team tasks by id.
    pub tasks: Vec<TaskRecord>,
    /// Background jobs by id.
    pub jobs: Vec<JobRecord>,
}

/// Read an unsigned integer field; floats, negatives, and strings are ignored.
fn number(data: &Value, key: &str) -> Option<u64> {
    data.get(key).and_then(Value::as_u64)
}

/// Blocker explanation from a goal snapshot, formatted as code-colon-message.
fn blocked_reason(goal: &Value) -> Option<String> {
    let reason = goal.get("blockedReason")?;
    let message = text_at(reason, "message")?;
    match text_at(reason, "code") {
        Some(code) if !code.is_empty() => Some(format!("{code}: {message}")),
        _ => Some(message.to_string()),
    }
}

/// Blocker ids from a task snapshot, when the field is an array.
fn task_blockers(task: &Value) -> Option<Vec<String>> {
    let blockers = task.get("blockedBy")?.as_array()?;
    Some(
        blockers
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    )
}

/// Read a string field, or the empty string when absent.
fn text<'a>(data: &'a Value, key: &str) -> &'a str {
    text_at(data, key).unwrap_or_default()
}

fn text_at<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data.get(key).and_then(Value::as_str)
}

/// Read a non-empty string field.
fn non_empty<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    text_at(data, key).filter(|value| !value.is_empty())
}

fn to_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Usage from one assistant message; provider totals are trusted over derived sums.
fn parse_usage(usage: &Value) -> UsageRecord {
    let input = number(usage, "inputTokens").unwrap_or(0);
    let output = number(usage, "outputTokens").unwrap_or(0);
    UsageRecord {
        input,
        output,
        cache_read: number(usage, "cacheReadTokens").unwrap_or(0),
        total: number(usage, "totalTokens").unwrap_or(input + output),
    }
}

/// Result call id, from `message.toolCallId` or the tool message source.
fn tool_call_id(data: &Value) -> Option<&str> {
    let message = data.get("message")?;
    message
        .get("toolCallId")
        .and_then(Value::as_str)
        .or_else(|| {
            message
                .get("source")
                .and_then(|source| source.get("callId"))
                .and_then(Value::as_str)
        })
        .filter(|id| !id.is_empty())
}

/// Text of a result message's content blocks, joined by newlines.
fn result_text(data: &Value) -> String {
    let blocks = data
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_array);
    let Some(blocks) = blocks else {
        return String::new();
    };
    let mut text = String::new();
    for block in blocks {
        if block.get("type").and_then(Value::as_str) == Some("text")
            && let Some(chunk) = block.get("text").and_then(Value::as_str)
        {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(chunk);
        }
    }
    text
}

fn message_is_error(data: &Value) -> bool {
    data.get("message")
        .and_then(|message| message.get("isError"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// First line of the call arguments, whitespace-collapsed and clipped.
fn summarize_arguments(arguments: Option<&Value>) -> String {
    let raw = match arguments {
        Some(Value::String(text)) => text.as_str(),
        Some(Value::Null) | None => return String::new(),
        Some(value) => &value.to_string(),
    };
    let first_line = raw.split('\n').next().unwrap_or_default();
    let collapsed = first_line.split_whitespace().collect::<Vec<_>>().join(" ");
    clip(&collapsed, MAX_SUMMARY_CHARS)
}

/// Clip `text` to `max` characters, marking a cut with an ellipsis.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

/// Task owner from the snapshot's owner field, falling back to the v4 name and id fields.
fn task_owner(task: &Value) -> Option<String> {
    match task.get("owner") {
        Some(Value::String(owner)) if !owner.is_empty() => return Some(owner.clone()),
        Some(Value::String(_)) | Some(Value::Null) => return None,
        _ => {}
    }
    for key in ["ownerName", "ownerId"] {
        if let Some(owner) = non_empty(task, key) {
            return Some(owner.to_string());
        }
    }
    None
}

/// Drop the oldest records so `items` holds at most `max` entries.
fn cap<T>(items: &mut Vec<T>, max: usize) {
    if items.len() > max {
        items.drain(..items.len() - max);
    }
}

mod aggregate;
mod stats;

#[cfg(test)]
mod tests;

pub use self::stats::*;
