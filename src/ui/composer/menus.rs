use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use super::*;

pub(super) fn command_menu(app: &App, t: &Theme) -> Option<El> {
    let matches = app.matching_commands();
    if matches.is_empty() {
        return None;
    }
    let mut menu = col().w_full().gap(1.0);
    for command in matches {
        let name = command.name.clone();
        let hint = command
            .hint
            .clone()
            .map(|hint| format!(" {hint}"))
            .unwrap_or_default();
        menu = menu.child(
            row()
                .key(format!("command-{}", command.name))
                .w_full()
                .min_h(30.0)
                .px(8.0)
                .gap(8.0)
                .radius(5.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("option")
                .label(format!("/{}{}", command.name, hint))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut Tx| {
                    app.complete_command(&name, tx);
                })
                .child(
                    text(format!("/{}", command.name))
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(hint)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        );
    }
    Some(
        col()
            .w_full()
            .padding(4.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(menu),
    )
}

pub(super) fn reference_menu(app: &App, t: &Theme) -> Option<El> {
    let matches = app.matching_files();
    if matches.is_empty() {
        return None;
    }
    let mut menu = col().w_full().gap(1.0);
    for file in matches {
        let relative = file.relative.clone();
        let preview_path = file.relative.clone();
        let label = format!("@{}", file.relative);
        menu = menu.child(
            row()
                .key(format!("reference-{}", file.relative))
                .w_full()
                .min_h(30.0)
                .px(8.0)
                .gap(8.0)
                .radius(5.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("option")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut Tx| {
                    app.complete_reference(&relative, tx);
                })
                .child(
                    text(label)
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(crate::t!("composer.size_b", bytes = file.bytes))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(el().grow(1.0))
                .child(
                    el().key(format!("reference-preview-{}", file.relative))
                        .h(22.0)
                        .px(7.0)
                        .center()
                        .radius(4.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("composer.preview_label", path = file.relative))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App| {
                            app.inspector_open = true;
                            app.open_file(&preview_path);
                        })
                        .child(
                            text(crate::t!("composer.preview"))
                                .font(FONT_CAPTION)
                                .color(t.accent_text),
                        ),
                ),
        );
    }
    Some(
        col()
            .w_full()
            .padding(4.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(menu),
    )
}

pub(super) fn attachment_chip(app: &App, t: &Theme, tier: ComposerTier) -> El {
    if app.attachments.is_empty() {
        return el().key("composer-attachments");
    }
    let mut bar = row()
        .key("composer-attachments")
        .w_full()
        .gap(4.0)
        .center_y()
        .flex_wrap();
    for (index, staged) in app.attachments.iter().enumerate() {
        let (name, bytes) = match staged {
            crate::app::StagedAttachment::Image(image) => (image.name.clone(), None),
            crate::app::StagedAttachment::File(file) => (file.name.clone(), Some(file.bytes)),
        };
        bar = bar.child(
            row()
                .key(format!("composer-attachment-{index}"))
                .h(24.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(6.0)
                .border(1.0, t.hairline_weak)
                .fill(t.panel)
                .child(rune::icon(&icons::CLOUD_UPLOAD, 12.0).color(t.accent))
                .child(
                    text(name)
                        .font(FONT_CAPTION)
                        .color(t.text_secondary)
                        .min_w(0.0)
                        .max_w(match tier {
                            ComposerTier::Full => 140.0,
                            ComposerTier::Reduced => 110.0,
                            ComposerTier::Narrow => 80.0,
                            ComposerTier::Minimal => 56.0,
                        })
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(
                        bytes
                            .map(|bytes| format!(" · {}", size_label(bytes)))
                            .unwrap_or_default(),
                    )
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
                )
                .child(
                    el().key(format!("composer-attachment-remove-{index}"))
                        .size(16.0, 16.0)
                        .center()
                        .radius(3.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("composer.remove_attachment_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut Tx| {
                            app.remove_attachment(index, tx)
                        })
                        .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    bar
}

/// Compact comment box for a pending element pick: the picked element
/// chip (short human summary only), a one-line field, and Add/Cancel.
/// `None` when no pick is pending, so the caller adds it conditionally.
pub(super) fn element_comment_box(app: &App, t: &Theme) -> Option<El> {
    if !app.element_picker_comment_open() {
        return None;
    }
    let short = app.picker_pending_short().unwrap_or_default();
    let chip_part = row()
        .min_w(0.0)
        .shrink()
        .center_y()
        .gap(6.0)
        .child(rune::icon(&icons::SELECT_ELEMENT, 14.0).color(t.accent_text))
        .child(
            text(short.to_string())
                .font(FONT_CAPTION)
                .color(t.text_secondary)
                .min_w(0.0)
                .max_w(180.0)
                .single_line()
                .truncate(),
        );
    let field = rune::text_input(&app.element_picker.comment, FONT_SMALL)
        .key("element-picker-comment")
        .label(crate::t!("element_picker.comment_label"))
        .placeholder(
            crate::t!("element_picker.comment_placeholder"),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .single_line()
        .grow(1.0)
        .min_w(0.0)
        .on_edit(|app: &mut App| app.element_picker.comment_edit())
        .on_submit(|app: &mut App, tx: &mut Tx| {
            app.confirm_element_comment(tx);
        });
    let add = el()
        .key("element-picker-comment-add")
        .h(24.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .fill(t.accent)
        .hover(t.accent_hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("element_picker.comment_add"))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App, tx: &mut Tx| {
            app.confirm_element_comment(tx);
        })
        .child(
            text(crate::t!("element_picker.comment_add"))
                .font(FONT_CAPTION)
                .color(t.on_accent),
        );
    let cancel = el()
        .key("element-picker-comment-cancel")
        .h(24.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("element_picker.comment_cancel"))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App, tx: &mut Tx| {
            app.cancel_element_comment(tx);
        })
        .child(
            text(crate::t!("element_picker.comment_cancel"))
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        );
    Some(
        row()
            .key("element-picker-comment-box")
            .w_full()
            .px(8.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_MD)
            .fill(t.panel)
            .border(1.0, t.hairline_weak)
            .label(crate::t!("element_picker.comment_label"))
            .child(chip_part)
            .child(field)
            .child(add)
            .child(cancel),
    )
}

/// Atomic quote pills above the composer text (Web `QuotePreview`
/// removable variant): one capped preview per validated draft span,
/// whole-span removal per pill. The quoted block stays in the draft
/// text (and on the wire verbatim); the pill only annotates it.
pub(super) fn quote_pills(app: &App, t: &Theme, tier: ComposerTier) -> El {
    let quotes = app.live_draft_quotes();
    if quotes.is_empty() {
        return el().key("composer-quotes");
    }
    let mut bar = row()
        .key("composer-quotes")
        .w_full()
        .gap(4.0)
        .center_y()
        .flex_wrap();
    for (index, quote) in quotes.iter().enumerate() {
        let preview = quote.preview();
        bar = bar.child(
            row()
                .key(format!("composer-quote-{index}"))
                .h(24.0)
                .px(6.0)
                .gap(4.0)
                .center_y()
                .radius(6.0)
                .border(1.0, t.hairline_weak)
                .fill(t.panel)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("composer.quote_label"))
                .focusable(true)
                .press_on_return()
                .on_press(|_app: &mut App, tx: &mut Tx| tx.focus("composer", true))
                .child(text("“").font(FONT_CAPTION).color(t.accent))
                .child(
                    text(preview)
                        .font(FONT_CAPTION)
                        .color(t.text_secondary)
                        .min_w(0.0)
                        .max_w(match tier {
                            ComposerTier::Full => 160.0,
                            ComposerTier::Reduced => 128.0,
                            ComposerTier::Narrow => 96.0,
                            ComposerTier::Minimal => 64.0,
                        })
                        .single_line()
                        .truncate(),
                )
                .child(
                    el().key(format!("composer-quote-remove-{index}"))
                        .size(16.0, 16.0)
                        .center()
                        .radius(3.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(crate::t!("composer.remove_quote_label"))
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App, tx: &mut Tx| {
                            app.remove_draft_quote(index, tx)
                        })
                        .child(text("×").font(FONT_CAPTION).color(t.text_faint)),
                ),
        );
    }
    bar
}
