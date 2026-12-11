//! Pull request, diff, and market detail dialogs.

use rune::{Cursor, El, ScrollSpec, col, row, text};
use rune_kit::Dialog;
use crate::app::{App, Overlay};
use crate::theme::{FONT_CODE, FONT_SMALL, FONT_UI, Theme};

use super::button;

pub(super) fn confirm_hunk(
    app: &App,
    t: &Theme,
    layer: &mut Vec<El>,
    path: &str,
    hunk: Option<usize>,
    op: crate::hunk::HunkOp,
) {
    let target = match hunk {
        Some(index) => crate::t!("dialogs.confirm_hunk.hunk_target", index = index + 1),
        None => crate::t!("dialogs.confirm_hunk.all_hunks").to_string(),
    };
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(text(crate::t!("dialogs.confirm_hunk.question", op = op.label(), target = target)).font(FONT_SMALL).color(t.text).wrap())
        .child(text(path.to_string()).font(FONT_CODE).color(t.text_faint).wrap())
        .child(
            text(crate::t!("dialogs.confirm_hunk.write_note", op = op.label()))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
        );
    if let Some(error) = &app.hunk_error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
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
            button(t, op.label(), true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.confirm_hunk_op(tx)),
        );
    Dialog::new("confirm-hunk-dialog", crate::t!("dialogs.confirm_hunk.title", op = op.label(), target = target))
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

pub(super) fn pr_inline(app: &App, t: &Theme, layer: &mut Vec<El>, number: u64) {
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            text(crate::t!("dialogs.pr_inline.heading", number = number))
                .font(FONT_SMALL)
                .color(t.text_faint),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text_input(&app.pr_inline_path, FONT_CODE)
                        .key("pr-inline-path")
                        .grow(1.0)
                        .h(32.0)
                        .color(t.text)
                        .caret(t.accent, t.selected)
                        .placeholder(crate::t!("dialogs.pr_inline.path_placeholder"), t.text_faint)
                        .on_edit(|app: &mut App| &mut app.pr_inline_path),
                )
                .child(
                    rune::text_input(&app.pr_inline_line, FONT_CODE)
                        .key("pr-inline-line")
                        .w(80.0)
                        .h(32.0)
                        .color(t.text)
                        .caret(t.accent, t.selected)
                        .placeholder(crate::t!("dialogs.pr_inline.line_placeholder"), t.text_faint)
                        .on_edit(|app: &mut App| &mut app.pr_inline_line),
                ),
        )
        .child(
            rune::text_input(&app.pr_inline_body, FONT_UI)
                .key("pr-inline-body")
                .w_full()
                .min_h(100.0)
                .wrap()
                .color(t.text)
                .caret(t.accent, t.selected)
                .placeholder(crate::t!("dialogs.pr_inline.body_placeholder"), t.text_faint)
                .on_edit(|app: &mut App| &mut app.pr_inline_body),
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
            button(t, crate::t!("dialogs.pr_inline.comment_button"), true, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.submit_pr_inline(number, tx);
                },
            ),
        );
    Dialog::new("pr-inline-dialog", crate::t!("dialogs.pr_inline.title"))
        .open(true)
        .modal(true)
        .width(660.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn pr_review(app: &App, t: &Theme, layer: &mut Vec<El>, number: u64, approve: bool) {
    let body = if approve {
        col().w_full().padding(20.0).child(
            text(crate::t!("dialogs.pr_review.approve_question", number = number))
                .font(FONT_SMALL)
                .color(t.text)
                .wrap(),
        )
    } else {
        col()
            .w_full()
            .padding(20.0)
            .gap(8.0)
            .child(
                text(crate::t!("dialogs.pr_review.comment_heading", number = number))
                    .font(FONT_SMALL)
                    .color(t.text_faint),
            )
            .child(
                rune::text_input(&app.pr_review_body, FONT_UI)
                    .key("pr-review-body")
                    .w_full()
                    .min_h(120.0)
                    .wrap()
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .placeholder(crate::t!("dialogs.pr_review.body_placeholder"), t.text_faint)
                    .on_edit(|app: &mut App| &mut app.pr_review_body),
            )
    };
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
            button(t, if approve { crate::t!("dialogs.pr_review.approve_button") } else { crate::t!("dialogs.pr_review.comment_button") }, true, false)
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.submit_pr_review(number, approve, tx);
                }),
        );
    Dialog::new(
        "pr-review-dialog",
        if approve {
            crate::t!("dialogs.pr_review.approve_title")
        } else {
            crate::t!("dialogs.pr_review.comment_title")
        },
    )
    .open(true)
    .modal(true)
    .width(560.0)
    .fit()
    .body_scrollable(true)
    .close_button(false)
    .on_close(|app: &mut App| app.overlay = Overlay::None)
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

pub(super) fn pull_diff(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let number = app.pr_diff_number.unwrap_or_default();
    let content = if let Some(error) = &app.pr_diff_error {
        text(error.clone()).font(FONT_SMALL).color(t.danger).wrap()
    } else if let Some(diff) = &app.pr_diff {
        let mut lines = col().w_full().gap(0.0);
        for line in crate::review::pull_diff_lines(diff) {
            let color = match line.kind {
                crate::review::PullLineKind::Added => t.success,
                crate::review::PullLineKind::Removed => t.danger,
                crate::review::PullLineKind::Header => t.text_faint,
                crate::review::PullLineKind::Context => t.text_secondary,
            };
            let mut row_el = row()
                .w_full()
                .gap(8.0)
                .px(4.0)
                .child(
                    text(
                        line.line
                            .map(|number| number.to_string())
                            .unwrap_or_default(),
                    )
                    .font(FONT_CODE)
                    .color(t.text_faint)
                    .w(32.0),
                )
                .child(
                    text(line.text.clone())
                        .font(FONT_CODE)
                        .color(color)
                        .wrap_anywhere(),
                );
            if line.kind == crate::review::PullLineKind::Added
                && let (Some(path), Some(line_number)) = (line.path.clone(), line.line)
            {
                row_el = row_el
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("dialogs.pull_diff.comment_on_line"))
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_pr_inline_at(number, &path, line_number, tx);
                    });
            }
            lines = lines.child(row_el);
        }
        lines
    } else {
        text(crate::t!("dialogs.pull_diff.loading")).font(FONT_SMALL).color(t.text_faint)
    };
    let body = col()
        .w_full()
        .padding(16.0)
        .max_h(560.0)
        .scroll(ScrollSpec::default())
        .child(content);
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, crate::t!("dialogs.common.close"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("pull-diff-dialog", crate::t!("dialogs.pull_diff.title", number = number))
        .open(true)
        .modal(true)
        .width(900.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn market_detail(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let (title, body) = match &app.market_detail {
        Some(detail) => (
            format!("{} · {}", detail.name, detail.origin),
            col()
                .w_full()
                .padding(20.0)
                .gap(8.0)
                .max_h(520.0)
                .scroll(ScrollSpec::default())
                .child(
                    rune_kit::Markdown::new(detail.markdown.clone())
                        .selectable(true)
                        .wrap_anywhere(true)
                        .build(t.kit()),
                ),
        ),
        None => (
            crate::t!("dialogs.market_detail.fallback_title").to_string(),
            col()
                .w_full()
                .padding(24.0)
                .child(text(crate::t!("dialogs.market_detail.reading")).font(FONT_SMALL).color(t.text_faint)),
        ),
    };
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .child(
            button(t, crate::t!("dialogs.common.close"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    Dialog::new("market-detail-dialog", &title)
        .open(true)
        .modal(true)
        .width(760.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}
