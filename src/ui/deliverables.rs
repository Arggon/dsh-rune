//! Turn-tail deliverables card: changed and presented files for one turn.

use rune::{Cursor, El, col, el, row, text};

use crate::app::App;
use crate::model::Turn;
use crate::theme::{FONT_CAPTION, FONT_SMALL, RADIUS_MD, Theme};

/// Entries shown before folding, mirroring the Web turn-tail card.
const SHOWN: usize = 4;

struct Entry {
    path: String,
    presented: bool,
    added: usize,
    removed: usize,
}

/// Render the deliverables card for a finished turn, when it produced files.
pub fn view(app: &App, t: &Theme, turn: &Turn) -> Option<El> {
    let mut entries: Vec<Entry> = Vec::new();
    for path in &turn.changed_files {
        let (added, removed) = turn_diff_counts(turn, path);
        entries.push(Entry {
            path: path.clone(),
            presented: turn.presented_files.contains(path),
            added,
            removed,
        });
    }
    for path in &turn.presented_files {
        if !entries.iter().any(|entry| entry.path == *path) {
            let (added, removed) = turn_diff_counts(turn, path);
            entries.push(Entry {
                path: path.clone(),
                presented: true,
                added,
                removed,
            });
        }
    }
    if entries.is_empty() {
        return None;
    }
    let key = format!("deliverables-{}", turn.index);
    let expanded = app.expanded.contains(&key);
    let total = entries.len();
    let shown = if expanded { total } else { SHOWN.min(total) };
    let mut card = col()
        .key(format!("deliverables-card-{}", turn.index))
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.panel)
        .child(
            text(if total == 1 {
                crate::t!("deliverables.title_one", total = total)
            } else {
                crate::t!("deliverables.title_many", total = total)
            })
            .font(FONT_CAPTION)
            .color(t.text_faint),
        );
    for entry in entries.iter().take(shown) {
        card = card.child(file_row(t, entry));
    }
    if total > SHOWN {
        let label = if expanded {
            crate::t!("deliverables.show_fewer").to_string()
        } else {
            crate::t!("deliverables.show_more", count = total - SHOWN)
        };
        card = card.child(
            el().key(format!("deliverables-toggle-{}", turn.index))
                .h(22.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.toggle(key.clone()))
                .child(text(label).font(FONT_CAPTION).color(t.text_faint)),
        );
    }
    Some(card)
}

fn file_row(t: &Theme, entry: &Entry) -> El {
    let path = entry.path.clone();
    let mut row_el = row()
        .key(format!("deliverable-{path}"))
        .w_full()
        .h(26.0)
        .px(6.0)
        .gap(8.0)
        .center_y()
        .radius(4.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("deliverables.open_label", path = path))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_review_file(&path))
        .child(
            text(basename(&entry.path))
                .font(FONT_SMALL)
                .color(t.text_secondary)
                .single_line()
                .truncate(),
        )
        .child(
            text(entry.path.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .grow(1.0),
        )
        .child(
            text(if entry.presented {
                crate::t!("deliverables.presented")
            } else {
                ""
            })
            .font(FONT_CAPTION)
            .color(t.accent_text)
            .single_line(),
        );
    if entry.added + entry.removed > 0 {
        row_el = row_el
            .child(
                text(format!("+{}", entry.added))
                    .font(FONT_CAPTION)
                    .color(t.success)
                    .single_line(),
            )
            .child(
                text(format!("-{}", entry.removed))
                    .font(FONT_CAPTION)
                    .color(t.danger)
                    .single_line(),
            );
    }
    row_el
}

/// Lines added and removed for one path by this turn's own tool arguments.
fn turn_diff_counts(turn: &Turn, path: &str) -> (usize, usize) {
    let mut added = 0;
    let mut removed = 0;
    for item in &turn.items {
        if let crate::model::Item::Tool {
            name, arguments, ..
        } = item
            && crate::ui::tool_card::tool_path(arguments).as_deref() == Some(path)
        {
            for (kind, _) in crate::ui::tool_card::diff_lines(name, arguments) {
                match kind {
                    crate::ui::tool_card::DiffKind::Added => added += 1,
                    crate::ui::tool_card::DiffKind::Removed => removed += 1,
                    crate::ui::tool_card::DiffKind::Context => {}
                }
            }
        }
    }
    (added, removed)
}

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_diff_counts_sum_tool_arguments_for_one_path() {
        use crate::model::{Item, Session, ToolStatus};
        let mut session = Session::new("s", "/work");
        let turn = session.turn_mut(1, 100);
        turn.items.push(Item::Tool {
            call_id: "c1".to_string(),
            name: "edit".to_string(),
            arguments: r#"{"file_path":"src/a.rs","old_string":"x\ny","new_string":"z"}"#
                .to_string(),
            status: ToolStatus::Ok,
            result: None,
            error: None,
            started_ms: None,
            finished_ms: None,
            sub_calls: Vec::new(),
        });
        assert_eq!(turn_diff_counts(turn, "src/a.rs"), (1, 2));
        assert_eq!(turn_diff_counts(turn, "src/b.rs"), (0, 0));
    }

    #[test]
    fn basename_takes_the_last_component() {
        assert_eq!(basename("/work/lumen/src/a.rs"), "a.rs");
        assert_eq!(basename("a.rs"), "a.rs");
    }
}
