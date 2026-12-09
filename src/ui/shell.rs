//! Page frame: sidebar on the page, one inset content card, and the modal layer.

use rune::{Cursor, El, Phase, col, el, row, text};

use crate::app::{App, SessionTab, View};
use crate::theme::{PAGE_GUTTER, RADIUS_XL, Theme};
use crate::ui::{
    activity, automation, browser, composer, dialogs, empty, extensions, header, inspector,
    review, session_tabs, sidebar, timeline, workspaces,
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
        View::Extensions => extensions::view(app, t),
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
        SessionTab::Activity => activity::view(app, t),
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
        .child(goal_bar(app, t))
        .child(todo_bar(app, t))
        .child(composer::view(app, t, compact));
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


fn goal_bar(app: &App, t: &Theme) -> El {
    let Some(goal) = crate::app::current_goal(&app.session) else {
        return el();
    };
    let phase = goal.phase.clone();
    let label = format!("Goal · {}", capitalize(&phase));
    let resume_command = if phase == "active" { "/goal pause" } else { "/goal resume" };
    let resume_label = if phase == "active" { "Pause" } else { "Resume" };
    let mut bar = col()
        .key("goal-bar")
        .w_full()
        .px(18.0)
        .py(6.0)
        .gap(3.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(label).font(crate::theme::FONT_CAPTION).color(t.accent_text))
                .child(text(goal.objective.clone()).font(crate::theme::FONT_CAPTION).color(t.text_secondary).single_line().truncate().grow(1.0))
                .child(goal_button(t, "Edit", |app: &mut App, tx: &mut rune::Tx| { app.edit_current_goal(); tx.focus("composer", true); }))
                .child(goal_button(t, "Clear", |app: &mut App, tx: &mut rune::Tx| { app.run_slash_command("/goal clear", tx); }))
                .child(goal_button(t, resume_label, move |app: &mut App, tx: &mut rune::Tx| { app.run_slash_command(resume_command, tx); })),
        );
    if let Some(reason) = &goal.blocked_reason {
        bar = bar.child(text(format!("Blocked: {reason}")).font(crate::theme::FONT_CAPTION).color(t.warning).single_line().truncate());
    }
    bar
}

fn goal_button(t: &Theme, label: &str, on_press: impl Fn(&mut App, &mut rune::Tx) + 'static) -> El {
    el()
        .h(22.0)
        .px(7.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(text(label.to_string()).font(crate::theme::FONT_CAPTION).color(t.text_secondary))
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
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
