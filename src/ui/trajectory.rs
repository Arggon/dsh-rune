//! Trajectory: turns, steps, and tool calls from the session events.

use rune::{El, ScrollSpec, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::trajectory::{StepStatus, ToolRecord, TurnRecord};

/// Scrollable trajectory body.
pub fn view(app: &App, t: &Theme) -> El {
    let trajectory = &app.session.trajectory;
    if trajectory.turns.is_empty() {
        return crate::ui::panel::empty(
            t,
            &icons::TERMINAL,
            "No steps recorded",
            "A turn's steps, durations, token usage, and tool calls appear here once the runtime starts working.",
            Vec::new(),
        );
    }
    let mut list = col().w_full().max_w(820.0).self_center().padding(24.0).gap(12.0);
    for turn in trajectory.turns.iter().rev() {
        list = list.child(turn_card(t, turn));
    }
    col()
        .key("trajectory-body")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
}

fn turn_card(t: &Theme, turn: &TurnRecord) -> El {
    let duration = ms_label(turn.finished_ms.map(|end| end.saturating_sub(turn.started_ms)).unwrap_or(0));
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
                    text(format!("Turn {}", turn.turn))
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(status_badge(t, turn.status))
                .child(duration_label(t, &duration))
                .child(
                    text(format!("{} tokens", compact(tokens)))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        );
    if turn.steps.is_empty() {
        column = column.child(
            text("No steps completed")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    for step in &turn.steps {
        let step_duration = step
            .finished_ms
            .map(|end| ms_label(end.saturating_sub(step.started_ms)))
            .unwrap_or_else(|| "running".to_string());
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
                    .child(status_dot(t, step.status))
                    .child(
                        text(format!("Step {}", step.step))
                            .font(FONT_UI)
                            .color(t.text_secondary),
                    )
                    .child(
                        text(step_duration)
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(el().grow(1.0))
                    .child(
                        text(format!(
                            "{} in · {} out",
                            compact(step.usage.input),
                            compact(step.usage.output)
                        ))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                    ),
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
        .unwrap_or_else(|| "running".to_string());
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
        .child(
            rune::icon(icon, 11.0).color(color),
        )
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

/// A short, human argument summary: the path for file tools, the command for bash.
fn tool_detail(tool: &ToolRecord) -> String {
    let keys: &[&str] = match tool.name.as_str() {
        "bash" | "shell" | "pwsh" => &["command"],
        "read" | "write" | "edit" | "apply_patch" => &["file_path", "path"],
        "grep" | "glob" | "search" => &["pattern", "path", "query"],
        _ => &["description", "file_path", "path", "command", "query", "pattern"],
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
        StepStatus::Running => ("Running", t.accent),
        StepStatus::Completed => ("Completed", t.success),
        StepStatus::Failed => ("Failed", t.danger),
        StepStatus::Interrupted => ("Interrupted", t.warning),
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
