//! Credential, feedback, and sign-out dialogs.

use rune::{El, col, row, text};
use rune_kit::Dialog;
use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

use super::button;

pub(super) fn credential(app: &App, t: &Theme, layer: &mut Vec<El>, reference: &str) {
    let input = rune::text_input(&app.credential_value, FONT_CODE)
        .key("credential-value")
        .w_full()
        .h(36.0)
        .secure()
        .color(t.text)
        .caret(t.accent, t.selected)
        .label(reference)
        .on_edit(|app: &mut App| &mut app.credential_value);
    let body = col()
        .w_full()
        .padding(20.0)
        .gap(8.0)
        .child(
            text(crate::t!("dialogs.credential.value_for", reference = reference))
                .font(FONT_SMALL)
                .color(t.text_faint),
        )
        .child(input)
        .child(
            text(crate::t!("dialogs.credential.host_once_note"))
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
            button(t, crate::t!("dialogs.common.save"), true, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.save_credential(tx)),
        );
    Dialog::new("credential-dialog", crate::t!("dialogs.credential.title", reference = reference))
        .open(true)
        .modal(true)
        .width(480.0)
        .fit()
        .body_scrollable(true)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

pub(super) fn feedback_dialog(app: &App, t: &Theme, rating: &str, layer: &mut Vec<El>) {
    let categories: &[(&str, &str)] = &[
        ("task-result", crate::t!("dialogs.feedback.category_task_result")),
        ("instruction-following", crate::t!("dialogs.feedback.category_instructions")),
        ("product-interaction", crate::t!("dialogs.feedback.category_interaction")),
        ("service-stability", crate::t!("dialogs.feedback.category_stability")),
        ("resource-cost", crate::t!("dialogs.feedback.category_cost")),
        ("security-privacy-permission", crate::t!("dialogs.feedback.category_security")),
        ("other", crate::t!("dialogs.feedback.category_other")),
    ];
    let note = rune::text_input(&app.feedback_note, FONT_UI)
        .key("feedback-note")
        .label(crate::t!("dialogs.feedback.note_label"))
        .placeholder(crate::t!("dialogs.feedback.details_placeholder"), t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(8.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.feedback_note);
    let label = if rating == "negative" {
        crate::t!("dialogs.feedback.negative_prompt")
    } else {
        crate::t!("dialogs.feedback.positive_prompt")
    };
    let mut body = col()
        .w_full()
        .padding(20.0)
        .gap(10.0)
        .child(text(label).font(FONT_UI_MED).color(t.text));
    let mut rows = Vec::new();
    for chunk in categories.chunks(4) {
        let mut row_el = row().w_full().gap(6.0);
        for (value, text_label) in chunk {
            let value = value.to_string();
            let selected = app.feedback_category.as_deref() == Some(value.as_str());
            let mut chip = button(t, text_label, selected, false);
            let value = value.clone();
            chip = chip.on_press(move |app: &mut App| {
                app.feedback_category = if app.feedback_category.as_deref() == Some(&value) {
                    None
                } else {
                    Some(value.clone())
                };
            });
            row_el = row_el.child(chip);
        }
        rows.push(row_el);
    }
    for row_el in rows {
        body = body.child(row_el);
    }
    body = body.child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(note),
    );
    let footer = row()
        .w_full()
        .padding(12.0)
        .justify_between()
        .child(
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, crate::t!("dialogs.feedback.skip_details"), false, false)
                        .on_press(|app: &mut App| app.submit_feedback(false)),
                )
                .child(
                    button(t, crate::t!("dialogs.feedback.save_feedback"), true, false)
                        .on_press(|app: &mut App| app.submit_feedback(true)),
                ),
        );
    Dialog::new("feedback-dialog", crate::t!("dialogs.feedback.title"))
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

pub(super) fn sign_out_account(t: &Theme, layer: &mut Vec<El>) {
    let body = col().w_full().padding(20.0).gap(8.0).child(
        text(crate::t!("dialogs.sign_out.body"))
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
        .child(button(t, crate::t!("dialogs.common.sign_out"), true, false).on_press(|app: &mut App| {
            app.sign_out_account();
            app.overlay = Overlay::None;
        }));
    Dialog::new("sign-out-account-dialog", crate::t!("dialogs.sign_out.title"))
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
