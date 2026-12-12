//! Tool call cards: variant rows, arguments, diffs, and results.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::model::{SubCall, ToolStatus};
use crate::theme::{FONT_CAPTION, FONT_UI_MED, RADIUS_LG, RADIUS_MD, Theme};

/// Generic tool row variant, mirroring the Web TOOL_VARIANTS table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolVariant {
    /// Search tools (grep, glob, web_search).
    Search,
    /// File read tools.
    Read,
    /// Shell execution tools (bash, pwsh).
    Bash,
    /// File write tools.
    Write,
    /// File edit and patch tools.
    Edit,
    /// Code execution tools.
    Code,
    /// Anything else.
    #[default]
    Others,
}

impl ToolVariant {
    /// Short row label for the variant chip.
    pub fn label(self) -> &'static str {
        match self {
            Self::Search => crate::t!("tool_card.variant_search"),
            Self::Read => crate::t!("tool_card.variant_read"),
            Self::Bash => crate::t!("tool_card.variant_bash"),
            Self::Write => crate::t!("tool_card.variant_write"),
            Self::Edit => crate::t!("tool_card.variant_edit"),
            Self::Code => crate::t!("tool_card.variant_code"),
            Self::Others => crate::t!("tool_card.variant_others"),
        }
    }
}

/// Classify a wire tool name into its generic row variant.
pub fn classify_tool(name: &str) -> ToolVariant {
    match name {
        "bash" | "pwsh" => ToolVariant::Bash,
        "read"
        | "read_image"
        | "web_fetch"
        | "cordis_package_inspect"
        | "cordis_runtime_inspect" => ToolVariant::Read,
        "web_search" | "grep" | "glob" | "search" => ToolVariant::Search,
        "write" => ToolVariant::Write,
        "edit" | "apply_patch" => ToolVariant::Edit,
        "run_code" | "cua_run_code" => ToolVariant::Code,
        _ => ToolVariant::Others,
    }
}

/// One line of a derived file diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffKind {
    /// Line added by the change.
    Added,
    /// Line removed by the change.
    Removed,
    /// Unchanged context line.
    Context,
}

/// Derive diff lines from write, edit, or patch tool arguments.
pub fn diff_lines(name: &str, arguments: &str) -> Vec<(DiffKind, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(arguments) else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    let push = |lines: &mut Vec<(DiffKind, String)>, kind: DiffKind, text: &str| {
        for line in text.lines() {
            if lines.len() >= 200 {
                return;
            }
            lines.push((kind, clip_line(line, 200)));
        }
    };
    match name {
        "write" => {
            if let Some(content) = value.get("content").and_then(serde_json::Value::as_str) {
                push(&mut lines, DiffKind::Added, content);
            }
        }
        "edit" => {
            if let Some(old) = value.get("old_string").and_then(serde_json::Value::as_str) {
                push(&mut lines, DiffKind::Removed, old);
            }
            if let Some(new) = value.get("new_string").and_then(serde_json::Value::as_str) {
                push(&mut lines, DiffKind::Added, new);
            }
        }
        "apply_patch" => {
            if let Some(patch) = value.get("patch").and_then(serde_json::Value::as_str) {
                for line in patch.lines() {
                    if lines.len() >= 200 {
                        break;
                    }
                    let kind = if line.starts_with('-') && !line.starts_with("---") {
                        DiffKind::Removed
                    } else if line.starts_with('+') && !line.starts_with("+++") {
                        DiffKind::Added
                    } else {
                        DiffKind::Context
                    };
                    lines.push((kind, clip_line(line, 200)));
                }
            }
        }
        _ => {}
    }
    lines
}

/// The workspace path a tool call names, when its arguments carry one.
pub fn tool_path(arguments: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(arguments).ok()?;
    ["file_path", "path", "filePath"].iter().find_map(|key| {
        value
            .get(*key)
            .and_then(serde_json::Value::as_str)
            .filter(|path| !path.trim().is_empty())
            .map(str::to_string)
    })
}

#[allow(clippy::too_many_arguments)]
pub fn tool_card(
    app: &App,
    t: &Theme,
    call_id: &str,
    name: &str,
    arguments: &str,
    status: ToolStatus,
    result: Option<&str>,
    error: Option<&str>,
    started_ms: Option<u64>,
    finished_ms: Option<u64>,
    sub_calls: &[SubCall],
) -> El {
    let open = app.expanded.contains(&format!("tool-{call_id}"));
    let (status_color, status_label) = match status {
        ToolStatus::Running => (t.accent, crate::t!("tool_card.status_running")),
        ToolStatus::Ok => (t.success, crate::t!("tool_card.status_done")),
        ToolStatus::Error => (t.danger, crate::t!("tool_card.status_failed")),
    };
    let icon = tool_icon(name);
    let summary = tool_summary(arguments);
    let mut card = col()
        .key(format!("tool-{call_id}"))
        .w_full()
        .fill(t.raised)
        .radius(RADIUS_LG)
        .border(1.0, t.hairline_weak);
    let toggle_id = format!("tool-{call_id}");
    let mut header = row()
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .center_y()
        .cursor(Cursor::Pointer)
        .hover(t.hover)
        .role("button")
        .label(crate::t!(
            "tool_card.tool_label",
            name = name,
            status = status_label
        ))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.toggle(toggle_id.clone());
            tx.instant();
        })
        .child(rune::icon(icon, 15.0).color(t.text_faint))
        .child(
            text(name.to_string())
                .font(FONT_UI_MED)
                .color(t.text_secondary),
        )
        .child(variant_chip(t, classify_tool(name)))
        .child(
            text(summary)
                .font(t.code_font)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        );
    if let Some(duration) = duration_text(started_ms, finished_ms) {
        header = header.child(
            text(duration)
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line(),
        );
    }
    if !sub_calls.is_empty() {
        header = header.child(
            text(crate::t!(
                "tool_card.sub_calls_count",
                count = sub_calls.len()
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .single_line(),
        );
    }
    header = header
        .child(el().size(6.0, 6.0).radius(3.0).fill(status_color))
        .child(
            text(status_label)
                .font(FONT_CAPTION)
                .color(status_color)
                .single_line(),
        )
        .child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.0,
            )
            .color(t.text_faint),
        );
    card = card.child(header);
    if open {
        let mut body = col()
            .w_full()
            .gap(8.0)
            .padding(12.0)
            .pt(0.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak);
        let diffs = diff_lines(name, arguments);
        if !diffs.is_empty() {
            body = body.child(section_label(t, crate::t!("tool_card.diff")));
            body = body.child(diff_block(t, &diffs));
        }
        body = body.child(section_label(t, crate::t!("tool_card.arguments")));
        body = body.child(code_block(t, &prettify(arguments)));
        let mut actions = row().w_full().gap(6.0);
        if let Some(result) = result {
            actions = actions.child(copy_result_button(t, result));
        }
        if let Some(path) = tool_path(arguments) {
            actions = actions.child(open_path_button(t, path));
        }
        body = body.child(actions);
        if let Some(result) = result {
            body = body.child(section_label(t, crate::t!("tool_card.result")));
            body = body.child(code_block(t, &clip_body(result, 6_000)));
        }
        if let Some(error) = error {
            body = body.child(section_label(t, crate::t!("tool_card.error")));
            body = body.child(
                text(error.to_string())
                    .font(t.code_font)
                    .color(t.danger)
                    .wrap()
                    .padding(10.0)
                    .radius(RADIUS_MD)
                    .fill(t.danger_bg),
            );
        }
        if !sub_calls.is_empty() {
            body = body.child(section_label(t, crate::t!("tool_card.sub_calls")));
            for sub in sub_calls {
                body = body.child(sub_call_row(t, sub, 0));
            }
        }
        card = card.child(body);
    }
    card
}

/// Elapsed label for a settled call or sub-call, when both event times folded.
fn duration_text(started_ms: Option<u64>, finished_ms: Option<u64>) -> Option<String> {
    match (started_ms, finished_ms) {
        (Some(started), Some(finished)) => Some(crate::ui::activity::ms_label(
            finished.saturating_sub(started),
        )),
        _ => None,
    }
}

/// One nested sub-call row: name, argument summary, status, duration, and result preview.
fn sub_call_row(t: &Theme, sub: &SubCall, depth: usize) -> El {
    let (color, label) = match sub.status {
        ToolStatus::Running => (t.accent, crate::t!("tool_card.status_running")),
        ToolStatus::Ok => (t.success, crate::t!("tool_card.status_done")),
        ToolStatus::Error => (t.danger, crate::t!("tool_card.status_failed")),
    };
    let mut block = col().w_full().gap(1.0).pl(depth as f32 * 12.0);
    let mut head = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(el().size(6.0, 6.0).radius(3.0).fill(color))
        .child(
            text(sub.name.clone())
                .font(FONT_UI_MED)
                .color(t.text_secondary)
                .single_line(),
        );
    head = head.child(
        text(tool_summary(&sub.arguments))
            .font(t.code_font)
            .color(t.text_faint)
            .single_line()
            .truncate()
            .grow(1.0)
            .min_w(0.0),
    );
    if let Some(duration) = duration_text(sub.started_ms, sub.finished_ms) {
        head = head.child(
            text(duration)
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line(),
        );
    }
    head = head.child(
        text(label.to_string())
            .font(FONT_CAPTION)
            .color(color)
            .single_line(),
    );
    block = block.child(head);
    if let Some(result) = &sub.result {
        let preview = result.lines().next().unwrap_or_default();
        block = block.child(
            text(preview.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .pl(12.0),
        );
    }
    if let Some(error) = &sub.error {
        block = block.child(
            text(error.clone())
                .font(FONT_CAPTION)
                .color(t.danger)
                .single_line()
                .truncate()
                .pl(12.0),
        );
    }
    for child in &sub.sub_calls {
        block = block.child(sub_call_row(t, child, depth + 1));
    }
    block
}
fn variant_chip(t: &Theme, variant: ToolVariant) -> El {
    el().h(20.0)
        .px(6.0)
        .center()
        .radius(10.0)
        .fill(t.selected)
        .child(
            text(variant.label())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line(),
        )
}

fn diff_block(t: &Theme, lines: &[(DiffKind, String)]) -> El {
    let mut block = col()
        .w_full()
        .gap(1.0)
        .padding(10.0)
        .radius(RADIUS_MD)
        .fill(t.code_bg)
        .border(1.0, t.hairline_weak);
    for (kind, line) in lines {
        let (prefix, color) = match kind {
            DiffKind::Added => ("+", t.success),
            DiffKind::Removed => ("-", t.danger),
            DiffKind::Context => (" ", t.text_secondary),
        };
        let rendered = format!("{prefix}{line}");
        block = block.child(text(rendered).font(t.code_font).color(color).single_line());
    }
    block
}

fn copy_result_button(t: &Theme, result: &str) -> El {
    let owned = result.to_string();
    el().key("tool-copy-result")
        .h(24.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("tool_card.copy_result"))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            tx.copy(owned.clone());
            app.notify(crate::t!("tool_card.copied_result"), tx);
        })
        .child(
            text(crate::t!("tool_card.copy_result"))
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        )
}

fn open_path_button(t: &Theme, path: String) -> El {
    el().key("tool-open-path")
        .h(24.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("tool_card.open_file_label", path = path))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.inspector_open = true;
            app.open_file(&path);
        })
        .child(
            text(crate::t!("tool_card.open_file"))
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        )
}

fn section_label(t: &Theme, label: &str) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
}

fn code_block(t: &Theme, body: &str) -> El {
    el().w_full()
        .padding(10.0)
        .radius(RADIUS_MD)
        .fill(t.code_bg)
        .border(1.0, t.hairline_weak)
        .child(
            text(body.to_string())
                .font(t.code_font)
                .color(t.text_secondary)
                .wrap(),
        )
}

fn tool_icon(name: &str) -> &'static rune::Icon {
    match name {
        "bash" | "terminal" | "shell" => &icons::TERMINAL,
        "read" | "write" | "edit" | "multiedit" => &icons::CODE,
        "grep" | "glob" | "search" => &icons::MAGNIFYING_GLASS,
        "task" | "agent" | "subagent" => &icons::TASK,
        "webfetch" | "websearch" => &icons::GLOBE,
        _ => &icons::CODE,
    }
}

fn tool_summary(arguments: &str) -> String {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(arguments) else {
        return clip_line(arguments, 72);
    };
    if let Some(plan) = value.get("plan").and_then(serde_json::Value::as_str) {
        let heading = plan.lines().map(str::trim).find_map(|line| {
            let title = line.trim_start_matches('#').trim();
            if line.starts_with('#') && !title.is_empty() {
                Some(title)
            } else {
                None
            }
        });
        let summary = heading.or_else(|| plan.lines().map(str::trim).find(|line| !line.is_empty()));
        if let Some(summary) = summary {
            return clip_line(summary, 96);
        }
    }
    let keys = [
        "command",
        "path",
        "file_path",
        "pattern",
        "query",
        "url",
        "description",
    ];
    for key in keys {
        if let Some(value) = value.get(key).and_then(serde_json::Value::as_str) {
            let value = value.lines().next().unwrap_or(value);
            if !value.trim().is_empty() {
                return clip_line(value, 96);
            }
        }
    }
    clip_line(arguments, 72)
}

pub(crate) fn prettify(arguments: &str) -> String {
    serde_json::from_str::<serde_json::Value>(arguments)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| arguments.to_string())
}

fn clip_line(text: &str, max: usize) -> String {
    let line = text.trim().replace('\n', " ");
    let mut out = String::new();
    for (index, ch) in line.chars().enumerate() {
        if index >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn clip_body(text: &str, max: usize) -> String {
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index >= max {
            out.push_str("\n…");
            break;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_mirrors_web_tool_variants() {
        assert_eq!(classify_tool("bash"), ToolVariant::Bash);
        assert_eq!(classify_tool("pwsh"), ToolVariant::Bash);
        assert_eq!(classify_tool("read_image"), ToolVariant::Read);
        assert_eq!(classify_tool("grep"), ToolVariant::Search);
        assert_eq!(classify_tool("apply_patch"), ToolVariant::Edit);
        assert_eq!(classify_tool("run_code"), ToolVariant::Code);
        assert_eq!(classify_tool("mystery"), ToolVariant::Others);
    }

    #[test]
    fn diff_lines_derive_from_edit_and_write_arguments() {
        let edit = diff_lines(
            "edit",
            r##"{"file_path":"a.rs","old_string":"let x = 1;","new_string":"let x = 2;\nlet y = 3;"}"##,
        );
        assert_eq!(
            edit,
            vec![
                (DiffKind::Removed, "let x = 1;".to_string()),
                (DiffKind::Added, "let x = 2;".to_string()),
                (DiffKind::Added, "let y = 3;".to_string())
            ]
        );
        let write = diff_lines("write", r##"{"path":"b.rs","content":"fn main() {}"}"##);
        assert_eq!(write, vec![(DiffKind::Added, "fn main() {}".to_string())]);
        assert!(diff_lines("read", r##"{"path":"b.rs"}"##).is_empty());
        assert!(diff_lines("edit", "not json").is_empty());
    }

    #[test]
    fn tool_summary_plan_uses_heading() {
        assert_eq!(
            tool_summary(r##"{"plan":"# Ship the watchdog\n\n1. Add the silence timer."}"##),
            "Ship the watchdog"
        );
        assert_eq!(
            tool_summary(r###"{"description":"ignored","plan":"##  Phase two\n\nSteps"}"###),
            "Phase two"
        );
        assert_eq!(
            tool_summary(r##"{"plan":"\n\nAdd the silence timer.\n2. Reconnect."}"##),
            "Add the silence timer."
        );
    }

    #[test]
    fn tool_path_reads_file_arguments() {
        assert_eq!(
            tool_path(r##"{"file_path":"src/a.rs"}"##).as_deref(),
            Some("src/a.rs")
        );
        assert_eq!(
            tool_path(r##"{"path":"src/b.rs"}"##).as_deref(),
            Some("src/b.rs")
        );
        assert_eq!(tool_path(r##"{"command":"ls"}"##), None);
    }
}
