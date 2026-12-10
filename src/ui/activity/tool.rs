//! Tool-call rows in the Activity overview and step drill-down.

use rune::{Cursor, El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, Theme};
use crate::trajectory::ToolRecord;

use super::ms_label;

/// Expansion-store key for one Activity tool row.
pub(crate) fn tool_expansion_key(call_id: &str) -> String {
    format!("activity-tool-{call_id}")
}

/// One tool-call row; pressing it expands or collapses the recorded output.
pub(crate) fn tool_row(app: &App, t: &Theme, tool: &ToolRecord) -> El {
    let expanded = app.expanded.contains(&tool_expansion_key(&tool.call_id));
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
    let key = tool_expansion_key(&tool.call_id);
    let label = if expanded {
        crate::t!("activity.hide_tool_output", name = tool.name.clone())
    } else {
        crate::t!("activity.show_tool_output", name = tool.name.clone())
    };
    let mut body = col()
        .key(format!("tool-{}", tool.call_id))
        .w_full()
        .pl(18.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label)
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.toggle(key.clone()))
                .child(
                    rune::icon(
                        if expanded {
                            &icons::CHEVRON_DOWN
                        } else {
                            &icons::CHEVRON_RIGHT
                        },
                        11.0,
                    )
                    .color(t.text_faint),
                )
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
                .child(text(duration).font(FONT_CAPTION).color(t.text_faint)),
        );
    if expanded {
        body = body.child(tool_output(t, tool));
    }
    body
}

/// Recorded result text for one expanded tool row.
fn tool_output(t: &Theme, tool: &ToolRecord) -> El {
    let has_output = !tool.output.trim().is_empty();
    let body = if !has_output {
        if tool.finished_ms.is_none() {
            crate::t!("activity.running").to_string()
        } else {
            crate::t!("activity.no_tool_output").to_string()
        }
    } else {
        tool.output.clone()
    };
    let mut out_col = col().w_full().pl(34.0);
    if has_output {
        out_col = out_col
            .gap(2.0)
            .child(
                text(crate::t!("activity.tool_output_label"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            );
    }
    out_col.child(
        text(body)
            .font(FONT_CODE)
            .color(t.text_secondary)
            .wrap(),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_output_toggle_expands_and_collapses() {
        let mut app = App::default();
        let key = tool_expansion_key("call-1");
        assert!(!app.expanded.contains(&key));
        app.toggle(key.clone());
        assert!(app.expanded.contains(&key), "first toggle expands");
        app.toggle(key.clone());
        assert!(!app.expanded.contains(&key), "second toggle collapses");
    }
}
