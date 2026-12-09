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

impl Trajectory {
    /// Apply one session event: `kind` its type, `time` its Unix epoch milliseconds, `data` its
    /// payload. Unknown kinds, unreadable numbers, and payloads missing required fields are
    /// ignored, leaving the model unchanged.
    pub fn push(&mut self, kind: &str, time: u64, data: &Value) {
        match kind {
            "turn/start" => self.push_turn_start(time, data),
            "turn/end" => self.push_turn_end(time, data),
            "step/start" => self.push_step_start(time, data),
            "step/end" => self.push_step_end(time, data),
            "assistant/message" => self.apply_usage(data),
            "tool/call" => self.push_tool_call(time, data),
            "tool/result" => self.apply_tool_result(time, data),
            "job/registered" => self.push_job_registered(time, data),
            "job/settled" => self.push_job_settled(time, data),
            "subagent/catalog" => self.push_subagent(time, data),
            "team/task" => self.push_task(data),
            "goal/change" => self.push_goal_change(data),
            "plugin:timeline/report" => self.push_timeline(time, data),
            _ => {}
        }
    }

    /// Whether no turn, timeline report, goal, subagent, Team task, or job was recorded.
    #[allow(dead_code)] // Public model API; no call site yet.
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
            && self.timeline.is_empty()
            && self.goals.is_empty()
            && self.subagents.is_empty()
            && self.tasks.is_empty()
            && self.jobs.is_empty()
    }

    /// Aggregate the recorded turns into per-turn and session-wide statistics.
    ///
    /// Wall time uses `finished_ms - started_ms` when both ends exist, otherwise zero. Tool
    /// time sums settled tool durations; running tools contribute zero.
    pub fn statistics(&self) -> Statistics {
        let mut statistics = Statistics::default();
        for turn in &self.turns {
            let mut stats = TurnStats {
                turn: turn.turn,
                wall_ms: turn
                    .finished_ms
                    .map_or(0, |end| end.saturating_sub(turn.started_ms)),
                ..TurnStats::default()
            };
            for step in &turn.steps {
                stats.steps += 1;
                stats.input += step.usage.input;
                stats.output += step.usage.output;
                stats.cache_read += step.usage.cache_read;
                for tool in &step.tools {
                    stats.tools += 1;
                    stats.tool_ms += tool
                        .finished_ms
                        .map_or(0, |end| end.saturating_sub(tool.started_ms));
                }
            }
            statistics.steps += stats.steps;
            statistics.tools += stats.tools;
            statistics.input += stats.input;
            statistics.output += stats.output;
            statistics.cache_read += stats.cache_read;
            statistics.wall_ms += stats.wall_ms;
            statistics.tool_ms += stats.tool_ms;
            statistics.turns.push(stats);
        }
        statistics
    }

    fn turn_pos(&self, turn: u64) -> Option<usize> {
        self.turns.iter().position(|record| record.turn == turn)
    }

    /// Find a turn, appending it when the turn/start event was never recorded.
    fn ensure_turn(&mut self, turn: u64, time: u64) -> usize {
        if let Some(pos) = self.turn_pos(turn) {
            return pos;
        }
        self.turns.push(TurnRecord {
            turn,
            started_ms: time,
            finished_ms: None,
            status: StepStatus::Running,
            steps: Vec::new(),
        });
        cap(&mut self.turns, MAX_TURNS);
        self.turns.len() - 1
    }

    fn push_turn_start(&mut self, time: u64, data: &Value) {
        let Some(turn) = number(data, "turn") else {
            return;
        };
        self.ensure_turn(turn, time);
    }

    fn push_turn_end(&mut self, time: u64, data: &Value) {
        let Some(turn) = number(data, "turn") else {
            return;
        };
        let Some(pos) = self.turn_pos(turn) else {
            return;
        };
        let kind = data
            .get("reason")
            .and_then(|reason| reason.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("completed");
        let status = match kind {
            "completed" => StepStatus::Completed,
            "interrupted" => StepStatus::Interrupted,
            _ => StepStatus::Failed,
        };
        let record = &mut self.turns[pos];
        record.finished_ms = Some(time);
        record.status = status;
    }

    fn push_step_start(&mut self, time: u64, data: &Value) {
        let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) else {
            return;
        };
        let turn_pos = self.ensure_turn(turn, time);
        let record = &mut self.turns[turn_pos];
        if record.steps.iter().any(|existing| existing.step == step) {
            return;
        }
        record.steps.push(StepRecord {
            turn,
            step,
            started_ms: time,
            finished_ms: None,
            status: StepStatus::Running,
            usage: UsageRecord::default(),
            tools: Vec::new(),
        });
        cap(&mut record.steps, MAX_STEPS);
    }

    fn push_step_end(&mut self, time: u64, data: &Value) {
        let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) else {
            return;
        };
        let Some(turn_pos) = self.turn_pos(turn) else {
            return;
        };
        let Some(step_pos) = self.turns[turn_pos].step_pos(step) else {
            return;
        };
        let record = &mut self.turns[turn_pos].steps[step_pos];
        record.finished_ms.get_or_insert(time);
        record.status = StepStatus::Completed;
    }

    /// Replace the step usage named by an assistant message.
    fn apply_usage(&mut self, data: &Value) {
        let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) else {
            return;
        };
        let Some(usage) = data.get("usage").filter(|usage| usage.is_object()) else {
            return;
        };
        let Some(turn_pos) = self.turn_pos(turn) else {
            return;
        };
        let Some(step_pos) = self.turns[turn_pos].step_pos(step) else {
            return;
        };
        self.turns[turn_pos].steps[step_pos].usage = parse_usage(usage);
    }

    fn push_tool_call(&mut self, time: u64, data: &Value) {
        let Some(call_id) = non_empty(data, "callId") else {
            return;
        };
        let Some((turn_pos, step_pos)) = self.resolve_step(data) else {
            return;
        };
        let step = &mut self.turns[turn_pos].steps[step_pos];
        if step.tools.iter().any(|tool| tool.call_id == call_id) {
            return;
        }
        step.tools.push(ToolRecord {
            call_id: call_id.to_string(),
            name: text(data, "name").to_string(),
            summary: summarize_arguments(data.get("arguments")),
            started_ms: time,
            finished_ms: None,
            ok: false,
        });
        cap(&mut step.tools, MAX_TOOLS);
    }

    fn apply_tool_result(&mut self, time: u64, data: &Value) {
        let Some(call_id) = tool_call_id(data) else {
            return;
        };
        let failed = data.get("error").is_some() || message_is_error(data);
        let preferred = self.resolve_step(data);
        let Some(tool) = self.tool_mut(call_id, preferred) else {
            return;
        };
        tool.finished_ms = Some(time);
        tool.ok = !failed;
    }

    /// Resolve the step a tool event targets, falling back to the newest running step.
    fn resolve_step(&self, data: &Value) -> Option<(usize, usize)> {
        if let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) {
            if let Some(turn_pos) = self.turn_pos(turn) {
                if let Some(step_pos) = self.turns[turn_pos].step_pos(step) {
                    return Some((turn_pos, step_pos));
                }
            }
        }
        for (turn_pos, turn) in self.turns.iter().enumerate().rev() {
            if turn.status != StepStatus::Running {
                continue;
            }
            if let Some((step_pos, _)) = turn
                .steps
                .iter()
                .enumerate()
                .rev()
                .find(|(_, step)| step.status == StepStatus::Running)
            {
                return Some((turn_pos, step_pos));
            }
        }
        None
    }

    /// Find a tool by call id, preferring the step the event names.
    fn tool_mut(
        &mut self,
        call_id: &str,
        preferred: Option<(usize, usize)>,
    ) -> Option<&mut ToolRecord> {
        let holds_tool = |turn_pos: usize, step_pos: usize| {
            self.turns
                .get(turn_pos)
                .and_then(|turn| turn.steps.get(step_pos))
                .is_some_and(|step| step.tools.iter().any(|tool| tool.call_id == call_id))
        };
        let position = preferred.filter(|&(turn_pos, step_pos)| holds_tool(turn_pos, step_pos));
        let position = position.or_else(|| {
            self.turns.iter().enumerate().find_map(|(turn_pos, turn)| {
                turn.steps.iter().enumerate().find_map(|(step_pos, step)| {
                    step.tools
                        .iter()
                        .any(|tool| tool.call_id == call_id)
                        .then_some((turn_pos, step_pos))
                })
            })
        });
        let (turn_pos, step_pos) = position?;
        self.turns[turn_pos].steps[step_pos]
            .tools
            .iter_mut()
            .find(|tool| tool.call_id == call_id)
    }

    fn push_job_registered(&mut self, time: u64, data: &Value) {
        self.upsert_job(time, data, None);
    }

    fn push_job_settled(&mut self, time: u64, data: &Value) {
        let finished_ms = number(data, "finishedAt").unwrap_or(time);
        self.upsert_job(time, data, Some(finished_ms));
    }

    /// Merge a job registration or settlement; `finished_ms` is `None` until settled.
    fn upsert_job(&mut self, time: u64, data: &Value, finished_ms: Option<u64>) {
        let Some(id) = non_empty(data, "jobId") else {
            return;
        };
        let kind = text(data, "kind");
        let label = text(data, "label");
        let started_ms = number(data, "startedAt").unwrap_or(time);
        let detail = text(data, "detail");
        let ok = finished_ms.is_some() && text(data, "status") == "completed";
        if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
            if !kind.is_empty() {
                job.kind = kind.to_string();
            }
            if !label.is_empty() {
                job.label = label.to_string();
            }
            if job.started_ms == 0 {
                job.started_ms = started_ms;
            }
            if let Some(finished_ms) = finished_ms {
                job.finished_ms = Some(finished_ms);
                job.ok = ok;
                job.detail = detail.to_string();
            }
            return;
        }
        self.jobs.push(JobRecord {
            id: id.to_string(),
            kind: kind.to_string(),
            label: label.to_string(),
            started_ms,
            finished_ms,
            ok,
            detail: detail.to_string(),
        });
        cap(&mut self.jobs, MAX_JOBS);
    }

    fn push_subagent(&mut self, time: u64, data: &Value) {
        let Some(id) = non_empty(data, "childId") else {
            return;
        };
        let label = text(data, "label");
        let name = text(data, "name");
        let created_ms = number(data, "childCreatedAt").unwrap_or(time);
        if let Some(record) = self.subagents.iter_mut().find(|record| record.id == id) {
            if !label.is_empty() {
                record.label = label.to_string();
            }
            if !name.is_empty() {
                record.name = name.to_string();
            }
            if created_ms > 0 {
                record.created_ms = created_ms;
            }
            return;
        }
        self.subagents.push(SubagentRecord {
            id: id.to_string(),
            label: label.to_string(),
            name: name.to_string(),
            created_ms,
        });
        cap(&mut self.subagents, MAX_SUBAGENTS);
    }

    fn push_task(&mut self, data: &Value) {
        let Some(task) = data.get("task").filter(|task| task.is_object()) else {
            return;
        };
        let Some(id) = non_empty(task, "id") else {
            return;
        };
        let revision = number(task, "revision").unwrap_or(0);
        if let Some(record) = self.tasks.iter_mut().find(|record| record.id == id) {
            if revision < record.revision {
                return;
            }
            record.revision = revision;
            if let Some(subject) = text_at(task, "subject") {
                record.subject = subject.to_string();
            }
            if let Some(status) = text_at(task, "status") {
                record.status = status.to_string();
            }
            record.owner = task_owner(task);
            return;
        }
        self.tasks.push(TaskRecord {
            id: id.to_string(),
            subject: text(task, "subject").to_string(),
            status: text(task, "status").to_string(),
            owner: task_owner(task),
            revision,
        });
        cap(&mut self.tasks, MAX_TASKS);
    }

    fn push_goal_change(&mut self, data: &Value) {
        let operation = text(data, "operation");
        if operation == "delete" || operation == "clear" {
            let target = data.get("goal").or_else(|| data.get("cleared"));
            if let Some(id) = target.and_then(|value| value.get("id")).and_then(Value::as_str) {
                self.goals.retain(|goal| goal.id != id);
            }
            return;
        }
        let Some(goal) = data.get("goal").filter(|goal| goal.is_object()) else {
            return;
        };
        let Some(id) = non_empty(goal, "id") else {
            return;
        };
        if let Some(record) = self.goals.iter_mut().find(|record| record.id == id) {
            if let Some(objective) = text_at(goal, "objective") {
                record.objective = objective.to_string();
            }
            if let Some(phase) = text_at(goal, "phase") {
                record.phase = phase.to_string();
            }
            return;
        }
        self.goals.push(GoalRecord {
            id: id.to_string(),
            objective: text(goal, "objective").to_string(),
            phase: text(goal, "phase").to_string(),
        });
        cap(&mut self.goals, MAX_GOALS);
    }

    fn push_timeline(&mut self, time: u64, data: &Value) {
        let Some(report) = data.get("report").filter(|report| report.is_object()) else {
            return;
        };
        let Some(id) = non_empty(report, "id") else {
            return;
        };
        let summary = report
            .get("summary")
            .and_then(|summary| summary.get("progress"))
            .and_then(Value::as_array)
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(Value::as_str)
                    .take(MAX_TIMELINE_SUMMARY_LINES)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let start_ms = number(report, "start").unwrap_or(time);
        let entry = TimelineEntry {
            id: id.to_string(),
            level: to_u32(number(report, "level").unwrap_or(0)),
            start_ms,
            end_ms: number(report, "end").unwrap_or(start_ms),
            tools: to_u32(number(report, "toolCount").unwrap_or(0)),
            summary,
        };
        match self.timeline.iter_mut().find(|entry| entry.id == id) {
            Some(existing) => *existing = entry,
            None => {
                self.timeline.push(entry);
                cap(&mut self.timeline, MAX_TIMELINE);
            }
        }
    }
}

impl TurnRecord {
    fn step_pos(&self, step: u64) -> Option<usize> {
        self.steps.iter().position(|record| record.step == step)
    }
}

/// Per-turn aggregates for the statistics view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnStats {
    /// Turn number.
    pub turn: u64,
    /// Steps recorded in the turn.
    pub steps: u32,
    /// Tools recorded across the turn's steps.
    pub tools: u32,
    /// Uncached input tokens over the turn.
    pub input: u64,
    /// Output tokens over the turn.
    pub output: u64,
    /// Cache-read tokens over the turn.
    pub cache_read: u64,
    /// Turn wall time, in milliseconds.
    pub wall_ms: u64,
    /// Summed settled tool durations, in milliseconds.
    pub tool_ms: u64,
}

/// Session-wide aggregates for the statistics view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// One aggregate per recorded turn, in turn order.
    pub turns: Vec<TurnStats>,
    /// Steps across every turn.
    pub steps: u32,
    /// Tools across every turn.
    pub tools: u32,
    /// Uncached input tokens across the Session.
    pub input: u64,
    /// Output tokens across the Session.
    pub output: u64,
    /// Cache-read tokens across the Session.
    pub cache_read: u64,
    /// Summed turn wall time, in milliseconds.
    pub wall_ms: u64,
    /// Summed settled tool durations, in milliseconds.
    pub tool_ms: u64,
}

/// Read an unsigned integer field; floats, negatives, and strings are ignored.
fn number(data: &Value, key: &str) -> Option<u64> {
    data.get(key).and_then(Value::as_u64)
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

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    /// A completed turn with two steps: a successful tool and a failed one, plus usage.
    fn completed_turn() -> Trajectory {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 1_000, &json!({"turn": 1}));
        trajectory.push("step/start", 1_100, &json!({"turn": 1, "step": 1}));
        trajectory.push(
            "tool/call",
            1_200,
            &json!({
                "turn": 1,
                "step": 1,
                "callId": "call_a",
                "name": "bash",
                "arguments": "{\"command\":\"ls -la\"}",
            }),
        );
        trajectory.push(
            "assistant/message",
            1_250,
            &json!({
                "turn": 1,
                "step": 1,
                "usage": {"inputTokens": 100, "outputTokens": 20, "totalTokens": 180, "cacheReadTokens": 60},
                "message": {"role": "assistant", "content": "ok"},
            }),
        );
        trajectory.push(
            "tool/result",
            1_300,
            &json!({
                "turn": 1,
                "step": 1,
                "message": {"role": "tool", "toolCallId": "call_a", "isError": false},
            }),
        );
        trajectory.push("step/end", 1_400, &json!({"turn": 1, "step": 1}));
        trajectory.push("step/start", 1_500, &json!({"turn": 1, "step": 2}));
        trajectory.push(
            "tool/call",
            1_600,
            &json!({
                "turn": 1,
                "step": 2,
                "callId": "call_b",
                "name": "read",
                "arguments": "{\"path\":\"Cargo.toml\"}",
            }),
        );
        trajectory.push(
            "tool/result",
            1_700,
            &json!({
                "turn": 1,
                "step": 2,
                "message": {"role": "tool", "toolCallId": "call_b", "isError": true},
                "error": {"name": "ToolError", "code": "READ_FAILED"},
            }),
        );
        trajectory.push(
            "assistant/message",
            1_750,
            &json!({
                "turn": 1,
                "step": 2,
                "usage": {"inputTokens": 50, "outputTokens": 10},
                "message": {"role": "assistant", "content": "failed"},
            }),
        );
        trajectory.push("step/end", 1_800, &json!({"turn": 1, "step": 2}));
        trajectory.push("turn/end", 2_000, &json!({"turn": 1, "reason": {"kind": "completed"}}));
        trajectory
    }

    fn report(
        id: &str,
        level: u64,
        start: u64,
        end: u64,
        tools: u64,
        progress: &[&str],
    ) -> Value {
        json!({
            "version": 1,
            "sessionId": "session-x",
            "report": {
                "id": id,
                "level": level,
                "start": start,
                "end": end,
                "policy": "[900000,4,4]",
                "children": [],
                "source": "model",
                "toolCount": tools,
                "covered": tools,
                "contextSeq": 1,
                "workMs": end - start,
                "ranges": [[start, end]],
                "summary": {"progress": progress},
            },
        })
    }

    #[test]
    fn turn_steps_tools_and_usage_aggregate() {
        let trajectory = completed_turn();
        assert_eq!(trajectory.turns.len(), 1);
        let turn = &trajectory.turns[0];
        assert_eq!(turn.status, StepStatus::Completed);
        assert_eq!(turn.finished_ms, Some(2_000));
        assert_eq!(turn.steps.len(), 2);

        let first = &turn.steps[0];
        assert_eq!(first.turn, 1);
        assert_eq!(first.step, 1);
        assert_eq!(first.status, StepStatus::Completed);
        assert_eq!(first.finished_ms, Some(1_400));
        assert_eq!(
            first.usage,
            UsageRecord {
                input: 100,
                output: 20,
                cache_read: 60,
                total: 180,
            }
        );
        assert_eq!(first.tools.len(), 1);
        let tool = &first.tools[0];
        assert_eq!(tool.call_id, "call_a");
        assert_eq!(tool.name, "bash");
        assert_eq!(tool.summary, "{\"command\":\"ls -la\"}");
        assert_eq!(tool.started_ms, 1_200);
        assert_eq!(tool.finished_ms, Some(1_300));
        assert!(tool.ok);

        let second = &turn.steps[1];
        assert_eq!(
            second.usage,
            UsageRecord {
                input: 50,
                output: 10,
                cache_read: 0,
                total: 60,
            }
        );
        assert_eq!(second.tools[0].finished_ms, Some(1_700));
        assert!(!second.tools[0].ok);

        let statistics = trajectory.statistics();
        assert_eq!(statistics.steps, 2);
        assert_eq!(statistics.tools, 2);
        assert_eq!(statistics.input, 150);
        assert_eq!(statistics.output, 30);
        assert_eq!(statistics.cache_read, 60);
        assert_eq!(statistics.wall_ms, 1_000);
        assert_eq!(statistics.tool_ms, 200);
        assert_eq!(
            statistics.turns,
            vec![TurnStats {
                turn: 1,
                steps: 2,
                tools: 2,
                input: 150,
                output: 30,
                cache_read: 60,
                wall_ms: 1_000,
                tool_ms: 200,
            }]
        );
    }

    #[test]
    fn turn_end_marks_failure_without_touching_steps() {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 10, &json!({"turn": 1}));
        trajectory.push("step/start", 20, &json!({"turn": 1, "step": 1}));
        trajectory.push(
            "turn/end",
            30,
            &json!({"turn": 1, "reason": {"kind": "interrupted"}}),
        );
        assert_eq!(trajectory.turns[0].status, StepStatus::Interrupted);
        assert_eq!(trajectory.turns[0].steps[0].status, StepStatus::Running);
        assert_eq!(trajectory.turns[0].steps[0].finished_ms, None);

        trajectory.push("turn/start", 40, &json!({"turn": 2}));
        trajectory.push(
            "turn/end",
            50,
            &json!({"turn": 2, "reason": {"kind": "max-tokens"}}),
        );
        assert_eq!(trajectory.turns[1].status, StepStatus::Failed);
    }

    #[test]
    fn usage_replaces_and_falls_back_to_input_plus_output() {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 1, &json!({"turn": 1}));
        trajectory.push("step/start", 2, &json!({"turn": 1, "step": 1}));
        trajectory.push(
            "assistant/message",
            3,
            &json!({"turn": 1, "step": 1, "usage": {"inputTokens": 10, "outputTokens": 5}}),
        );
        assert_eq!(
            trajectory.turns[0].steps[0].usage,
            UsageRecord {
                input: 10,
                output: 5,
                cache_read: 0,
                total: 15,
            }
        );
        trajectory.push(
            "assistant/message",
            4,
            &json!({
                "turn": 1,
                "step": 1,
                "usage": {"inputTokens": 1, "outputTokens": 2, "cacheReadTokens": 7, "totalTokens": 10},
            }),
        );
        assert_eq!(
            trajectory.turns[0].steps[0].usage,
            UsageRecord {
                input: 1,
                output: 2,
                cache_read: 7,
                total: 10,
            }
        );
    }

    #[test]
    fn tool_events_fall_back_to_newest_running_step_and_ignore_unmatched_results() {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 10, &json!({"turn": 1}));
        trajectory.push("step/start", 20, &json!({"turn": 1, "step": 1}));
        trajectory.push(
            "tool/call",
            30,
            &json!({"callId": "call_a", "name": "bash", "arguments": ""}),
        );
        trajectory.push(
            "tool/call",
            40,
            &json!({"turn": 9, "step": 9, "callId": "call_b", "name": "read", "arguments": "x"}),
        );
        assert_eq!(trajectory.turns[0].steps[0].tools.len(), 2);

        trajectory.push(
            "tool/result",
            50,
            &json!({"turn": 1, "step": 1, "message": {"role": "tool", "toolCallId": "call_z", "isError": false}}),
        );
        assert_eq!(trajectory.turns[0].steps[0].tools[0].finished_ms, None);

        trajectory.push(
            "tool/result",
            60,
            &json!({
                "turn": 1,
                "step": 1,
                "message": {"role": "tool", "source": {"kind": "tool", "callId": "call_a"}, "isError": true},
            }),
        );
        let correlated = &trajectory.turns[0].steps[0].tools[0];
        assert_eq!(correlated.finished_ms, Some(60));
        assert!(!correlated.ok);
        assert_eq!(trajectory.turns[0].steps[0].tools[1].finished_ms, None);

        trajectory.push("turn/end", 70, &json!({"turn": 1, "reason": {"kind": "completed"}}));
        trajectory.push(
            "tool/call",
            80,
            &json!({"turn": 4, "step": 4, "callId": "call_c", "name": "bash"}),
        );
        assert_eq!(trajectory.turns[0].steps[0].tools.len(), 2);
    }

    #[test]
    fn step_start_creates_the_missing_turn() {
        let mut trajectory = Trajectory::default();
        trajectory.push("step/start", 500, &json!({"turn": 3, "step": 1}));
        assert_eq!(trajectory.turns.len(), 1);
        assert_eq!(trajectory.turns[0].turn, 3);
        assert_eq!(trajectory.turns[0].started_ms, 500);
    }

    #[test]
    fn tool_summary_is_first_line_whitespace_collapsed_and_clipped() {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 0, &json!({"turn": 1}));
        trajectory.push("step/start", 0, &json!({"turn": 1, "step": 1}));
        trajectory.push(
            "tool/call",
            1,
            &json!({
                "turn": 1,
                "step": 1,
                "callId": "call-a",
                "name": "bash",
                "arguments": "  first\tline  \nsecond line",
            }),
        );
        trajectory.push(
            "tool/call",
            2,
            &json!({
                "turn": 1,
                "step": 1,
                "callId": "call-b",
                "name": "bash",
                "arguments": "x".repeat(130),
            }),
        );
        trajectory.push(
            "tool/call",
            3,
            &json!({
                "turn": 1,
                "step": 1,
                "callId": "call-c",
                "name": "bash",
                "arguments": {"command": "ls"},
            }),
        );
        let tools = &trajectory.turns[0].steps[0].tools;
        assert_eq!(tools[0].summary, "first line");
        assert_eq!(tools[1].summary.chars().count(), MAX_SUMMARY_CHARS);
        assert!(tools[1].summary.ends_with('…'));
        assert_eq!(tools[2].summary, "{\"command\":\"ls\"}");
    }

    #[test]
    fn timeline_goal_subagent_task_and_job_upserts() {
        let mut trajectory = Trajectory::default();

        trajectory.push(
            "plugin:timeline/report",
            5,
            &report("report-a", 1, 100, 900, 3, &["first"]),
        );
        trajectory.push(
            "plugin:timeline/report",
            6,
            &report("report-a", 2, 100, 950, 4, &["second"]),
        );
        trajectory.push("plugin:timeline/report", 7, &report("report-b", 0, 10, 20, 1, &[]));
        assert_eq!(trajectory.timeline.len(), 2);
        assert_eq!(trajectory.timeline[0].id, "report-a");
        assert_eq!(trajectory.timeline[0].level, 2);
        assert_eq!(trajectory.timeline[0].tools, 4);
        assert_eq!(trajectory.timeline[0].end_ms, 950);
        assert_eq!(trajectory.timeline[0].summary, vec!["second".to_string()]);
        assert_eq!(trajectory.timeline[1].id, "report-b");

        trajectory.push(
            "goal/change",
            10,
            &json!({"operation": "create", "goal": {"id": "g1", "objective": "one", "phase": "active", "revision": 1}}),
        );
        trajectory.push(
            "goal/change",
            11,
            &json!({"operation": "edit", "goal": {"id": "g1", "objective": "two", "phase": "paused", "revision": 2}}),
        );
        assert_eq!(
            trajectory.goals,
            vec![GoalRecord {
                id: "g1".to_string(),
                objective: "two".to_string(),
                phase: "paused".to_string(),
            }]
        );
        trajectory.push(
            "goal/change",
            12,
            &json!({"operation": "clear", "cleared": {"id": "g1", "revision": 2}}),
        );
        assert!(trajectory.goals.is_empty());
        trajectory.push(
            "goal/change",
            13,
            &json!({"operation": "create", "goal": {"id": "g2", "objective": "three", "phase": "active", "revision": 1}}),
        );
        trajectory.push(
            "goal/change",
            14,
            &json!({"operation": "delete", "goal": {"id": "g2"}}),
        );
        assert!(trajectory.goals.is_empty());

        trajectory.push(
            "subagent/catalog",
            20,
            &json!({"version": 1, "childId": "child-1", "childCreatedAt": 15, "mode": "one-shot", "label": "old"}),
        );
        trajectory.push(
            "subagent/catalog",
            21,
            &json!({"version": 3, "childId": "child-1", "childCreatedAt": 15, "mode": "continuable", "label": "new", "name": "rune-scout"}),
        );
        assert_eq!(
            trajectory.subagents,
            vec![SubagentRecord {
                id: "child-1".to_string(),
                label: "new".to_string(),
                name: "rune-scout".to_string(),
                created_ms: 15,
            }]
        );

        trajectory.push(
            "team/task",
            30,
            &json!({"version": 2, "teamId": "team", "task": {"id": "task-1", "revision": 1, "subject": "First", "status": "pending"}}),
        );
        trajectory.push(
            "team/task",
            31,
            &json!({"version": 2, "teamId": "team", "task": {"id": "task-1", "revision": 2, "subject": "Second", "status": "in_progress", "owner": "lead"}}),
        );
        assert_eq!(
            trajectory.tasks[0],
            TaskRecord {
                id: "task-1".to_string(),
                subject: "Second".to_string(),
                status: "in_progress".to_string(),
                owner: Some("lead".to_string()),
                revision: 2,
            }
        );
        trajectory.push(
            "team/task",
            32,
            &json!({"version": 2, "teamId": "team", "task": {"id": "task-1", "revision": 1, "subject": "Stale", "status": "pending"}}),
        );
        assert_eq!(trajectory.tasks[0].subject, "Second");
        assert_eq!(trajectory.tasks[0].revision, 2);
        trajectory.push(
            "team/task",
            33,
            &json!({"version": 2, "teamId": "team", "task": {"id": "task-2", "revision": 1, "subject": "Third", "status": "pending", "ownerId": "session-1", "ownerName": "rune-scout"}}),
        );
        assert_eq!(trajectory.tasks[1].owner.as_deref(), Some("rune-scout"));

        trajectory.push(
            "job/registered",
            40,
            &json!({"jobId": "job-1", "owner": "session", "kind": "bash", "label": "ls", "startedAt": 1_000, "toolCall": {"callId": "call_a", "rootCallId": "call_a"}}),
        );
        trajectory.push(
            "job/settled",
            41,
            &json!({"jobId": "job-1", "kind": "bash", "label": "ls", "startedAt": 1_000, "finishedAt": 1_800, "status": "completed", "detail": "exit code: 0"}),
        );
        assert_eq!(
            trajectory.jobs[0],
            JobRecord {
                id: "job-1".to_string(),
                kind: "bash".to_string(),
                label: "ls".to_string(),
                started_ms: 1_000,
                finished_ms: Some(1_800),
                ok: true,
                detail: "exit code: 0".to_string(),
            }
        );
        trajectory.push(
            "job/settled",
            42,
            &json!({"jobId": "job-2", "kind": "subagent", "label": "child", "startedAt": 2_000, "finishedAt": 2_500, "status": "failed", "detail": "boom"}),
        );
        assert_eq!(trajectory.jobs.len(), 2);
        assert_eq!(trajectory.jobs[1].finished_ms, Some(2_500));
        assert!(!trajectory.jobs[1].ok);
        assert_eq!(trajectory.jobs[1].detail, "boom");
    }

    #[test]
    fn malformed_payloads_and_unknown_kinds_are_ignored() {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 1, &json!({"turn": "one"}));
        trajectory.push("step/start", 1, &json!({"turn": 1}));
        trajectory.push("step/start", 1, &json!({"step": 1}));
        trajectory.push(
            "assistant/message",
            1,
            &json!({"turn": 1, "step": 1, "usage": "bad"}),
        );
        trajectory.push("tool/call", 1, &json!({"turn": 1, "step": 1, "name": "bash"}));
        trajectory.push("tool/result", 1, &json!({"turn": 1, "step": 1}));
        trajectory.push("job/registered", 1, &json!({"kind": "bash"}));
        trajectory.push("job/settled", 1, &json!({"status": "completed"}));
        trajectory.push("subagent/catalog", 1, &json!({"version": 3}));
        trajectory.push("team/task", 1, &json!({"task": {"subject": "no id"}}));
        trajectory.push(
            "goal/change",
            1,
            &json!({"operation": "create", "goal": {"objective": "no id"}}),
        );
        trajectory.push(
            "plugin:timeline/report",
            1,
            &json!({"report": {"level": 1}}),
        );
        trajectory.push(
            "plugin:timeline/tree",
            1,
            &json!({"report": {"id": "x"}}),
        );
        trajectory.push("unknown/kind", 1, &json!({"turn": 1}));
        trajectory.push("turn/start", 1, &Value::Null);
        assert!(trajectory.is_empty());
    }

    #[test]
    fn empty_trajectory_is_empty_with_default_statistics() {
        let trajectory = Trajectory::default();
        assert!(trajectory.is_empty());
        assert_eq!(trajectory.statistics(), Statistics::default());
    }

    #[test]
    fn collections_drop_oldest_beyond_their_cap() {
        let mut turns = Trajectory::default();
        for turn in 0..600 {
            turns.push("turn/start", turn, &json!({"turn": turn}));
        }
        assert_eq!(turns.turns.len(), MAX_TURNS);
        assert_eq!(turns.turns[0].turn, 100);
        assert_eq!(turns.turns[MAX_TURNS - 1].turn, 599);

        let mut steps = Trajectory::default();
        steps.push("turn/start", 0, &json!({"turn": 1}));
        for step in 0..600 {
            steps.push("step/start", step, &json!({"turn": 1, "step": step}));
        }
        assert_eq!(steps.turns[0].steps.len(), MAX_STEPS);
        assert_eq!(steps.turns[0].steps[0].step, 100);

        let mut tools = Trajectory::default();
        tools.push("turn/start", 0, &json!({"turn": 1}));
        tools.push("step/start", 0, &json!({"turn": 1, "step": 1}));
        for tool in 0..600 {
            tools.push(
                "tool/call",
                tool,
                &json!({"turn": 1, "step": 1, "callId": format!("call-{tool}"), "name": "bash", "arguments": ""}),
            );
        }
        assert_eq!(tools.turns[0].steps[0].tools.len(), MAX_TOOLS);
        assert_eq!(tools.turns[0].steps[0].tools[0].call_id, "call-100");

        let mut jobs = Trajectory::default();
        for job in 0..600 {
            jobs.push(
                "job/registered",
                job,
                &json!({"jobId": format!("job-{job}"), "kind": "bash", "label": job.to_string(), "startedAt": job}),
            );
        }
        assert_eq!(jobs.jobs.len(), MAX_JOBS);
        assert_eq!(jobs.jobs[0].id, "job-100");

        let mut timeline = Trajectory::default();
        for report_index in 0..510 {
            timeline.push(
                "plugin:timeline/report",
                report_index,
                &report(&format!("report-{report_index}"), 0, 0, 1, 0, &[]),
            );
        }
        assert_eq!(timeline.timeline.len(), MAX_TIMELINE);
        assert_eq!(timeline.timeline[0].id, "report-10");

        let mut goals = Trajectory::default();
        for goal in 0..60 {
            goals.push(
                "goal/change",
                goal,
                &json!({"operation": "create", "goal": {"id": format!("g-{goal}"), "objective": "o", "phase": "active", "revision": 1}}),
            );
        }
        assert_eq!(goals.goals.len(), MAX_GOALS);
        assert_eq!(goals.goals[0].id, "g-10");

        let mut subagents = Trajectory::default();
        for child in 0..210 {
            subagents.push(
                "subagent/catalog",
                child,
                &json!({"version": 3, "childId": format!("child-{child}"), "childCreatedAt": child, "mode": "continuable", "label": "l", "name": "n"}),
            );
        }
        assert_eq!(subagents.subagents.len(), MAX_SUBAGENTS);
        assert_eq!(subagents.subagents[0].id, "child-10");

        let mut tasks = Trajectory::default();
        for task in 0..510 {
            tasks.push(
                "team/task",
                task,
                &json!({"task": {"id": format!("task-{task}"), "revision": 1, "subject": "s", "status": "pending"}}),
            );
        }
        assert_eq!(tasks.tasks.len(), MAX_TASKS);
        assert_eq!(tasks.tasks[0].id, "task-10");
    }
}
