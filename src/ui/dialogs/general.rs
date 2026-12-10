//! About, quit, delete-schedule, and delete-workspace dialogs.

use rune::{El, col, row, text};
use rune_kit::Dialog;
use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, Theme};

use super::button;

pub(super) fn about(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let runtime = match &app.phase {
        crate::app::RuntimePhase::Idle => crate::t!("dialogs.about.status_ready"),
        crate::app::RuntimePhase::Starting => crate::t!("dialogs.about.status_starting"),
        crate::app::RuntimePhase::Ready => crate::t!("dialogs.about.status_ready"),
        crate::app::RuntimePhase::Failed { .. } => crate::t!("dialogs.about.status_failed"),
    };
    let home = crate::history::home()
        .map(|home| home.display().to_string())
        .unwrap_or_else(|| crate::t!("dialogs.about.unavailable").into());
    let rows = [
        ("DSH Rune", env!("CARGO_PKG_VERSION").to_string()),
        (crate::t!("dialogs.about.runtime"), runtime.to_string()),
        (crate::t!("dialogs.about.model"), format!("{}/{}", app.config.provider, app.config.model)),
        (crate::t!("dialogs.about.repository"), app.config.repo_root.display().to_string()),
        (crate::t!("dialogs.about.harness_home"), home),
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
        text(crate::t!("dialogs.about.built_with"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, crate::t!("dialogs.common.close"), true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("about-dialog", crate::t!("settings.general.about_dsh_rune"))
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn confirm_quit(t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text(crate::t!("dialogs.confirm_quit.body"))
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
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, crate::t!("dialogs.confirm_quit.quit_button"), true, false).on_press(|app: &mut App, tx: &mut rune::Tx| {
                app.allow_quit = true;
                tx.quit();
            }),
        );
    Dialog::new("confirm-quit-dialog", crate::t!("dialogs.confirm_quit.title"))
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .body_scrollable(true)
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
        text(crate::t!("dialogs.delete_schedule.confirm", title = title))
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
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(button(t, crate::t!("dialogs.common.delete"), true, false).on_press(move |app: &mut App| {
            app.delete_schedule(&id, updated.as_deref());
            app.overlay = Overlay::None;
        }));
    Dialog::new("delete-schedule-dialog", crate::t!("dialogs.delete_schedule.title"))
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn delete_workspace(t: &Theme, _id: &str, title: &str, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text(crate::t!("dialogs.delete_workspace.confirm", title = title))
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
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(button(t, crate::t!("dialogs.common.delete"), true, false).on_press(|app: &mut App, tx: &mut rune::Tx| {
            app.confirm_delete_workspace(tx);
        }));
    Dialog::new("delete-workspace-dialog", crate::t!("dialogs.delete_workspace.title"))
        .open(true)
        .modal(true)
        .width(440.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
