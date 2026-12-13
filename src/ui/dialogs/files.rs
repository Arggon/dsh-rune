//! Attachment and file editor dialogs.

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, RADIUS_MD, Theme};
use rune::{Cursor, El, col, row, text};
use rune_theme_opencode::icons;

use super::{button, field_row, modal, text_field_dialog_body};

pub(super) fn attach_chooser(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let mut body = col().w_full().padding(8.0).gap(2.0);
    body = body
        .child(attach_row(
            t,
            &icons::CLOUD_UPLOAD,
            crate::t!("dialogs.attach_chooser.attach_image"),
            crate::t!("dialogs.attach_chooser.attach_image_detail"),
            |app: &mut App, tx: &mut rune::Tx| {
                app.attachment_error = None;
                app.overlay = Overlay::AttachImage;
                tx.focus("attach-image", true);
            },
        ))
        .child(attach_row(
            t,
            &icons::CLOUD_UPLOAD,
            crate::t!("dialogs.attach_chooser.attach_file"),
            crate::t!("dialogs.attach_chooser.attach_file_detail"),
            |app: &mut App, tx: &mut rune::Tx| {
                app.attach_file_error = None;
                app.overlay = Overlay::AttachFile;
                tx.focus("attach-file", true);
            },
        ))
        .child(attach_row(
            t,
            &icons::FOLDER,
            crate::t!("dialogs.attach_chooser.workspace_reference"),
            crate::t!("dialogs.attach_chooser.workspace_reference_detail"),
            |app: &mut App, tx: &mut rune::Tx| app.compose_reference(tx),
        ));
    // DeepSeek chat import needs the hosted HTTP upload route, which
    // only exists in remote mode; locally the row stays hidden (the
    // browser mirror hides the trigger entirely when the Peer may not
    // import). The progress/error line rides under the rows while the
    // chooser stays open.
    if app.remote_origin.is_some() {
        body = body.child(attach_row(
            t,
            &icons::CLOUD_UPLOAD,
            crate::t!("dialogs.attach_chooser.import_chat"),
            crate::t!("dialogs.attach_chooser.import_chat_detail"),
            |app: &mut App, tx: &mut rune::Tx| app.pick_chat_import_archive(tx),
        ));
        if let Some(state) = &app.chat_import.progress {
            let line = match state {
                crate::app::actions::chat_import::ChatImportProgress::Uploading => {
                    crate::t!("dialogs.attach_chooser.import_progress_uploading").to_string()
                }
                crate::app::actions::chat_import::ChatImportProgress::Reading => {
                    crate::t!("dialogs.attach_chooser.import_progress_reading").to_string()
                }
                crate::app::actions::chat_import::ChatImportProgress::Importing { done, total } => {
                    crate::t!(
                        "dialogs.attach_chooser.import_progress_importing",
                        done = done,
                        total = total
                    )
                }
            };
            body = body.child(
                text(line.to_string())
                    .font(FONT_SMALL)
                    .color(t.text_tertiary),
            );
        }
        if let Some(error) = &app.chat_import.error {
            body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
        }
    }
    let footer = row().w_full().padding(12.0).justify_end().child(
        button(t, crate::t!("dialogs.common.close"), false, false)
            .on_press(|app: &mut App| app.overlay = Overlay::None),
    );
    let _ = app;
    modal(
        "attach-chooser-dialog",
        crate::t!("dialogs.attach_chooser.title"),
        460.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

fn attach_row(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &str,
    detail: &str,
    action: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    row()
        .w_full()
        .padding(9.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_MD)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(action)
        .child(
            row()
                .size(26.0, 26.0)
                .center()
                .radius(6.0)
                .fill(t.code_bg)
                .child(rune::icon(icon, 14.0).color(t.text_tertiary)),
        )
        .child(
            col()
                .grow(1.0)
                .gap(1.0)
                .child(text(label.to_string()).font(FONT_UI).color(t.text))
                .child(
                    text(detail.to_string())
                        .font(FONT_SMALL)
                        .color(t.text_faint),
                ),
        )
        .child(rune::icon(&icons::CHEVRON_RIGHT, 12.0).color(t.text_faint))
}

pub(super) fn attach_file(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.attach_file_path, FONT_UI)
        .key("attach-file")
        .label(crate::t!("dialogs.attach_file.path_label"))
        .placeholder(
            crate::t!("dialogs.attach_file.path_placeholder"),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.attach_file_path);
    let body = text_field_dialog_body(
        t,
        field,
        Some(crate::t!("dialogs.attach_file.upload_note")),
        app.attach_file_error.as_deref(),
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
            button(t, crate::t!("dialogs.common.browse"), false, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.pick_attach_files(tx)),
        )
        .child(
            button(
                t,
                crate::t!("dialogs.attach_file.upload_button"),
                true,
                false,
            )
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.attach_file(tx)),
        );
    modal(
        "attach-file-dialog",
        crate::t!("dialogs.attach_file.title"),
        520.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

pub(super) fn attach_image(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let field = rune::text_input(&app.attachment_path, FONT_UI)
        .key("attach-image")
        .label(crate::t!("dialogs.attach_image.path_label"))
        .placeholder(
            crate::t!("dialogs.attach_image.path_placeholder"),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.attachment_path);
    let body = text_field_dialog_body(
        t,
        field,
        Some(crate::t!("dialogs.attach_image.inline_note")),
        app.attachment_error.as_deref(),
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
            button(t, crate::t!("dialogs.common.browse"), false, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.pick_attach_image(tx)),
        )
        .child(
            button(
                t,
                crate::t!("dialogs.attach_image.attach_button"),
                true,
                false,
            )
            .on_press(|app: &mut App, tx: &mut rune::Tx| app.attach_image(tx)),
        );
    modal(
        "attach-image-dialog",
        crate::t!("dialogs.attach_image.title"),
        520.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

pub(super) fn file_editor(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let path = app.file_editor_path.clone().unwrap_or_default();
    let input = rune::text_input(&app.file_editor, FONT_CODE)
        .key("file-editor")
        .label(crate::t!("dialogs.file_editor.contents_label"))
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
    body = body.child(field_row(t, input));
    if let Some(error) = &app.file_editor_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    body = body.child(
        text(crate::t!("dialogs.file_editor.ctrl_s_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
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
            button(t, crate::t!("dialogs.common.save"), true, false).on_press(
                |app: &mut App, tx: &mut rune::Tx| {
                    app.save_file_editor(tx);
                },
            ),
        );
    modal(
        "file-editor-dialog",
        crate::t!("dialogs.file_editor.title"),
        760.0,
    )
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}
