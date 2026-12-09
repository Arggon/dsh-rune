//! Attachment and file editor dialogs.

use rune::{El, col, row, text};
use rune_kit::Dialog;
use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, RADIUS_MD, Theme};

use super::button;

pub(super) fn attach_file(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.attach_file_path, FONT_UI)
        .key("attach-file")
        .label("File path")
        .placeholder("/home/me/report.pdf", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.attach_file_path);
    let mut body = col()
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
            text("The file is uploaded to the Host and sent as a durable file handle.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    if let Some(error) = &app.attach_file_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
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
            button(t, "Upload", true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.attach_file(tx)),
        );
    Dialog::new("attach-file-dialog", "Attach file")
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

pub(super) fn attach_image(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.attachment_path, FONT_UI)
        .key("attach-image")
        .label("Image path")
        .placeholder("/home/me/picture.png", t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.attachment_path);
    let mut body = col()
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
            text("Images are inlined into the next prompt and shared with the session.")
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    if let Some(error) = &app.attachment_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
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
            button(t, "Attach", true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.attach_image(tx)),
        );
    Dialog::new("attach-image-dialog", "Attach image")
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

pub(super) fn file_editor(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let path = app.file_editor_path.clone().unwrap_or_default();
    let input = rune::text_input(&app.file_editor, FONT_CODE)
        .key("file-editor")
        .label("File contents")
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(10.0)
        .w_full()
        .min_h(420.0)
        .on_edit(|app: &mut App| &mut app.file_editor);
    let mut body = col().w_full().padding(20.0).gap(8.0).child(
        text(path)
            .font(FONT_CODE)
            .color(t.text_tertiary)
            .single_line()
            .truncate(),
    );
    body = body.child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(input),
    );
    if let Some(error) = &app.file_editor_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    body = body.child(
        text("Ctrl+S saves. Saves replace the file in place after a workspace path check.")
            .font(FONT_CAPTION)
            .color(t.text_faint),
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
            button(t, "Save", true, false).on_press(|app: &mut App, tx: &mut rune::Tx| {
                app.save_file_editor(tx);
            }),
        );
    Dialog::new("file-editor-dialog", "Edit file")
        .open(true)
        .modal(true)
        .width(760.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
