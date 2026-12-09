//! About, quit, and delete-schedule dialogs.

use rune::{El, col, row, text};
use rune_kit::Dialog;
use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, Theme};

use super::button;

pub(super) fn about(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let runtime = match &app.phase {
        crate::app::RuntimePhase::Idle => "Ready",
        crate::app::RuntimePhase::Starting => "Starting",
        crate::app::RuntimePhase::Ready => "Ready",
        crate::app::RuntimePhase::Failed { .. } => "Failed",
    };
    let home = crate::history::home()
        .map(|home| home.display().to_string())
        .unwrap_or_else(|| "unavailable".into());
    let rows = [
        ("DSH Rune", env!("CARGO_PKG_VERSION").to_string()),
        ("Runtime", runtime.to_string()),
        ("Model", format!("{}/{}", app.config.provider, app.config.model)),
        ("Repository", app.config.repo_root.display().to_string()),
        ("Harness home", home),
    ];
    let mut body = col().w_full().padding(20.0).gap(8.0);
    for (label, value) in rows {
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .child(text(label).font(FONT_CAPTION).color(t.text_faint).w(110.0))
                .child(
                    text(value)
                        .font(FONT_SMALL)
                        .color(t.text)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    body = body.child(
        text("Built on DeepSeek Harness · drawn with Rune")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("about-dialog", "About DSH Rune")
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn confirm_quit(t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text("A turn is still running. Quitting abandons the active work.")
            .font(FONT_SMALL)
            .color(t.text)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, "Quit", true, false).on_press(|app: &mut App, tx: &mut rune::Tx| {
                app.allow_quit = true;
                tx.quit();
            }),
        );
    Dialog::new("confirm-quit-dialog", "Quit DSH Rune")
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn delete_schedule(
    t: &Theme,
    id: &str,
    title: &str,
    updated_at: Option<&str>,
    layer: &mut Vec<El>,
) {
    let id = id.to_string();
    let updated = updated_at.map(str::to_string);
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text(format!("Delete “{title}” and its delivery history?"))
            .font(FONT_SMALL)
            .color(t.text)
            .wrap(),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(button(t, "Delete", true, false).on_press(move |app: &mut App| {
            app.delete_schedule(&id, updated.as_deref());
            app.overlay = Overlay::None;
        }));
    Dialog::new("delete-schedule-dialog", "Delete scheduled task")
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
