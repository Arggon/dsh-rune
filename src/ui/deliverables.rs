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
}

/// Render the deliverables card for a finished turn, when it produced files.
pub fn view(app: &App, t: &Theme, turn: &Turn) -> Option<El> {
    let mut entries: Vec<Entry> = Vec::new();
    for path in &turn.changed_files {
        entries.push(Entry { path: path.clone(), presented: turn.presented_files.contains(path) });
    }
    for path in &turn.presented_files {
        if !entries.iter().any(|entry| entry.path == *path) {
            entries.push(Entry { path: path.clone(), presented: true });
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
        .child(text(format!("Deliverables · {total} {}", if total == 1 { "file" } else { "files" })).font(FONT_CAPTION).color(t.text_faint));
    for entry in entries.iter().take(shown) {
        card = card.child(file_row(t, entry));
    }
    if total > SHOWN {
        let label = if expanded { "Show fewer".to_string() } else { format!("Show {} more", total - SHOWN) };
        card = card.child(
            el()
                .key(format!("deliverables-toggle-{}", turn.index))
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
    row()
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
        .label(format!("Open {path} in Review"))
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_review_file(&path))
        .child(text(basename(&entry.path)).font(FONT_SMALL).color(t.text_secondary).single_line().truncate())
        .child(text(entry.path.clone()).font(FONT_CAPTION).color(t.text_faint).single_line().truncate().grow(1.0))
        .child(text(if entry.presented { "Presented" } else { "" }).font(FONT_CAPTION).color(t.accent_text).single_line())
}

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basename_takes_the_last_component() {
        assert_eq!(basename("/work/lumen/src/a.rs"), "a.rs");
        assert_eq!(basename("a.rs"), "a.rs");
    }
}
