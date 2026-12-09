//! Structured schedule-create dialog: timing and target selectors over
//! the draft fields on App, submitting through App::submit_schedule_create.

use rune::{El, col, row, text};
use rune_kit::Dialog;

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, Theme};
use crate::ui::schedule_create::{TARGET_KINDS, TIMING_KINDS, timing_hint};

use super::button;

fn field(label: &str, t: &Theme) -> El {
    text(label.to_string()).font(FONT_CAPTION).color(t.text_faint)
}

fn selector_row(t: &Theme, options: &[(&str, &str)], selected: &str, set: fn(&mut App, String)) -> El {
    let mut out = row().w_full().gap(6.0).wrap();
    for (kind, label) in options {
        let kind = (*kind).to_string();
        let active = kind == selected;
        let label = (*label).to_string();
        out = out.child(
            button(t, &label, active, false).on_press(move |app: &mut App| set(app, kind.clone())),
        );
    }
    out
}

fn set_timing_kind(app: &mut App, kind: String) {
    app.schedule_create_kind = kind;
}

fn set_target_kind(app: &mut App, target: String) {
    app.schedule_create_target = target;
}

/// Mount the schedule-create dialog into the modal layer.
pub(super) fn schedule_create(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let text_field = |_app: &App, edit: &rune::TextEdit, key: &'static str, label: &'static str, placeholder: &str, on_edit: fn(&mut App) -> &mut rune::TextEdit| {
        col().w_full().gap(4.0)
            .child(field(label, t))
            .child(
                rune::text_input(edit, FONT_SMALL)
                    .key(key)
                    .label(label)
                    .placeholder(placeholder.to_string(), t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(on_edit),
            )
    };
    let mut body = col().w_full().padding(20.0).gap(12.0);
    body = body
        .child(text_field(app, &app.schedule_title, "schedule-title", "Title", "Morning check", |app: &mut App| &mut app.schedule_title))
        .child(text_field(app, &app.schedule_prompt, "schedule-prompt", "Prompt", "Summarize what changed and what needs attention", |app: &mut App| &mut app.schedule_prompt))
        .child(field("Timing", t))
        .child(selector_row(t, TIMING_KINDS, &app.schedule_create_kind, set_timing_kind))
        .child(text_field(app, &app.schedule_timing_value, "schedule-timing-value", "Timing value", timing_hint(&app.schedule_create_kind), |app: &mut App| &mut app.schedule_timing_value));
    if matches!(app.schedule_create_kind.as_str(), "daily" | "weekly" | "cron") {
        body = body.child(text_field(app, &app.schedule_zone, "schedule-zone", "Time zone", "UTC", |app: &mut App| &mut app.schedule_zone));
    }
    if app.schedule_create_kind == "weekly" {
        body = body.child(text_field(app, &app.schedule_weekdays, "schedule-weekdays", "Weekdays (1 Mon - 7 Sun)", "1,2,3,4,5", |app: &mut App| &mut app.schedule_weekdays));
    }
    body = body.child(field("Deliver to", t))
        .child(selector_row(t, TARGET_KINDS, &app.schedule_create_target, set_target_kind));
    if app.schedule_create_target == "session" {
        body = body.child(text_field(app, &app.schedule_session, "schedule-session", "Session id", "Existing session id", |app: &mut App| &mut app.schedule_session));
    }
    body = body.child(text("Creation options such as a preset for new sessions use the Host defaults.".to_string()).font(FONT_CAPTION).color(t.text_faint).wrap());
    if let Some(error) = &app.schedule_create_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).max_lines(3).wrap());
    }
    let busy = app.schedule_create_request.is_some();
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(button(t, "Cancel", false, busy).on_press(|app: &mut App| app.overlay = Overlay::None))
        .child(button(t, "Create task", true, busy).on_press(|app: &mut App| app.submit_schedule_create()));
    Dialog::new("schedule-create-dialog", "New scheduled task")
        .open(true)
        .modal(true)
        .width(560.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
