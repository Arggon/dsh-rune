//! Empty state: whale, wordmark, and starter prompts.

use rune::{Cursor, El, TextEdit, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_DISPLAY, FONT_SMALL, FONT_UI, RADIUS_MD, RHYTHM_M, Theme};
use crate::ui::dialogs::button;

fn starters() -> [&'static str; 3] {
    [
        crate::t!("empty.starter_explain"),
        crate::t!("empty.starter_fix"),
        crate::t!("empty.starter_review"),
    ]
}

/// The first-run view inside the content card.
pub fn view(app: &App, t: &Theme) -> El {
    let mut chips = row().wrap().justify_center().gap(8.0);
    for starter in starters() {
        let prompt = starter.to_string();
        let copy = prompt.clone();
        chips = chips.child(
            row()
                .h(30.0)
                .px(10.0)
                .center_y()
                .gap(6.0)
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(prompt)
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.draft = TextEdit::new(copy.clone());
                    tx.focus("composer", true);
                })
                .child(rune::icon(&icons::PROMPT, 14.0).color(t.text_faint))
                .child(text(starter).font(FONT_UI).color(t.text_secondary)),
        );
    }
    let offline = matches!(app.phase, crate::app::RuntimePhase::Failed { .. });
    let subtitle = if offline {
        crate::t!("empty.offline_subtitle")
    } else {
        crate::t!("empty.online_subtitle")
    };
    let hint = row()
        .gap(6.0)
        .child(rune::icon(&icons::TERMINAL, 13.0).color(t.text_faint))
        .child(
            text(crate::t!("dialogs.about.built_with"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    let mut page = col()
        .key("empty-state")
        .w_full()
        .h_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(RHYTHM_M);
    if !app.session_state.onboarding_done {
        page = page.child(
            col()
                .max_w(520.0)
                .gap(6.0)
                .padding(12.0)
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .child(
                    text(crate::t!("empty.welcome_title"))
                        .font(FONT_UI)
                        .color(t.text),
                )
                .child(
                    text(crate::t!("empty.welcome_body"))
                        .font(FONT_CAPTION)
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(
                    row().justify_end().child(
                        button(t, crate::t!("empty.got_it"), false, false)
                            .on_press(|app: &mut App| app.dismiss_onboarding()),
                    ),
                ),
        );
    }
    page.child(crate::brand::whale(t.text, 42.0))
        .child(
            text(crate::t!("empty.brand_title"))
                .font(FONT_DISPLAY)
                .color(t.text),
        )
        .child(
            text(subtitle)
                .font(FONT_SMALL)
                .color(t.text_tertiary)
                .max_w(420.0)
                .align(rune::Align::Center),
        )
        .child(row().pt(6.0).child(chips))
        .child(row().pt(18.0).child(hint))
}
