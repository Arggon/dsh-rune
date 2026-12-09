//! Empty state: whale, wordmark, and starter prompts.

use rune::{Cursor, El, TextEdit, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::ui::dialogs::button;
use crate::theme::{
    FONT_CAPTION, FONT_DISPLAY, FONT_SMALL, FONT_UI, RADIUS_MD, RHYTHM_M, Theme,
};

const STARTERS: &[&str] = &[
    "Explain this repository",
    "Fix a failing test",
    "Review my uncommitted changes",
];

/// The first-run view inside the content card.
pub fn view(app: &App, t: &Theme) -> El {
    let mut chips = row().wrap().justify_center().gap(8.0);
    for starter in STARTERS {
        let prompt = (*starter).to_string();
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
                .focusable(true).press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.draft = TextEdit::new(copy.clone());
                    tx.focus("composer", true);
                })
                .child(rune::icon(&icons::PROMPT, 14.0).color(t.text_faint))
                .child(text(*starter).font(FONT_UI).color(t.text_secondary)),
        );
    }
    let offline = matches!(app.phase, crate::app::RuntimePhase::Failed { .. });
    let subtitle = if offline {
        "The runtime is offline. Open settings to see what happened, then reconnect."
    } else {
        "Ask, plan, or hand over a change. Your workspace is the session's working directory."
    };
    let hint = row()
        .gap(6.0)
        .child(rune::icon(&icons::TERMINAL, 13.0).color(t.text_faint))
        .child(
            text("Built on DeepSeek Harness · drawn with Rune")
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
                    text("Welcome to DSH Rune")
                        .font(FONT_UI)
                        .color(t.text),
                )
                .child(
                    text("Ctrl+K opens attach options, Ctrl+Enter sends, right-click a session for actions, and Extensions browses installed plugins, connectors, and skills.")
                        .font(FONT_CAPTION)
                        .color(t.text_secondary)
                        .wrap(),
                )
                .child(
                    row().justify_end().child(
                        button(t, "Got it", false, false)
                            .on_press(|app: &mut App| app.dismiss_onboarding()),
                    ),
                ),
        );
    }
    page
        .child(crate::brand::whale(t.text, 42.0))
        .child(text("DSH Rune").font(FONT_DISPLAY).color(t.text))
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
