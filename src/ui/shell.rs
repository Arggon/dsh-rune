//! Page frame: sidebar on the page, one inset content card, and the modal layer.

use rune::{Cursor, El, Phase, col, el, row, text};

use crate::app::{App, SessionTab, View, runtime_presentation};
use crate::theme::{PAGE_GUTTER, RADIUS_XL, Theme};
use crate::ui::{
    automation, browser, composer, dialogs, empty, header, inspector, plugins, review, session_tabs,
    sidebar, skills, statistics, timeline, trajectory, workspaces,
};

/// Build the root view for `app`.
pub fn view(app: &App, t: &Theme, width: f32, show_sidebar: bool, scale: f32) -> El {
    let compact = width < 760.0;
    let inspector_fits = width >= 1_100.0;
    let content = content_card(app, t, show_sidebar, compact, inspector_fits, scale);
    let mut page = row().key("app-root").w_full().h_full().fill(t.page).padding(PAGE_GUTTER);
    if show_sidebar {
        page = page.child(sidebar::view(app, t));
    }
    let body = col().w_full().h_full().fill(t.page).child(page.child(content));

    let mut layer = Vec::new();
    dialogs::mount(app, t, &mut layer);
    rune_kit::root(body, layer)
}

fn content_card(
    app: &App,
    t: &Theme,
    show_sidebar: bool,
    compact: bool,
    inspector_fits: bool,
    scale: f32,
) -> El {
    let inner = match app.view {
        View::Session => session_card(app, t, show_sidebar, compact, inspector_fits),
        View::Workspaces => workspaces::view(app, t),
        View::Automation => automation::view(app, t),
        View::Plugins => plugins::view(app, t),
        View::Discover => super::market::view(app, t),
        View::Skills => skills::view(app, t),
        View::Review => review::view(app, t),
        View::Browser => browser::view(app, t, scale),
    };
    col()
        .key("content-card")
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .fill(t.panel)
        .radius(RADIUS_XL)
        .border(1.0, t.hairline)
        .clip_rounded(RADIUS_XL)
        .child(inner)
}

fn session_card(
    app: &App,
    t: &Theme,
    show_sidebar: bool,
    compact: bool,
    inspector_fits: bool,
) -> El {
    let empty = app.session.turns.is_empty() && app.session.queued.is_none();
    let body = match app.session_tab {
        SessionTab::Chat if empty => empty::view(app, t),
        SessionTab::Chat => timeline::view(app, t),
        SessionTab::Trajectory => trajectory::view(app, t),
        SessionTab::Statistics => statistics::view(app, t),
    };
    let main = col()
        .key("session-card")
        .w_full()
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .child(header::view(
            app,
            t,
            !show_sidebar,
            compact || (app.inspector_open && inspector_fits),
        ))
        .child(session_tabs::view(app, t))
        .child(body.key("session-body"))
        .child(todo_bar(app, t))
        .child(composer::view(app, t, compact))
        .child(status_bar(app, t));
    if app.inspector_open && !compact && inspector_fits {
        row()
            .w_full()
            .h_full()
            .min_h(0.0)
            .child(main)
            .child(
                el()
                    .w(5.0)
                    .h_full()
                    .fill(t.hairline_weak)
                    .cursor(Cursor::ResizeEw)
                    .on_drag(|app: &mut App, drag: &mut rune::Drag, tx: &mut rune::Tx| {
                        match drag.phase {
                            Phase::Down => drag.data = app.inspector_width,
                            Phase::Move => {
                                app.inspector_width =
                                    (drag.data - drag.dx).clamp(280.0, 560.0);
                                tx.instant();
                            }
                            Phase::Up => {
                                app.session_state.inspector_width = app.inspector_width;
                                app.session_state.save();
                            }
                        }
                    }),
            )
            .child(inspector::view(app, t))
    } else {
        main
    }
}


fn todo_bar(app: &App, t: &Theme) -> El {
    if app.session.todos.is_empty() {
        return el();
    }
    let total = app.session.todos.len();
    let done = app
        .session
        .todos
        .iter()
        .filter(|todo| todo.status == crate::model::TodoStatus::Completed)
        .count();
    let mut rows = col().w_full().gap(2.0);
    for todo in app.session.todos.iter().take(6) {
        let (marker, color) = match todo.status {
            crate::model::TodoStatus::Completed => ("✓", t.text_faint),
            crate::model::TodoStatus::InProgress => ("●", t.accent),
            crate::model::TodoStatus::Pending => ("○", t.text_secondary),
        };
        rows = rows.child(
            row()
                .w_full()
                .gap(6.0)
                .child(text(marker).font(crate::theme::FONT_CAPTION).color(color).w(14.0))
                .child(
                    text(todo.content.clone())
                        .font(crate::theme::FONT_CAPTION)
                        .color(color)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    if total > 6 {
        rows = rows.child(
            text(format!("and {} more", total - 6))
                .font(crate::theme::FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    col()
        .w_full()
        .px(18.0)
        .py(6.0)
        .gap(3.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(
            text(format!("Plan · {done}/{total} done"))
                .font(crate::theme::FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(rows)
}

fn status_bar(app: &App, t: &Theme) -> El {
    let left = text_caption(t, app.session.workspace_label());
    let route = app
        .session
        .route
        .as_ref()
        .map(|route| route.label())
        .unwrap_or_else(|| "No route".to_string());
    let tokens = app.session.usage.tokens();
    let usage = if tokens > 0 {
        format!("{} tokens", compact_number(tokens))
    } else {
        String::new()
    };
    let presentation = runtime_presentation(Some(&app.phase), app.session.status, t);
    let mut right = row().center_y().gap(12.0);
    if let Some(color) = presentation.dot {
        right = right.child(
            row()
                .center_y()
                .gap(6.0)
                .child(el().size(6.0, 6.0).radius(3.0).fill(color))
                .child(text_caption(t, presentation.label)),
        );
    }
    right = right
        .child(text_caption(t, route))
        .child(if usage.is_empty() { el() } else { text_caption(t, usage) });
    row()
        .key("status-bar")
        .w_full()
        .h(28.0)
        .px(16.0)
        .center_y()
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(left)
        .child(right)
}

fn text_caption(t: &Theme, value: impl Into<String>) -> El {
    rune::text(value.into())
        .font(crate::theme::FONT_CAPTION)
        .color(t.text_faint)
        .single_line()
        .truncate()
}

fn compact_number(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}m", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}
