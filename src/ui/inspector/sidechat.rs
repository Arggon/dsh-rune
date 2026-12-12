//! Side conversations section: the current session's forked children.
//!
//! The Web client mounts this listing as a section of the floating
//! Session panel in the Chat view's aside
//! (`conversation.session.panel.section`, `section.tsx`), which
//! renders nothing while the session has no side conversations.
//! Rune's per-session right-hand surface is this inspector, so the
//! section lives here, appended under whichever tab body is active.

use rune::{Cursor, El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, Theme};

use super::shared::{clock, section as section_label};

/// One listed side conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SidechatRow {
    /// Child session id; clicking opens it.
    pub(super) child_id: String,
    /// Display title, or the truncated id when no title resolves.
    pub(super) label: String,
    /// Child creation time in milliseconds, `0` when unknown.
    pub(super) created_at: u64,
}

/// Derive the section rows from app state: each folded (or locally
/// registered) child of the current session, titled from the current
/// session, saved tabs, or history summaries when resolvable.
pub(super) fn sidechat_rows(app: &App) -> Vec<SidechatRow> {
    app.sidechat_children()
        .iter()
        .map(|child| SidechatRow {
            label: child_title(app, &child.id)
                .unwrap_or_else(|| crate::model::session::clip(&child.id, 24)),
            child_id: child.id.clone(),
            created_at: child.created_at,
        })
        .collect()
}

/// Resolve a child's title from live session state, if any.
fn child_title(app: &App, child_id: &str) -> Option<String> {
    let title = if app.session.id == child_id {
        &app.session.title
    } else if let Some(saved) = app.saved.iter().find(|session| session.id == child_id) {
        &saved.title
    } else {
        return app
            .history
            .iter()
            .find(|summary| summary.id == child_id)
            .map(|summary| summary.title.clone())
            .filter(|title| !title.is_empty());
    };
    (!title.is_empty()).then(|| title.clone())
}

/// The section element, or an empty element when the current session
/// has no side conversations (the Web section renders nothing then).
pub(super) fn section(app: &App, t: &Theme) -> El {
    let rows = sidechat_rows(app);
    if rows.is_empty() {
        return rune::el();
    }
    let mut column = col()
        .key("inspector-sidechat")
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(2.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], t.hairline_weak)
        .child(
            row()
                .w_full()
                .child(section_label(
                    t,
                    // Web's plural `section.title`; the singular menu
                    // key stands in until the plural key lands.
                    crate::t!("inspector.sidechat.title"),
                ))
                .child(rune::el().grow(1.0))
                .child(
                    text(rows.len().to_string())
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        );
    for row_data in rows {
        column = column.child(row_el(t, row_data));
    }
    column
}

fn row_el(t: &Theme, row_data: SidechatRow) -> El {
    let created = (row_data.created_at > 0).then(|| clock(row_data.created_at));
    let mut content = col().grow(1.0).min_w(0.0).gap(1.0).child(
        text(row_data.label.clone())
            .font(FONT_UI)
            .color(t.text_secondary)
            .w_full()
            .single_line()
            .truncate(),
    );
    if let Some(created) = created {
        content = content.child(
            text(created)
                .font(FONT_SMALL)
                .color(t.text_faint)
                .single_line()
                .truncate(),
        );
    }
    let child_id = row_data.child_id.clone();
    row()
        .key(format!("sidechat-child-{}", row_data.child_id))
        .w_full()
        .min_h(28.0)
        .px(6.0)
        .py(4.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(row_data.label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.open_sidechat_child(&child_id))
        .child(rune::icon(&icons::FORK, 14.0).color(t.text_tertiary))
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::model::session::SideChild;

    fn app_with_children(children: Vec<SideChild>) -> App {
        let mut app = App::default();
        app.session.id = "s1".into();
        app.session.side_children = children;
        app
    }

    #[test]
    fn section_is_hidden_without_side_conversations() {
        let app = app_with_children(Vec::new());
        assert!(sidechat_rows(&app).is_empty());
    }

    #[test]
    fn rows_resolve_titles_from_saved_and_history() {
        let mut app = app_with_children(vec![
            SideChild {
                id: "child-saved".into(),
                created_at: 3_661_000,
            },
            SideChild {
                id: "child-history".into(),
                created_at: 0,
            },
            SideChild {
                id: "session-0123456789abcdef0123456789".into(),
                created_at: 5,
            },
        ]);
        let mut saved = crate::model::Session::new("child-saved", "/work");
        saved.title = "Saved child".into();
        app.saved = vec![saved];
        app.history = vec![crate::history::SessionSummary {
            id: "child-history".into(),
            title: "History child".into(),
            workspace: "/work".into(),
            created_at: 0,
            modified_at: 0,
            path: std::path::PathBuf::new(),
        }];
        let rows = sidechat_rows(&app);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].label, "Saved child");
        assert_eq!(rows[0].child_id, "child-saved");
        assert_eq!(rows[0].created_at, 3_661_000);
        assert_eq!(rows[1].label, "History child");
        assert_eq!(rows[1].created_at, 0);
        // Unresolvable id: truncated label, creation order preserved.
        assert_eq!(rows[2].label, "session-0123456789abcdef…");
        assert_eq!(rows[2].child_id, "session-0123456789abcdef0123456789");
    }
}
