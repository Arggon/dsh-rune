//! Chat and Activity tab bar for the session card.

use rune::{El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, SessionTab, runtime_presentation};
use crate::theme::{FONT_CAPTION, FONT_UI, FONT_UI_MED, Theme};

/// Open-session tabs over the current session and the saved list, then the
/// 36-point Chat/Activity tab bar under the session header.
pub fn view(app: &App, t: &Theme) -> El {
    col()
        .w_full()
        .child(open_sessions_row(app, t))
        .child(tab_bar(app, t))
}

/// One tab per open session: the current session first, then saved sessions
/// in swap order. Archived saved sessions stay out of the tab bar.
fn open_sessions_row(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .focus_group()
        .key("open-session-tabs")
        .w_full()
        .h(32.0)
        .px(12.0)
        .gap(4.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    bar = bar.child(session_chip(app, t, None, &app.session));
    for (index, session) in app.saved.iter().enumerate() {
        if app.session_state.archived.contains(&session.id) {
            continue;
        }
        bar = bar.child(session_chip(app, t, Some(index), session));
    }
    bar.child(rune::el().grow(1.0))
}

/// One open-session tab with its activity dot and, for saved sessions, a
/// park-close control.
fn session_chip(app: &App, t: &Theme, index: Option<usize>, session: &crate::model::Session) -> El {
    let title = if session.title.is_empty() {
        crate::t!("session.new_session").to_string()
    } else {
        session.title.clone()
    };
    let selected = index.is_none();
    let unread = app.session_state.is_unread(&session.id, session.updated_at);
    let dot = match crate::session_state::row_dot(session.status, unread) {
        crate::session_state::RowDot::Failed => Some(t.danger),
        crate::session_state::RowDot::Running => Some(
            runtime_presentation(None, session.status, t)
                .dot
                .unwrap_or(t.accent),
        ),
        crate::session_state::RowDot::Unread => Some(t.accent),
        crate::session_state::RowDot::None => None,
    };
    let mut chip = row()
        .key(format!(
            "open-session-tab-{}",
            if selected {
                "current".to_string()
            } else {
                index.map(|i| i.to_string()).unwrap_or_default()
            }
        ))
        .h(24.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(5.0)
        .fill(if selected {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(rune::Cursor::Pointer)
        .role("tab")
        .label(title.clone())
        .focusable(true)
        .focus_selected(selected)
        .press_on_return()
        .child(
            text(title)
                .font(if selected { FONT_UI_MED } else { FONT_UI })
                .color(if selected { t.text } else { t.text_tertiary })
                .single_line()
                .truncate()
                .max_w(170.0),
        );
    if let Some(color) = dot {
        chip = chip.child(rune::el().size(6.0, 6.0).radius(3.0).fill(color));
    }
    match index {
        Some(index) => chip
            .on_press(move |app: &mut App| app.open_saved(index))
            .child(
                rune::el()
                    .key(format!("open-session-tab-close-{index}"))
                    .size(16.0, 16.0)
                    .center()
                    .radius(3.0)
                    .hover(t.hover)
                    .cursor(rune::Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("session_tabs.close_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.close_session_tab(index))
                    .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
            ),
        None => chip,
    }
}

fn tab_bar(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .focus_group()
        .key("session-tabs")
        .w_full()
        .h(36.0)
        .px(16.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [SessionTab::Chat, SessionTab::Activity] {
        bar = bar.child(tab_button(app, t, tab));
    }
    bar.child(rune::el().grow(1.0))
        .child(
            rune::text(crate::t!(
                "session_tabs.stats",
                steps = app
                    .session
                    .trajectory
                    .turns
                    .iter()
                    .map(|turn| turn.steps.len())
                    .sum::<usize>(),
                tools = app
                    .session
                    .trajectory
                    .turns
                    .iter()
                    .flat_map(|turn| &turn.steps)
                    .map(|step| step.tools.len())
                    .sum::<usize>()
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint),
        )
        .child(
            rune::el()
                .key("inspector-toggle")
                .size(24.0, 24.0)
                .center()
                .radius(6.0)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(crate::t!("header.toggle_inspector"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.toggle_inspector())
                .child(
                    rune::icon(&icons::SIDEBAR, 14.0).color(if app.inspector_open {
                        t.text
                    } else {
                        t.text_faint
                    }),
                ),
        )
}

fn tab_button(app: &App, t: &Theme, tab: SessionTab) -> El {
    let selected = app.session_tab == tab;
    rune::el()
        .key(format!("session-tab-{}", tab.stable_name()))
        .h(26.0)
        .px(9.0)
        .center()
        .radius(5.0)
        .fill(if selected {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        })
        .hover(t.hover)
        .cursor(rune::Cursor::Pointer)
        .role("tab")
        .label(tab.label())
        .focusable(true)
        .focus_selected(selected)
        .press_on_return()
        .on_press(move |app: &mut App| app.session_tab = tab)
        .child(
            text(tab.label())
                .font(if selected { FONT_UI_MED } else { FONT_UI })
                .color(if selected { t.text } else { t.text_tertiary }),
        )
}
