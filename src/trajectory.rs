use serde_json::Value;

const MAX_TURNS: usize = 500;
const MAX_STEPS: usize = 500;
const MAX_TOOLS: usize = 500;
const MAX_TIMELINE: usize = 500;
const MAX_TIMELINE_SUMMARY_LINES: usize = 200;
const MAX_GOALS: usize = 50;
const MAX_SUBAGENTS: usize = 200;
const MAX_TASKS: usize = 500;
const MAX_JOBS: usize = 500;
const MAX_SUMMARY_CHARS: usize = 120;
const MAX_TOOL_OUTPUT_CHARS: usize = 64_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepStatus {
    Running,
    Completed,
    Failed,
    Interrupted,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageRecord {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub total: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRecord {
    pub call_id: String,
    pub name: String,
    pub summary: String,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
    pub ok: bool,
    pub output: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRecord {
    pub turn: u64,
    pub step: u64,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
    pub status: StepStatus,
    pub usage: UsageRecord,
    pub tools: Vec<ToolRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnRecord {
    pub turn: u64,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
    pub status: StepStatus,
    pub steps: Vec<StepRecord>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimelineEntry {
    pub id: String,
    pub level: u32,
    pub start_ms: u64,
    pub end_ms: u64,
    pub tools: u32,
    pub summary: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoalRecord {
    pub id: String,
    pub objective: String,
    pub phase: String,
    pub revision: u64,
    pub blocked_reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubagentRecord {
    pub id: String,
    pub label: String,
    pub name: String,
    pub created_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskRecord {
    pub id: String,
    pub subject: String,
    pub status: String,
    pub owner: Option<String>,
    pub revision: u64,
    pub description: String,
    pub owner_name: Option<String>,
    pub blocked_by: Vec<String>,
    pub ready: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobRecord {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub started_ms: u64,
    pub finished_ms: Option<u64>,
    pub ok: bool,
    pub detail: String,
    pub status: String,
    pub exit_code: Option<i64>,
    pub progress: String,
    pub output_total: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trajectory {
    pub turns: Vec<TurnRecord>,
    pub timeline: Vec<TimelineEntry>,
    pub goals: Vec<GoalRecord>,
    pub subagents: Vec<SubagentRecord>,
    pub tasks: Vec<TaskRecord>,
    pub jobs: Vec<JobRecord>,
}

fn number(data: &Value, key: &str) -> Option<u64> {
    data.get(key).and_then(Value::as_u64)
}

fn blocked_reason(goal: &Value) -> Option<String> {
    let reason = goal.get("blockedReason")?;
    let message = text_at(reason, "message")?;
    match text_at(reason, "code") {
        Some(code) if !code.is_empty() => Some(format!("{code}: {message}")),
        _ => Some(message.to_string()),
    }
}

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

fn text<'a>(data: &'a Value, key: &str) -> &'a str {
    text_at(data, key).unwrap_or_default()
}

fn text_at<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data.get(key).and_then(Value::as_str)
}

fn non_empty<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    text_at(data, key).filter(|value| !value.is_empty())
}

fn to_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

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

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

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
