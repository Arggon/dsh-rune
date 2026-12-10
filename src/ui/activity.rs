//! Activity: turns, steps, tool calls, per-turn statistics, and the step drill-down.
//!
//! The drill-down shows one step's tool calls and results plus the raw
//! session-log events whose time falls inside the step window. Log entries
//! carry no turn or step tag, so the time window is the covering rule.
//! Events inside no step window are listed in the overview's outside-steps
//! section, so every session-log event stays reachable.

use rune::{Cursor, El, ScrollSpec, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{ActivityDrillDown, App};
use crate::model::session::LogEntry;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::trajectory::{Statistics, StepRecord, StepStatus, ToolRecord, Trajectory, TurnRecord};

pub fn view(app: &App, t: &Theme) -> El {
    match app.activity_drill_down {
        ActivityDrillDown::Overview => overview(app, t),
        ActivityDrillDown::Step { turn, step } => drill_down(app, t, turn, step),
    }
}

fn overview(app: &App, t: &Theme) -> El {
    let trajectory = &app.session.trajectory;
    if trajectory.turns.is_empty()
        && events_outside_steps(trajectory, &app.session.log, "").is_empty()
    {
        return crate::ui::panel::empty(
            t,
            &icons::TERMINAL,
            crate::t!("activity.no_activity_title"),
            crate::t!("activity.no_activity_body"),
            Vec::new(),
        );
    }
    let mut body = col()
        .w_full()
        .max_w(900.0)
        .self_center()
        .padding(24.0)
        .gap(14.0);
    if !trajectory.turns.is_empty() {
        let stats = trajectory.statistics();
        body = body.child(summary(t, &stats));
        body = body.child(table(t, &stats, app.inspector_open));
        for turn in trajectory.turns.iter().rev() {
            body = body.child(turn_card(t, turn));
        }
    }
    body = outside_steps_section(app, t, body);
    col()
        .key("activity-body")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(body)
}

pub(crate) fn find_step(
    trajectory: &Trajectory,
    turn: u64,
    step: u64,
) -> Option<&StepRecord> {
    trajectory
        .turns
        .iter()
        .find(|record| record.turn == turn)?
        .steps
        .iter()
        .find(|record| record.step == step)
}

/// Raw log events covering one step, newest first, capped at 300 rows.
///
/// An event covers the step when its time lies between the step start and
/// end, inclusive. A running step has no end, so later events count. The
/// query filters kind and summary, case-insensitively.
pub(crate) fn events_for_step<'a>(
    log: &'a [LogEntry],
    step: &StepRecord,
    query: &str,
) -> Vec<&'a LogEntry> {
    let end = step.finished_ms.unwrap_or(u64::MAX);
    let query = query.trim().to_lowercase();
    log.iter()
        .filter(|entry| entry.time >= step.started_ms && entry.time <= end)
        .filter(|entry| matches_log_query(entry, &query))
        .rev()
        .take(300)
        .collect()
}

/// Raw log events inside no step window, newest first, capped the same way.
///
/// These are the events before the first step, between steps, and after the
/// last step. The overview lists them so no session-log event is unreachable.
/// The query filters kind and summary, case-insensitively, as everywhere.
pub(crate) fn events_outside_steps<'a>(
    trajectory: &Trajectory,
    log: &'a [LogEntry],
    query: &str,
) -> Vec<&'a LogEntry> {
    let query = query.trim().to_lowercase();
    log.iter()
        .filter(|entry| {
            !trajectory
                .turns
                .iter()
                .flat_map(|turn| &turn.steps)
                .any(|step| {
                    entry.time >= step.started_ms
                        && entry.time <= step.finished_ms.unwrap_or(u64::MAX)
                })
        })
        .filter(|entry| matches_log_query(entry, &query))
        .rev()
        .take(300)
        .collect()
}

fn matches_log_query(entry: &LogEntry, query: &str) -> bool {
    query.is_empty()
        || entry.kind.to_lowercase().contains(query)
        || entry.summary.to_lowercase().contains(query)
}

fn drill_down(app: &App, t: &Theme, turn: u64, step_no: u64) -> El {
    let back = crate::ui::panel::action(
        t,
        &icons::ARROW_LEFT,
        crate::t!("activity.back"),
        |app: &mut App| app.set_activity_drill_down(ActivityDrillDown::Overview),
    );
    let mut body = col()
        .w_full()
        .max_w(820.0)
        .self_center()
        .padding(24.0)
        .gap(12.0);
    body = body.child(back);
    match find_step(&app.session.trajectory, turn, step_no) {
        None => {
            body = body.child(
                text(crate::t!("activity.step_not_found"))
                    .font(FONT_SMALL)
                    .color(t.text_tertiary),
            )
        }
        Some(step) => {
            body = body
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(crate::t!("activity.turn_step_title", turn = turn, step = step_no))
                                .font(FONT_UI_MED)
                                .color(t.text)
                                .grow(1.0),
                        )
                        .child(status_badge(t, step.status)),
                )
                .child(step_meta(t, step, app.performance_usage() != "compact"))
                .child(section_label(t, crate::t!("activity.tool_calls")));
            if step.tools.is_empty() {
                body = body.child(
                    text(crate::t!("activity.no_tool_calls"))
                        .font(FONT_SMALL)
                        .color(t.text_faint),
                );
            }
            for tool in &step.tools {
                body = body.child(tool_row(t, tool));
            }
            body = body.child(section_label(t, crate::t!("activity.session_log")));
            body = body.child(log_filter_input(app, t));
            body = log_rows(app, t, step, body);
        }
    }
    col()
        .key("activity-drilldown-body")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(body)
}

fn step_meta(t: &Theme, step: &StepRecord, detailed: bool) -> El {
    let duration = step
        .finished_ms
        .map(|end| ms_label(end.saturating_sub(step.started_ms)))
        .unwrap_or_else(|| crate::t!("activity.running").to_string());
    let label = if detailed {
        crate::t!("activity.step_meta_detailed", duration = duration, input = compact(step.usage.input), output = compact(step.usage.output), cache = compact(step.usage.cache_read))
    } else {
        crate::t!("activity.step_meta_short", duration = duration, input = compact(step.usage.input), output = compact(step.usage.output))
    };
    text(label)
    .font(FONT_CAPTION)
    .color(t.text_faint)
}

fn section_label(t: &Theme, label: &str) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
}

fn log_filter_input(app: &App, t: &Theme) -> El {
    row().w_full().child(
        rune::text_input(&app.log_filter, FONT_CAPTION)
            .key("log-filter")
            .label(crate::t!("activity.log_filter_label"))
            .w_full()
            .h(26.0)
            .radius(5.0)
            .fill(t.raised)
            .border(1.0, t.hairline_weak)
            .on_edit(|app: &mut App| &mut app.log_filter),
    )
}

fn log_entry_row(t: &Theme, entry: &LogEntry, key: String) -> El {
    row()
        .key(key)
        .w_full()
        .py(3.0)
        .px(4.0)
        .gap(6.0)
        .child(
            text(crate::ui::inspector::shared::clock(entry.time))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(
            text(entry.kind.clone())
                .font(FONT_CODE)
                .color(t.text_tertiary)
                .single_line()
                .truncate(),
        )
        .child(
            text(entry.summary.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .grow(1.0),
        )
}

fn outside_steps_section(app: &App, t: &Theme, mut body: El) -> El {
    if events_outside_steps(&app.session.trajectory, &app.session.log, "").is_empty() {
        return body;
    }
    body = body.child(section_label(t, crate::t!("activity.outside_steps")));
    body = body.child(log_filter_input(app, t));
    for (index, entry) in
        events_outside_steps(&app.session.trajectory, &app.session.log, &app.log_filter.text)
            .iter()
            .enumerate()
    {
        body = body.child(log_entry_row(t, entry, format!("log-outside-{index}")));
    }
    body
}

fn log_rows(app: &App, t: &Theme, step: &StepRecord, mut body: El) -> El {
    let covering = events_for_step(&app.session.log, step, "");
    if covering.is_empty() {
        return body.child(
            text(crate::t!("activity.no_events"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    for (index, entry) in events_for_step(&app.session.log, step, &app.log_filter.text)
        .iter()
        .enumerate()
    {
        body = body.child(log_entry_row(t, entry, format!("log-{index}")));
    }
    body
}

fn turn_card(t: &Theme, turn: &TurnRecord) -> El {
    let duration = ms_label(
        turn.finished_ms
            .map(|end| end.saturating_sub(turn.started_ms))
            .unwrap_or(0),
    );
    let tokens = stats_tokens(turn);
    let mut column = col()
        .key(format!("turn-{}", turn.turn))
        .w_full()
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(crate::t!("activity.turn_title", turn = turn.turn))
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(status_badge(t, turn.status))
                .child(duration_label(t, &duration))
                .child(
                    text(crate::t!("activity.tokens_count", count = compact(tokens)))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        );
    if turn.steps.is_empty() {
        column = column.child(
            text(crate::t!("activity.no_steps"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    for step in &turn.steps {
        let step_duration = step
            .finished_ms
            .map(|end| ms_label(end.saturating_sub(step.started_ms)))
            .unwrap_or_else(|| crate::t!("activity.running").to_string());
        let (turn_no, step_no) = (turn.turn, step.step);
        let mut step_col = col()
            .key(format!("turn-{}-step-{}", turn.turn, step.step))
            .w_full()
            .pt(8.0)
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("activity.view_step_label", turn = turn_no, step = step_no))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| {
                        app.set_activity_drill_down(ActivityDrillDown::Step {
                            turn: turn_no,
                            step: step_no,
                        })
                    })
                    .child(status_dot(t, step.status))
                    .child(
                        text(crate::t!("activity.step_title", step = step.step))
                            .font(FONT_UI)
                            .color(t.text_secondary),
                    )
                    .child(text(step_duration).font(FONT_CAPTION).color(t.text_faint))
                    .child(el().grow(1.0))
                    .child(
                        text(crate::t!("activity.io_counts", input = compact(step.usage.input), output = compact(step.usage.output)))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                    )
                    .child(text(crate::t!("extensions.discover.details")).font(FONT_CAPTION).color(t.text_faint)),
            );
        for tool in &step.tools {
            step_col = step_col.child(tool_row(t, tool));
        }
        column = column.child(step_col);
    }
    column
}

fn tool_row(t: &Theme, tool: &ToolRecord) -> El {
    let duration = tool
        .finished_ms
        .map(|end| ms_label(end.saturating_sub(tool.started_ms)))
        .unwrap_or_else(|| crate::t!("activity.running").to_string());
    let (icon, color) = if tool.finished_ms.is_none() {
        (&icons::OUTLINE_ROTATE_CLOCKWISE, t.text_faint)
    } else if tool.ok {
        (&icons::CHECK, t.success)
    } else {
        (&icons::CLOSE, t.danger)
    };
    row()
        .key(format!("tool-{}", tool.call_id))
        .w_full()
        .pl(18.0)
        .gap(6.0)
        .center_y()
        .child(rune::icon(icon, 11.0).color(color))
        .child(
            text(tool.name.clone())
                .font(FONT_CODE)
                .color(t.text_secondary),
        )
        .child(
            text(tool_detail(tool))
                .font(FONT_CODE)
                .color(t.text_faint)
                .grow(1.0)
                .single_line()
                .truncate(),
        )
        .child(text(duration).font(FONT_CAPTION).color(t.text_faint))
}

fn tool_detail(tool: &ToolRecord) -> String {
    let keys: &[&str] = match tool.name.as_str() {
        "bash" | "shell" | "pwsh" => &["command"],
        "read" | "write" | "edit" | "apply_patch" => &["file_path", "path"],
        "grep" | "glob" | "search" => &["pattern", "path", "query"],
        _ => &[
            "description",
            "file_path",
            "path",
            "command",
            "query",
            "pattern",
        ],
    };
    for key in keys {
        if let Some(value) = json_string_field(&tool.summary, key) {
            return value;
        }
    }
    let fallback = tool.summary.trim();
    if fallback.is_empty() {
        tool.name.clone()
    } else {
        fallback.chars().take(72).collect()
    }
}

/// Read one string field from a (possibly clipped) compact JSON argument line.
fn json_string_field(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = raw.find(&needle)? + needle.len();
    let mut out = String::new();
    let mut escaped = false;
    for ch in raw[start..].chars() {
        if escaped {
            match ch {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                other => out.push(other),
            }
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => break,
            other => out.push(other),
        }
        if out.chars().count() >= 96 {
            out.push('…');
            break;
        }
    }
    (!out.trim().is_empty()).then(|| out.replace('\n', " "))
}

fn status_badge(t: &Theme, status: StepStatus) -> El {
    let (label, color) = match status {
        StepStatus::Running => (crate::t!("workflow.status_running"), t.accent),
        StepStatus::Completed => (crate::t!("workflow.status_completed"), t.success),
        StepStatus::Failed => (crate::t!("workflow.status_failed"), t.danger),
        StepStatus::Interrupted => (crate::t!("workflow.status_interrupted"), t.warning),
    };
    row()
        .h(18.0)
        .px(6.0)
        .center()
        .radius(4.0)
        .fill(color.alpha(0.12))
        .child(text(label).font(FONT_CAPTION).color(color))
}

fn status_dot(t: &Theme, status: StepStatus) -> El {
    let color = match status {
        StepStatus::Running => t.accent,
        StepStatus::Completed => t.success,
        StepStatus::Failed => t.danger,
        StepStatus::Interrupted => t.warning,
    };
    el().size(6.0, 6.0).radius(3.0).fill(color)
}

fn duration_label(t: &Theme, duration: &str) -> El {
    text(duration.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
}

fn stats_tokens(turn: &TurnRecord) -> u64 {
    turn.steps.iter().map(|step| step.usage.total).sum()
}

/// Compact duration such as `840ms`, `2.4s`, or `1m 12s`.
pub fn ms_label(ms: u64) -> String {
    if ms < 1_000 {
        return format!("{ms}ms");
    }
    let seconds = ms as f64 / 1_000.0;
    if seconds < 60.0 {
        format!("{seconds:.1}s")
    } else {
        let minutes = (seconds / 60.0).floor() as u64;
        let rest = seconds - minutes as f64 * 60.0;
        format!("{minutes}m {rest:.0}s")
    }
}

/// Compact token counts: 946, 12.4k, 3.2m.
pub fn compact(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.1}m", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{:.1}k", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}
fn summary(t: &Theme, stats: &Statistics) -> El {
    let speed = output_speed(stats.output, stats.wall_ms, stats.tool_ms);
    row()
        .w_full()
        .gap(8.0)
        .child(metric(t, crate::t!("activity.metric_turns"), &stats.turns.len().to_string()))
        .child(metric(t, crate::t!("activity.metric_steps"), &stats.steps.to_string()))
        .child(metric(t, crate::t!("activity.metric_tools"), &stats.tools.to_string()))
        .child(metric(t, crate::t!("activity.metric_tokens"), &compact(stats.input + stats.output)))
        .child(metric(
            t,
            crate::t!("activity.metric_cache"),
            &cache_ratio(stats.input, stats.cache_read),
        ))
        .child(metric(t, crate::t!("activity.metric_wall"), &ms_label(stats.wall_ms)))
        .child(metric(t, crate::t!("activity.metric_speed"), &crate::t!("activity.tok_per_sec", speed = speed)))
}

fn metric(t: &Theme, label: &str, value: &str) -> El {
    col()
        .grow(1.0)
        .gap(2.0)
        .padding(10.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(
            text(value.to_string())
                .font(FONT_UI_MED)
                .color(t.text)
                .single_line()
                .truncate(),
        )
}

fn table(t: &Theme, stats: &Statistics, narrow: bool) -> El {
    let mut rows = col().w_full().gap(1.0);
    let mut header = row().w_full().px(8.0).pb(4.0);
    header = header
        .child(cell(t, crate::t!("activity.col_turn"), 48.0))
        .child(cell(t, crate::t!("activity.col_steps"), 48.0))
        .child(cell(t, crate::t!("activity.col_tools"), 48.0))
        .child(cell(t, crate::t!("activity.col_input"), 72.0))
        .child(cell(t, crate::t!("activity.col_output"), 72.0));
    if !narrow {
        header = header.child(cell(t, crate::t!("activity.col_cache_read"), 84.0));
    }
    header = header.child(cell(t, crate::t!("activity.col_wall"), 72.0));
    if !narrow {
        header = header.child(cell(t, crate::t!("activity.col_tool_time"), 76.0));
    }
    rows = rows.child(header.child(cell(t, crate::t!("activity.col_speed"), 84.0)));
    for turn in &stats.turns {
        let speed = output_speed(turn.output, turn.wall_ms, turn.tool_ms);
        let mut row_el = row()
            .key(format!("stats-turn-{}", turn.turn))
            .w_full()
            .px(8.0)
            .py(7.0)
            .radius(4.0)
            .hover(t.hover)
            .child(value_cell(t, &crate::t!("activity.turn_title", turn = turn.turn), 48.0, true))
            .child(value_cell(t, &turn.steps.to_string(), 48.0, false))
            .child(value_cell(t, &turn.tools.to_string(), 48.0, false))
            .child(value_cell(t, &compact(turn.input), 72.0, false))
            .child(value_cell(t, &compact(turn.output), 72.0, false));
        if !narrow {
            row_el = row_el.child(value_cell(t, &compact(turn.cache_read), 84.0, false));
        }
        row_el = row_el.child(value_cell(t, &ms_label(turn.wall_ms), 72.0, false));
        if !narrow {
            row_el = row_el.child(value_cell(t, &ms_label(turn.tool_ms), 76.0, false));
        }
        rows = rows.child(row_el.child(value_cell(t, &crate::t!("activity.tok_per_sec", speed = speed), 84.0, false)));
    }
    col()
        .w_full()
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .padding(8.0)
        .child(rows)
}

fn cell(t: &Theme, label: &str, width: f32) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
        .w(width)
}

fn value_cell(t: &Theme, value: &str, width: f32, strong: bool) -> El {
    text(value.to_string())
        .font(if strong { FONT_UI_MED } else { FONT_CODE })
        .color(if strong { t.text } else { t.text_secondary })
        .w(width)
        .single_line()
        .truncate()
}

fn output_speed(output: u64, wall_ms: u64, tool_ms: u64) -> u64 {
    let model_ms = wall_ms.saturating_sub(tool_ms);
    if model_ms == 0 || output == 0 {
        return 0;
    }
    (output as f64 / (model_ms as f64 / 1_000.0)).round() as u64
}

fn cache_ratio(input: u64, cache_read: u64) -> String {
    let total = input + cache_read;
    if total == 0 {
        return "—".to_string();
    }
    format!("{:.1}%", cache_read as f64 / total as f64 * 100.0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn covered() -> (Trajectory, Vec<LogEntry>) {
        let mut trajectory = Trajectory::default();
        trajectory.push("turn/start", 1_000, &json!({"turn": 1}));
        trajectory.push("step/start", 1_100, &json!({"turn": 1, "step": 1}));
        trajectory.push(
            "tool/call",
            1_200,
            &json!({"turn": 1, "step": 1, "callId": "c1", "name": "read", "arguments": "{}"}),
        );
        trajectory.push(
            "tool/result",
            1_300,
            &json!({"turn": 1, "step": 1, "message": {"toolCallId": "c1", "content": []}}),
        );
        trajectory.push("step/end", 1_400, &json!({"turn": 1, "step": 1}));
        trajectory.push("step/start", 1_500, &json!({"turn": 1, "step": 2}));
        trajectory.push(
            "tool/call",
            1_600,
            &json!({"turn": 1, "step": 2, "callId": "c2", "name": "edit", "arguments": "{}"}),
        );
        trajectory.push("step/end", 1_700, &json!({"turn": 1, "step": 2}));
        let entry = |time: u64, kind: &str, summary: &str| LogEntry {
            time,
            kind: kind.to_string(),
            summary: summary.to_string(),
        };
        let log = vec![
            entry(1_050, "session/title", "before the step"),
            entry(1_100, "step/start", "turn 1 step 1"),
            entry(1_250, "tool/call", "read the file"),
            entry(1_400, "step/end", "turn 1 step 1 done"),
            entry(1_450, "assistant/message", "between steps"),
            entry(1_550, "tool/call", "edit the file"),
        ];
        (trajectory, log)
    }

    #[test]
    fn drill_down_step_exposes_its_tools_and_covering_events() {
        let (trajectory, log) = covered();
        let step = find_step(&trajectory, 1, 1).expect("step 1");
        assert_eq!(step.tools.len(), 1);
        assert_eq!(step.tools[0].name, "read");
        assert!(step.tools[0].ok);
        let kinds: Vec<&str> = events_for_step(&log, step, "")
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect();
        assert_eq!(kinds, ["step/end", "tool/call", "step/start"]);
        let filtered: Vec<&str> = events_for_step(&log, step, "READ")
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect();
        assert_eq!(filtered, ["tool/call"]);
        let second = find_step(&trajectory, 1, 2).expect("step 2");
        assert_eq!(second.tools[0].name, "edit");
        let kinds: Vec<&str> = events_for_step(&log, second, "")
            .iter()
            .map(|entry| entry.kind.as_str())
            .collect();
        assert_eq!(kinds, ["tool/call"]);
        assert!(find_step(&trajectory, 1, 9).is_none());
        assert!(find_step(&trajectory, 9, 1).is_none());
    }

    #[test]
    fn outside_steps_exposes_events_no_step_covers() {
        let (trajectory, log) = covered();
        let summaries: Vec<&str> = events_outside_steps(&trajectory, &log, "")
            .iter()
            .map(|entry| entry.summary.as_str())
            .collect();
        assert_eq!(summaries, ["between steps", "before the step"]);
        let by_summary: Vec<&str> = events_outside_steps(&trajectory, &log, "BETWEEN")
            .iter()
            .map(|entry| entry.summary.as_str())
            .collect();
        assert_eq!(by_summary, ["between steps"]);
        let by_kind: Vec<&str> = events_outside_steps(&trajectory, &log, "SESSION/TITLE")
            .iter()
            .map(|entry| entry.summary.as_str())
            .collect();
        assert_eq!(by_kind, ["before the step"]);
        let mut reached: Vec<&str> = Vec::new();
        for turn in &trajectory.turns {
            for step in &turn.steps {
                reached.extend(
                    events_for_step(&log, step, "")
                        .iter()
                        .map(|entry| entry.summary.as_str()),
                );
            }
        }
        reached.extend(summaries);
        reached.sort_unstable();
        let mut all: Vec<&str> = log.iter().map(|entry| entry.summary.as_str()).collect();
        all.sort_unstable();
        assert_eq!(reached, all);
    }
}
