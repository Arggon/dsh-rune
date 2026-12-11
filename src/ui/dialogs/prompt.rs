//! Prompt editing, connector authorization, approval, and question dialogs.

use rune::{Cursor, El, col, el, row, text};
use rune_kit::Dialog;
use rune_theme_opencode::icons;
use crate::app::{App, Overlay, QuestionRequest};
use crate::model::{Item, Session};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_H3, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

use super::button;

pub(super) fn edit_prompt(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        rune::text_input(&app.prompt_edit, FONT_UI)
            .key("prompt-edit")
            .label(crate::t!("dialogs.edit_prompt.title"))
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(8.0)
            .w_full()
            .min_h(96.0)
            .wrap()
            .placeholder(crate::t!("dialogs.edit_prompt.placeholder"), t.text_faint)
            .on_edit(|app: &mut App| &mut app.prompt_edit),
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
            button(t, crate::t!("dialogs.edit_prompt.send_on_fork"), true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.submit_prompt_edit(tx)),
        );
    Dialog::new("edit-prompt-dialog", crate::t!("dialogs.edit_prompt.title"))
        .open(true)
        .modal(true)
        .width(620.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn connector_auth(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let Some(auth) = &app.connector_auth else {
        return;
    };
    let mut body = col().w_full().padding(20.0).gap(10.0);
    body = body.child(
        text(format!("{} · {}", auth.server, auth.phase))
            .font(FONT_SMALL)
            .color(t.text_tertiary),
    );
    if let Some(url) = &auth.url {
        body = body.child(
            text(url.clone())
                .font(FONT_SMALL)
                .color(t.text)
                .wrap(),
        );
    }
    if let Some(error) = &auth.error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    body = body.child(
        text(crate::t!("dialogs.connector_auth.browser_note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    );
    let can_cancel = !auth.attempt.is_empty();
    let mut footer = row().w_full().padding(12.0).justify_end().gap(8.0);
    footer = footer.child(
        button(t, crate::t!("dialogs.common.close"), false, false)
            .on_press(|app: &mut App| app.overlay = Overlay::None),
    );
    footer = footer.child(
        button(t, crate::t!("dialogs.common.sign_out"), false, false)
            .on_press(|app: &mut App| app.sign_out_connector()),
    );
    footer = footer.child(
        button(t, crate::t!("dialogs.connector_auth.cancel_attempt"), false, !can_cancel)
            .disabled(!can_cancel)
            .on_press(|app: &mut App| app.cancel_connector_auth()),
    );
    if auth.url.is_some() {
        footer = footer.child(
            button(t, crate::t!("dialogs.connector_auth.open_browser"), true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.open_connector_auth_url(tx);
                }),
        );
    }
    Dialog::new("connector-auth-dialog", crate::t!("dialogs.connector_auth.title"))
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

pub(super) fn approval(
    app: &App,
    t: &Theme,
    request: &crate::app::ApprovalRequest,
    layer: &mut Vec<El>,
) {
    let arguments = request
        .call_id
        .as_deref()
        .and_then(|call_id| tool_arguments(&app.session, call_id));
    let mut body = col().w_full().padding(20.0).gap(12.0);
    body = body.child(
        row()
            .gap(10.0)
            .center_y()
            .child(rune::icon(&icons::TERMINAL, 18.0).color(t.text_secondary))
            .child(
                col()
                    .gap(2.0)
                    .child(text(request.tool_name.clone()).font(FONT_UI_MED).color(t.text))
                    .child(text(crate::t!("dialogs.approval.wants_to_run_once")).font(FONT_CAPTION).color(t.text_faint)),
            ),
    );
    if let Some(reason) = &request.reason {
        body = body.child(text(reason.clone()).font(FONT_UI).color(t.text_secondary).wrap());
    }
    if let Some(arguments) = arguments {
        body = body.child(
            el()
                .w_full()
                .padding(12.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(
                    text(prettify(arguments))
                        .font(FONT_CODE)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    }
    body = body.child(
        row()
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .radius(RADIUS_MD)
            .fill(t.warning_bg)
            .child(rune::icon(&icons::WARNING, 14.0).color(t.warning))
            .child(
                text(crate::t!("dialogs.approval.allowing_note"))
                    .font(FONT_SMALL)
                    .color(t.warning)
                    .wrap(),
            ),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, crate::t!("dialogs.approval.reject"), false, false)
                .on_press(|app: &mut App| app.resolve_approval("rejected")),
        )
        .child(
            button(t, crate::t!("dialogs.approval.allow_once"), true, false)
                .on_press(|app: &mut App| app.resolve_approval("allowed-once")),
        );
    Dialog::new("approval-dialog", crate::t!("dialogs.approval.title"))
        .open(true)
        .modal(true)
        .width(520.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.resolve_approval("cancelled"))
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn question(t: &Theme, request: &QuestionRequest, layer: &mut Vec<El>) {
    let mut body = col().w_full().padding(20.0).gap(16.0);
    for (index, question) in request.questions.iter().enumerate() {
        let mut block = col().w_full().gap(6.0);
        block = block.child(text(question.question.clone()).font(FONT_H3).color(t.text));
        if let Some(detail) = &question.detail {
            block = block.child(
                text(detail.clone())
                    .font(FONT_SMALL)
                    .color(t.text_tertiary)
                    .wrap(),
            );
        }
        let mut options = col().w_full().gap(6.0).pt(4.0);
        for option in &question.options {
            let chosen = question.selected.iter().any(|label| label == &option.label);
            let qi = index;
            let label = option.label.clone();
            let mut option_row = row()
                .w_full()
                .padding(10.0)
                .gap(10.0)
                .radius(RADIUS_MD)
                .border(1.0, if chosen { t.accent } else { t.hairline })
                .fill(if chosen { t.selected } else { t.raised })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(option.label.clone())
                .focusable(true).press_on_return()
                .on_press(move |app: &mut App| {
                    if let Overlay::Question(open) = &mut app.overlay
                        && let Some(target) = open.questions.get_mut(qi) {
                            if target.multi {
                                if let Some(pos) =
                                    target.selected.iter().position(|selected| selected == &label)
                                {
                                    target.selected.remove(pos);
                                } else {
                                    target.selected.push(label.clone());
                                }
                            } else {
                                target.selected = vec![label.clone()];
                            }
                        }
                })
                .child(
                    el()
                        .size(14.0, 14.0)
                        .radius(7.0)
                        .border(1.0, if chosen { t.accent } else { t.hairline_strong })
                        .center()
                        .child(if chosen {
                            el().size(6.0, 6.0).radius(3.0).fill(t.accent)
                        } else {
                            el()
                        }),
                )
                .child(
                    col()
                        .grow(1.0)
                        .gap(1.0)
                        .child(text(option.label.clone()).font(FONT_UI).color(t.text))
                        .child(
                            text(
                                option
                                    .description
                                    .clone()
                                    .unwrap_or_else(|| " ".to_string()),
                            )
                            .font(FONT_SMALL)
                            .color(t.text_faint)
                            .wrap(),
                        ),
                );
            option_row = option_row.child(if chosen {
                rune::icon(&icons::CHECK, 14.0).color(t.accent)
            } else {
                el().size(14.0, 14.0)
            });
            options = options.child(option_row);
        }
        body = body.child(block.child(options));
    }
    let complete = request.questions.iter().all(|question| !question.selected.is_empty());
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.cancel_questions()),
        )
        .child(
            button(t, crate::t!("dialogs.question.submit"), true, !complete)
                .disabled(!complete)
                .on_press(|app: &mut App| app.submit_questions()),
        );
    let title = request
        .questions
        .first()
        .and_then(|question| question.header.clone())
        .unwrap_or_else(|| crate::t!("dialogs.question.fallback_title").to_string());
    Dialog::new("question-dialog", title)
        .open(true)
        .modal(true)
        .width(560.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.cancel_questions())
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn tool_arguments<'a>(session: &'a Session, call_id: &str) -> Option<&'a str> {
    for turn in &session.turns {
        for item in &turn.items {
            if let Item::Tool {
                call_id: id,
                arguments,
                ..
            } = item
                && id == call_id {
                    return Some(arguments);
                }
        }
    }
    None
}

fn prettify(arguments: &str) -> String {
    serde_json::from_str::<serde_json::Value>(arguments)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| arguments.to_string())
}
