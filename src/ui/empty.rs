//! Empty state: whale, wordmark, and starter prompts.

use rune::{Cursor, El, TextEdit, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::app::environment_selection::ENVIRONMENT_HERO_ANCHOR;
use crate::theme::{FONT_CAPTION, FONT_DISPLAY, FONT_SMALL, FONT_UI, RADIUS_MD, RHYTHM_M, Theme};
use crate::ui::dialogs::button;

fn starters() -> [&'static str; 3] {
    [
        crate::t!("empty.starter_explain"),
        crate::t!("empty.starter_fix"),
        crate::t!("empty.starter_review"),
    ]
}

/// New-session hero mount (`conversation.hero.options`): environment chip
/// below the starter prompts. Hidden once hosts are known empty with no
/// queued pick (same gating as the composer chip); the initial Unknown
/// window keeps it as the fetch entry point.
fn environment_chip(app: &App, t: &Theme) -> El {
    if !app.environment_hero_visible() {
        return el().size(0.0, 0.0);
    }
    let open = matches!(app.overlay, crate::app::Overlay::EnvironmentMenu)
        && app.environment_store.menu_anchor == ENVIRONMENT_HERO_ANCHOR;
    let label = app.environment_chip_label();
    let shown = if label.is_empty() {
        crate::t!("dialogs.environment.use_local").to_string()
    } else {
        label
    };
    row()
        .key(ENVIRONMENT_HERO_ANCHOR)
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
        .label(crate::t!("composer.environment_label"))
        .expanded(open)
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App, tx: &mut rune::Tx| {
            app.toggle_environment_menu_at(tx, ENVIRONMENT_HERO_ANCHOR);
            if matches!(app.overlay, crate::app::Overlay::EnvironmentMenu) {
                tx.focus("environment-cwd", true);
            }
        })
        .child(rune::icon(&icons::TERMINAL, 14.0).color(t.text_faint))
        .child(
            text(shown)
                .font(FONT_UI)
                .color(t.text_secondary)
                .single_line()
                .truncate(),
        )
}

/// The first-run view inside the content card.
///
/// The home whale canvas layers behind the centered content (Web parity:
/// transparent at rest, blank-click replay). Blank space is the page itself:
/// chips and buttons own their presses, so only clicks landing on the page
/// background reach `on_press` here. `reduced_motion` is the runtime preference
/// from the view's `Cx`; the whale refuses to play under it (Web parity).
pub fn view(app: &App, t: &Theme, reduced_motion: bool) -> El {
    crate::ui::home_whale::note_view(true, reduced_motion);
    let ink = t.text;
    let blank_play = move |app: &mut App, _tx: &mut rune::Tx| {
        crate::ui::home_whale::play(app.now, ink, crate::ui::home_whale::reduced_motion());
    };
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
    // Focusable + labeled so the blank press is keyboard-reachable too; the
    // whale itself is decorative (aria-hidden in Web), this only gates play.
    let mut page = col()
        .key("empty-state")
        .w_full()
        .h_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(RHYTHM_M)
        .focusable(true)
        .label(crate::t!("empty.brand_title"))
        .press_on_return()
        .on_press(blank_play)
        .child(crate::ui::home_whale::layer(t.text));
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
    let env_chip = environment_chip(app, t);
    // Theme switch: the canvas takes the theme's text ink (Web palette redraw).
    crate::ui::home_whale::redraw(t.text);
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
        .child(row().pt(6.0).child(env_chip))
        .child(row().pt(18.0).child(hint))
}
