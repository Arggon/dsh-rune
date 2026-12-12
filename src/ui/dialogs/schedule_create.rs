//! Structured schedule-create dialog: timing and target selectors over
//! the draft fields on App, submitting through App::submit_schedule_create.

use rune::{El, col, row, text};

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, Theme};
use crate::ui::schedule_create::{target_kinds, timing_hint, timing_kinds};

use super::{button, modal};

fn field(label: &str, t: &Theme) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
}

fn selector_row(
    t: &Theme,
    options: &[(&str, &str)],
    selected: &str,
    set: fn(&mut App, String),
) -> El {
    let mut out = row().w_full().gap(6.0).flex_wrap();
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
    let text_field = |_app: &App,
                      edit: &rune::TextEdit,
                      key: &'static str,
                      label: &'static str,
                      placeholder: &str,
                      on_edit: fn(&mut App) -> &mut rune::TextEdit| {
        let input = rune::text_input(edit, FONT_SMALL).key(key);
        let input = if key == "schedule-title" {
            input.autofocus()
        } else {
            input
        };
        col().w_full().gap(4.0).child(field(label, t)).child(
            input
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
        .child(text_field(
            app,
            &app.schedule_title,
            "schedule-title",
            crate::t!("dialogs.schedule_create.title_label"),
            crate::t!("dialogs.schedule_create.title_placeholder"),
            |app: &mut App| &mut app.schedule_title,
        ))
        .child(text_field(
            app,
            &app.schedule_prompt,
            "schedule-prompt",
            crate::t!("dialogs.schedule_create.prompt_label"),
            crate::t!("dialogs.schedule_create.prompt_placeholder"),
            |app: &mut App| &mut app.schedule_prompt,
        ))
        .child(field(crate::t!("dialogs.schedule_create.timing_label"), t))
        .child(selector_row(
            t,
            &timing_kinds(),
            &app.schedule_create_kind,
            set_timing_kind,
        ))
        .child(text_field(
            app,
            &app.schedule_timing_value,
            "schedule-timing-value",
            crate::t!("dialogs.schedule_create.timing_value_label"),
            timing_hint(&app.schedule_create_kind),
            |app: &mut App| &mut app.schedule_timing_value,
        ));
    if matches!(
        app.schedule_create_kind.as_str(),
        "daily" | "weekly" | "cron"
    ) {
        body = body.child(text_field(
            app,
            &app.schedule_zone,
            "schedule-zone",
            crate::t!("dialogs.schedule_create.zone_label"),
            crate::t!("dialogs.schedule_create.zone_placeholder"),
            |app: &mut App| &mut app.schedule_zone,
        ));
    }
    if app.schedule_create_kind == "weekly" {
        body = body.child(text_field(
            app,
            &app.schedule_weekdays,
            "schedule-weekdays",
            crate::t!("dialogs.schedule_create.weekdays_label"),
            crate::t!("dialogs.schedule_create.weekdays_placeholder"),
            |app: &mut App| &mut app.schedule_weekdays,
        ));
    }
    body = body
        .child(field(
            crate::t!("dialogs.schedule_create.deliver_to_label"),
            t,
        ))
        .child(selector_row(
            t,
            &target_kinds(),
            &app.schedule_create_target,
            set_target_kind,
        ));
    if app.schedule_create_target == "session" {
        body = body.child(text_field(
            app,
            &app.schedule_session,
            "schedule-session",
            crate::t!("dialogs.schedule_create.session_label"),
            crate::t!("dialogs.schedule_create.session_placeholder"),
            |app: &mut App| &mut app.schedule_session,
        ));
    }
    body = body.child(
        text(crate::t!("dialogs.schedule_create.host_defaults_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
    );
    if let Some(error) = &app.schedule_create_error {
        body = body.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(3)
                .wrap(),
        );
    }
    let busy = app.schedule_create_request.is_some();
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, crate::t!("dialogs.common.cancel"), false, busy)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(
                t,
                crate::t!("dialogs.schedule_create.create_task"),
                true,
                busy,
            )
            .on_press(|app: &mut App| app.submit_schedule_create()),
        );
    modal(
        "schedule-create-dialog",
        crate::t!("dialogs.schedule_create.title"),
        560.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}
