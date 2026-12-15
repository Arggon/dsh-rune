use rune::{Cursor, El, TextEdit, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::app::environment_selection::ENVIRONMENT_HERO_ANCHOR;
use crate::theme::{
    CHIP_H, FONT_CAPTION, FONT_HERO, FONT_SMALL, FONT_UI, RADIUS_MD, Theme,
};
use crate::ui::dialogs::button;

fn starters() -> [&'static str; 3] {
    [
        crate::t!("empty.starter_explain"),
        crate::t!("empty.starter_fix"),
        crate::t!("empty.starter_review"),
    ]
}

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
        .border(crate::theme::HAIRLINE, t.hairline)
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

pub fn view(app: &App, t: &Theme, reduced_motion: bool) -> El {
    crate::ui::home_whale::note_view(true, reduced_motion);
    let ink = t.text;
    let blank_play = move |app: &mut App, _tx: &mut rune::Tx| {
        crate::ui::home_whale::play(app.now, ink, crate::ui::home_whale::reduced_motion());
    };
    let mut chips = col().w_full().max_w(560.0).gap(6.0);
    for starter in starters() {
        let prompt = starter.to_string();
        let copy = prompt.clone();
        chips = chips.child(
            row()
                .key(format!("starter-{starter}"))
                .w_full()
                .h(CHIP_H)
                .px(12.0)
                .center_y()
                .gap(8.0)
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(crate::theme::HAIRLINE, t.hairline)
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
                .transition(
                    rune::Transition::offset(0.0, 6.0)
                        .combined(rune::Transition::opacity()),
                )
                .transition_motion(
                    rune::Curve::tween(0.18, rune::Easing::EASE_OUT),
                    rune::Curve::tween(0.12, rune::Easing::EASE_IN),
                )
                .child(rune::icon(&icons::PROMPT, 14.0).color(t.accent_text))
                .child(text(starter).font(FONT_UI).color(t.text_secondary).grow(1.0)),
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
        .gap(14.0)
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
                .border(crate::theme::HAIRLINE, t.hairline)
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
    crate::ui::home_whale::redraw(t.text);
    page.child(crate::brand::whale(t.text, 64.0))
        .child(
            text(crate::t!("empty.brand_title"))
                .font(FONT_HERO)
                .color(t.text)
                .transition(
                    rune::Transition::offset(0.0, 8.0)
                        .combined(rune::Transition::opacity()),
                )
                .transition_motion(crate::theme::spring_reveal(), crate::theme::spring_settle()),
        )
        .child(
            text(subtitle)
                .font(FONT_SMALL)
                .color(t.text_tertiary)
                .max_w(560.0)
                .align(rune::Align::Center)
                .wrap(),
        )
        .child(chips)
        .child(env_chip)
        .child(row().pt(14.0).child(hint))
}
