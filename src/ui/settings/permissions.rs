//! Permission settings: current session state and the durable new-session default.

use crate::app::App;
use crate::settings_form;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use rune::{El, col, row, text};

use super::shared::detail_row;

pub(super) fn settings_permissions(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    if let Some(error) = &app.settings_error {
        page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    page = page
        .child(text("Current session").font(FONT_UI_MED).color(t.text))
        .child(detail_row(
            t,
            "Permission",
            app.session.permission.as_deref().unwrap_or("ask"),
            false,
        ))
        .child(detail_row(
            t,
            "Sandbox",
            app.session.sandbox.as_deref().unwrap_or("workspace-write"),
            false,
        ))
        .child(detail_row(
            t,
            "Plan mode",
            if app.session.plan { "on" } else { "off" },
            false,
        ))
        .child(text("New sessions").font(FONT_UI_MED).color(t.text).pt(6.0));
    page = page.child(durable_default(app, t));
    page.child(
        text("Change the current session preset from the composer with /permission.")
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    )
    .child(
        button(t, "Prefill /permission", false, false)
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.compose_command("/permission ", tx)),
    )
}

fn durable_default(app: &App, t: &Theme) -> El {
    let Some(namespace) = app
        .settings_namespaces
        .as_deref()
        .and_then(settings_form::permission_namespace)
    else {
        return text(if app.settings_loading() {
            "Loading permission defaults…"
        } else {
            "Permission defaults are not served by this runtime."
        })
        .font(FONT_SMALL)
        .color(t.text_faint)
        .wrap();
    };
    let current = settings_form::permission_current(namespace);
    let options = settings_form::permission_options(namespace);
    let base = settings_form::permission_base(namespace);
    let overridden = settings_form::permission_is_overridden(namespace);
    let mut body = col()
        .w_full()
        .gap(8.0)
        .child(
            text(format!("Default for new sessions · {current}"))
                .font(FONT_SMALL)
                .color(t.text_secondary),
        );
    let mut choices = row().w_full().gap(6.0);
    for option in &options {
        let selected = option == &current;
        let preset = option.clone();
        choices = choices.child(
            button(t, option, selected, app.settings_busy)
                .disabled(app.settings_busy)
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.select_permission_default(&preset, tx);
                }),
        );
    }
    body = body.child(choices);
    if app.permission_confirm_danger {
        body = body
            .child(
                text("danger-full-access removes approval prompts. Confirm to use it as the default for new sessions.")
                    .font(FONT_SMALL)
                    .color(t.warning)
                    .wrap(),
            )
            .child(
                row()
                    .gap(8.0)
                    .child(
                        button(t, "Confirm danger-full-access", true, app.settings_busy)
                            .disabled(app.settings_busy)
                            .on_press(|app: &mut App, tx: &mut rune::Tx| {
                                app.select_permission_default(
                                    settings_form::DANGER_PERMISSION_PRESET,
                                    tx,
                                );
                            }),
                    )
                    .child(
                        button(t, "Cancel", false, false).on_press(|app: &mut App| {
                            app.permission_confirm_danger = false;
                        }),
                    ),
            );
    }
    if overridden {
        body = body.child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text("Overridden")
                        .font(FONT_CAPTION)
                        .color(t.warning),
                )
                .child(
                    button(t, &format!("Reset to base ({base})"), false, app.settings_busy)
                        .disabled(app.settings_busy)
                        .on_press(|app: &mut App, tx: &mut rune::Tx| {
                            app.reset_permission_default(tx);
                        }),
                ),
        );
    }
    body.child(
        text("Applies when a new session is created; the current session keeps its preset.")
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
    )
}