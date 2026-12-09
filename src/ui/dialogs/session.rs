//! Session menu, rename, and queued-prompt dialogs.

use rune::{El, col, row, text};
use rune_kit::Dialog;
use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

use super::button;

pub(super) fn session_menu(app: &App, t: &Theme, id: &str, title: &str, layer: &mut Vec<El>) {
    let pinned = app.session_state.pinned.contains(id);
    let archived = app.session_state.archived.contains(id);
    let active = id == app.session.id;
    let rename_id = id.to_string();
    let rename_title = title.to_string();
    let pin_id = id.to_string();
    let archive_id = id.to_string();
    let mut body = col().w_full().padding(16.0).gap(8.0);
    body = body.child(
        text(title.to_string())
            .font(FONT_UI_MED)
            .color(t.text)
            .single_line()
            .truncate(),
    );
    body = body.child(
        button(t, "Rename session", false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.open_rename_session(&rename_id, &rename_title, tx);
            },
        ),
    );
    let window_id = id.to_string();
    body = body.child(
        button(t, "Open in new window", false, false).on_press(move |app: &mut App| {
            app.open_session_window(&window_id);
            app.overlay = Overlay::None;
        }),
    );
    let link_id = id.to_string();
    body = body.child(
        button(t, "Copy session link", false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                tx.copy(format!("dsh://session/{link_id}"));
                app.notify("Copied session link", tx);
                app.overlay = Overlay::None;
            },
        ),
    );
    if active {
        body = body.child(
            button(t, "Fork session", false, false).on_press(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.fork_session(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
        body = body.child(
            button(t, "Export session", false, false).on_press(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.export_session(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
        body = body.child(
            button(t, "Export archive", false, false).on_press(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.export_session_archive(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
    }
    let unread_id = id.to_string();
    let manually_unread = app.session_state.manual_unread.contains(id);
    body = body.child(
        button(t, if manually_unread { "Mark as read" } else { "Mark as unread" }, false, false)
            .on_press(move |app: &mut App| {
                app.session_state.toggle_manual_unread(&unread_id);
                app.overlay = Overlay::None;
            }),
    );
    body = body.child(
        button(t, if pinned { "Unpin session" } else { "Pin session" }, false, false)
            .on_press(move |app: &mut App| {
                app.toggle_session_pin(&pin_id);
                app.overlay = Overlay::None;
            }),
    );
    if !active {
        body = body.child(
            button(
                t,
                if archived { "Unarchive session" } else { "Archive session" },
                false,
                false,
            )
            .on_press(move |app: &mut App| {
                app.toggle_session_archive(&archive_id);
                app.overlay = Overlay::None;
            }),
        );
    } else {
        body = body.child(
            text("The active session cannot be archived.")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, "Close", true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("session-menu-dialog", "Session")
        .open(true)
        .modal(true)
        .width(360.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn edit_queued(app: &App, t: &Theme, _item: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.queued_edit, FONT_UI)
        .key("queued-edit")
        .label("Queued prompt")
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.queued_edit);
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        )
        .child(
            text("Editing replaces the pending prompt before it starts.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, "Remove", false, false).on_press(
                |app: &mut App, tx: &mut rune::Tx| app.remove_queued(tx),
            ),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, "Cancel", false, false)
                        .on_press(|app: &mut App| app.overlay = Overlay::None),
                )
                .child(
                    button(t, "Save", true, false).on_press(
                        |app: &mut App, tx: &mut rune::Tx| app.save_queued_edit(tx),
                    ),
                ),
        );
    Dialog::new("queued-edit-dialog", "Edit queued prompt")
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

pub(super) fn rename_workspace(app: &App, t: &Theme, _id: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.workspace_rename_field, FONT_UI)
        .key("rename-workspace")
        .label("Workspace title")
        .placeholder("Workspace title", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.workspace_rename_field);
    let body = col().w_full().padding(20.0).gap(8.0).child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(field),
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
            button(t, "Rename", true, false).on_press(|app: &mut App, tx: &mut rune::Tx| {
                app.save_workspace_rename(tx);
            }),
        );
    Dialog::new("rename-workspace-dialog", "Rename workspace")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn rename_session(app: &App, t: &Theme, _id: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.rename_field, FONT_UI)
        .key("rename-session")
        .label("Session title")
        .placeholder("Session title", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.rename_field);
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        )
        .child(
            text("Renaming resumes a persisted session and appends a title event.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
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
            button(t, "Rename", true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.save_rename_session(tx);
                }),
        );
    Dialog::new("rename-session-dialog", "Rename session")
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
