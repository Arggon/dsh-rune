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
        button(t, crate::t!("dialogs.session_menu.rename_session"), false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                app.open_rename_session(&rename_id, &rename_title, tx);
            },
        ),
    );
    let window_id = id.to_string();
    body = body.child(
        button(t, crate::t!("dialogs.session_menu.open_new_window"), false, false).on_press(move |app: &mut App| {
            app.open_session_window(&window_id);
            app.overlay = Overlay::None;
        }),
    );
    let link_id = id.to_string();
    body = body.child(
        button(t, crate::t!("dialogs.session_menu.copy_link"), false, false).on_press(
            move |app: &mut App, tx: &mut rune::Tx| {
                tx.copy(format!("dsh://session/{link_id}"));
                app.notify(crate::t!("dialogs.session_menu.copied_link"), tx);
                app.overlay = Overlay::None;
            },
        ),
    );
    {
        let fork_id = id.to_string();
        body = body.child(
            button(t, crate::t!("dialogs.session_menu.fork_session"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    if fork_id != app.session.id {
                        if let Some(index) = app.saved.iter().position(|s| s.id == fork_id) {
                            app.open_saved(index);
                        } else if let Some(index) = app.history.iter().position(|s| s.id == fork_id) {
                            app.open_history(index);
                        }
                    }
                    app.fork_session_by_id(&fork_id, tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
    }
    {
        let export_id = id.to_string();
        body = body.child(
            button(t, crate::t!("dialogs.session_menu.export_session"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    if export_id != app.session.id {
                        if let Some(index) = app.saved.iter().position(|s| s.id == export_id) {
                            app.open_saved(index);
                        } else if let Some(index) = app.history.iter().position(|s| s.id == export_id) {
                            app.open_history(index);
                        }
                    }
                    app.export_session(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
        let export_archive_id = id.to_string();
        body = body.child(
            button(t, crate::t!("dialogs.session_menu.export_archive"), false, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    if export_archive_id != app.session.id {
                        if let Some(index) = app.saved.iter().position(|s| s.id == export_archive_id) {
                            app.open_saved(index);
                        } else if let Some(index) = app.history.iter().position(|s| s.id == export_archive_id) {
                            app.open_history(index);
                        }
                    }
                    app.export_session_archive(tx);
                    app.overlay = Overlay::None;
                },
            ),
        );
    }
    let unread_id = id.to_string();
    let manually_unread = app.session_state.manual_unread.contains(id);
    body = body.child(
        button(t, if manually_unread { crate::t!("dialogs.session_menu.mark_read") } else { crate::t!("dialogs.session_menu.mark_unread") }, false, false)
            .on_press(move |app: &mut App| {
                let marked = app.session_state.toggle_manual_unread(&unread_id);
                app.push_session_status_mark(&unread_id, marked);
                app.overlay = Overlay::None;
            }),
    );
    body = body.child(
        button(t, if pinned { crate::t!("dialogs.session_menu.unpin_session") } else { crate::t!("dialogs.session_menu.pin_session") }, false, false)
            .on_press(move |app: &mut App| {
                app.toggle_session_pin(&pin_id);
                app.overlay = Overlay::None;
            }),
    );
    if !active {
        body = body.child(
            button(
                t,
                if archived { crate::t!("dialogs.session_menu.unarchive_session") } else { crate::t!("dialogs.session_menu.archive_session") },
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
            text(crate::t!("dialogs.session_menu.active_cannot_archive"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, crate::t!("dialogs.common.close"), true, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("session-menu-dialog", crate::t!("dialogs.session_menu.title"))
        .open(true)
        .modal(true)
        .width(360.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn edit_queued(app: &App, t: &Theme, _item: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.queued_edit, FONT_UI)
        .key("queued-edit")
        .label(crate::t!("dialogs.edit_queued.prompt_label"))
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
            text(crate::t!("dialogs.edit_queued.replaces_note"))
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, crate::t!("dialogs.common.remove"), false, false).on_press(
                |app: &mut App, tx: &mut rune::Tx| app.remove_queued(tx),
            ),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, crate::t!("dialogs.common.cancel"), false, false)
                        .on_press(|app: &mut App| app.overlay = Overlay::None),
                )
                .child(
                    button(t, crate::t!("dialogs.common.save"), true, false).on_press(
                        |app: &mut App, tx: &mut rune::Tx| app.save_queued_edit(tx),
                    ),
                ),
        );
    Dialog::new("queued-edit-dialog", crate::t!("dialogs.edit_queued.title"))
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

pub(super) fn rename_workspace(app: &App, t: &Theme, _id: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.workspace_rename_field, FONT_UI)
        .key("rename-workspace")
        .label(crate::t!("dialogs.rename_workspace.title_field"))
        .placeholder(crate::t!("dialogs.rename_workspace.title_field"), t.text_faint)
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
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, crate::t!("dialogs.common.rename"), true, false).on_press(|app: &mut App, tx: &mut rune::Tx| {
                app.save_workspace_rename(tx);
            }),
        );
    Dialog::new("rename-workspace-dialog", crate::t!("dialogs.rename_workspace.title"))
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn rename_session(app: &App, t: &Theme, _id: &str, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.rename_field, FONT_UI)
        .key("rename-session")
        .label(crate::t!("dialogs.rename_session.title_field"))
        .placeholder(crate::t!("dialogs.rename_session.title_field"), t.text_faint)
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
            text(crate::t!("dialogs.rename_session.resume_note"))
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
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            button(t, crate::t!("dialogs.common.rename"), true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.save_rename_session(tx);
                }),
        );
    Dialog::new("rename-session-dialog", crate::t!("dialogs.rename_session.title"))
        .open(true)
        .modal(true)
        .width(460.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
