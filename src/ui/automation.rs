//! Host automation tasks (scheduled reminders delivered as follow-up messages).

use rune::{Cursor, El, TextEdit, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

const TEMPLATES: &[(&str, &str)] = &[
    (
        "Daily standup",
        "Create a daily automation task at 09:00 in my local time zone that summarizes what changed in this workspace and what needs attention today.",
    ),
    (
        "Weekly review",
        "Create an automation task every Friday at 16:00 that reviews this week's commits and open work, then posts a short plan for next week.",
    ),
    (
        "Watch tests",
        "Create an automation task every hour that runs the test suite in this workspace and reports only failures.",
    ),
];

/// Panel body.
pub fn view(app: &App, t: &Theme) -> El {
    let active = app.automation.iter().filter(|task| task.status == "active").count();
    let paused = app.automation.iter().filter(|task| task.status == "paused").count();
    let subtitle = if app.panel_busy {
        "Reading Host automation tasks…".to_string()
    } else if app.automation.is_empty() {
        "No scheduled tasks".to_string()
    } else {
        format!(
            "{} active · {} paused · the Host delivers each run as a session message",
            active, paused
        )
    };
    let actions = vec![
        panel::refresh_action(t),
        panel::primary_action(t, &icons::PLUS, "New task", |app: &mut App| {
            open_template(app, TEMPLATES[0].1);
        }),
    ];
    let body = if app.automation.is_empty() {
        let mut chips = row().gap(8.0).pt(4.0);
        for (label, prompt) in TEMPLATES {
            let prompt = (*prompt).to_string();
            chips = chips.child(template_chip(t, label, prompt));
        }
        col()
            .w_full()
            .gap(10.0)
            .child(panel::empty(
                t,
                &icons::OUTLINE_ROTATE_CLOCKWISE,
                "Nothing scheduled",
                "Automation tasks are Host-owned reminders and recurring instructions. The agent creates them with the schedule tools; the Host delivers each run as a follow-up message in the target session.",
                Vec::new(),
            ))
            .child(row().w_full().justify_center().child(chips))
    } else {
        let mut list = col().w_full().gap(8.0);
        for (index, task) in app.automation.iter().enumerate() {
            list = list.child(task_row(t, task, index));
        }
        list
    };
    panel::page(t, "Automation tasks", &subtitle, actions, body)
}

fn task_row(t: &Theme, task: &crate::dsh_state::AutomationTask, index: usize) -> El {
    let (color, label) = match task.status.as_str() {
        "active" => (t.success, "Active"),
        "paused" => (t.warning, "Paused"),
        _ => (t.text_faint, "Ended"),
    };
    let schedule = task
        .scheduled_at
        .as_deref()
        .map(|at| format!("{} · {}", task.kind, format_instant(at)))
        .unwrap_or_else(|| task.kind.clone());
    let pause_id = task.id.clone();
    let pause_updated = task.updated_at.clone();
    let pause_active = task.status != "active";
    let run_id = task.id.clone();
    let delete_id = task.id.clone();
    let delete_title = task.title.clone();
    let delete_updated = task.updated_at.clone();
    let mut actions = row().w_full().gap(6.0).pt(4.0);
    if task.status != "ended" {
        actions = actions.child(
            action_button(t, if pause_active { "Resume" } else { "Pause" }).on_press(
                move |app: &mut App| {
                    app.set_schedule_active(
                        &pause_id,
                        pause_active,
                        pause_updated.as_deref(),
                    );
                },
            ),
        );
    }
    actions = actions
        .child(
            action_button(t, "Run now")
                .on_press(move |app: &mut App| app.run_schedule(&run_id)),
        )
        .child(
            action_button(t, "Delete").on_press(move |app: &mut App| {
                app.overlay = crate::app::Overlay::DeleteSchedule {
                    id: delete_id.clone(),
                    title: delete_title.clone(),
                    updated_at: delete_updated.clone(),
                };
            }),
        );
    panel::card(t)
        .key(format!("task-{index}"))
        .padding(12.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().size(7.0, 7.0).radius(3.5).fill(color))
                .child(text(task.title.clone()).font(FONT_UI_MED).color(t.text).grow(1.0))
                .child(panel::badge(t, label, color))
                .child(
                    text(schedule)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line(),
                ),
        )
        .child(
            text(task.prompt.clone())
                .font(FONT_SMALL)
                .color(t.text_tertiary)
                .max_lines(2)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .pt(2.0)
                .child(
                    text(task.target.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                )
                .child(el().grow(1.0))
                .child(
                    text(
                        task.updated_at
                            .as_deref()
                            .map(|at| format!("updated {}", format_instant(at)))
                            .unwrap_or_default(),
                    )
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        )
        .child(actions)
        .hover(t.hover)
        .cursor(Cursor::Default)
        .role("listitem")
        .label(task.title.clone())
}

fn action_button(t: &Theme, label: &str) -> El {
    row()
        .h(24.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .child(text(label.to_string()).font(FONT_CAPTION).color(t.text_secondary))
}

/// Render a stored UTC instant as a compact local-looking `YYYY-MM-DD HH:MM`.
fn format_instant(value: &str) -> String {
    let without_zone = value.trim_end_matches('Z');
    let without_fraction = without_zone.split('.').next().unwrap_or(without_zone);
    without_fraction.replace('T', " ")
}

fn template_chip(t: &Theme, label: &str, prompt: String) -> El {
    row()
        .h(30.0)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| open_template(app, &prompt))
        .child(rune::icon(&icons::PROMPT, 13.0).color(t.text_faint))
        .child(text(label.to_string()).font(FONT_UI).color(t.text_secondary))
}

fn open_template(app: &mut App, prompt: &str) {
    app.new_session();
    app.draft = TextEdit::new(prompt);
    app.view = crate::app::View::Session;
    app.overlay = crate::app::Overlay::None;
}
