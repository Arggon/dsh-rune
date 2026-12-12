//! Bots tab: IM connector bots with per-bot readiness checks and the
//! credential write actions (add, edit, replace secret, remove).

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::app::im_bots::{ImBot, ImBotReadiness, ImBotState, ImBotsStatus};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

pub(super) fn subtitle(app: &App) -> String {
    match app.im_bots.status {
        ImBotsStatus::Loading => crate::t!("extensions.bots.reading").to_string(),
        ImBotsStatus::Ready => {
            if app.im_bots.bots.len() == 1 {
                crate::t!(
                    "extensions.bots.subtitle_one",
                    count = app.im_bots.bots.len()
                )
            } else {
                crate::t!(
                    "extensions.bots.subtitle_many",
                    count = app.im_bots.bots.len()
                )
            }
        }
        ImBotsStatus::Unavailable => crate::t!("extensions.bots.unavailable").to_string(),
        ImBotsStatus::Idle => crate::t!("extensions.bots.not_loaded").to_string(),
    }
}

pub(super) fn actions(app: &App, t: &Theme) -> Vec<El> {
    let can_add = app.im_bots.status == ImBotsStatus::Ready && !app.im_bots.platforms.is_empty();
    let mut actions = vec![panel::action(
        t,
        &icons::REFRESH,
        crate::t!("panel.refresh"),
        |app: &mut App| app.refresh_im_bots(),
    )];
    if can_add {
        actions.push(panel::action_tx(
            t,
            &icons::PLUS,
            crate::t!("extensions.bots.add"),
            |app: &mut App, tx: &mut Tx| app.open_im_bot_create(tx),
        ));
    }
    actions
}

pub(super) fn body(app: &App, t: &Theme) -> El {
    match app.im_bots.status {
        ImBotsStatus::Unavailable => panel::empty(
            t,
            &icons::COMMENT,
            crate::t!("extensions.bots.unavailable_title"),
            crate::t!("extensions.bots.unavailable_body"),
            vec![panel::action(
                t,
                &icons::REFRESH,
                crate::t!("panel.refresh"),
                |app: &mut App| app.refresh_im_bots(),
            )],
        ),
        _ if app.im_bots.bots.is_empty() => panel::empty(
            t,
            &icons::COMMENT,
            crate::t!("extensions.bots.no_bots_title"),
            crate::t!("extensions.bots.no_bots_body"),
            {
                let mut actions = vec![panel::action(
                    t,
                    &icons::REFRESH,
                    crate::t!("panel.refresh"),
                    |app: &mut App| app.refresh_im_bots(),
                )];
                if !app.im_bots.platforms.is_empty() {
                    actions.push(panel::action_tx(
                        t,
                        &icons::PLUS,
                        crate::t!("extensions.bots.add"),
                        |app: &mut App, tx: &mut Tx| app.open_im_bot_create(tx),
                    ));
                }
                actions
            },
        ),
        _ => {
            let mut body = col().w_full().gap(8.0);
            if !app.im_bots.platforms.is_empty() {
                body = body.child(
                    text(crate::t!(
                        "extensions.bots.platforms",
                        platforms = app.im_bots.platforms.join(", ")
                    ))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .wrap(),
                );
            }
            let mut list = col().w_full().gap(8.0);
            for bot in &app.im_bots.bots {
                list = list.child(bot_row(app, t, bot));
            }
            body.child(list)
        }
    }
}

fn state_label(state: &ImBotState) -> String {
    match state {
        ImBotState::Stopped => crate::t!("extensions.bots.state_stopped").to_string(),
        ImBotState::Unavailable => crate::t!("extensions.bots.state_unavailable").to_string(),
        ImBotState::Conflict => crate::t!("extensions.bots.state_conflict").to_string(),
        ImBotState::Starting => crate::t!("extensions.bots.state_starting").to_string(),
        ImBotState::Running { status } => {
            crate::t!("extensions.bots.state_running", status = status).to_string()
        }
        ImBotState::Failed { .. } => crate::t!("extensions.bots.state_failed").to_string(),
        ImBotState::Unknown { kind } => {
            if kind.is_empty() {
                crate::t!("extensions.bots.state_unknown").to_string()
            } else {
                crate::t!("extensions.bots.state_named", state = kind).to_string()
            }
        }
    }
}

fn state_color(t: &Theme, state: &ImBotState) -> rune::Color {
    match state {
        ImBotState::Running { .. } => t.success,
        ImBotState::Failed { .. } | ImBotState::Conflict => t.danger,
        ImBotState::Starting => t.info,
        _ => t.text_faint,
    }
}

fn readiness_view(t: &Theme, readiness: &ImBotReadiness) -> El {
    match readiness {
        ImBotReadiness::Ready => row().w_full().gap(6.0).center_y().child(
            text(crate::t!("extensions.bots.ready"))
                .font(FONT_SMALL)
                .color(t.success),
        ),
        ImBotReadiness::Incomplete { issues } => {
            let mut view = col().w_full().gap(4.0);
            for issue in issues {
                let mut line = row().w_full().gap(6.0).center_y();
                line = line.child(
                    text(issue.message.clone())
                        .font(FONT_SMALL)
                        .color(t.warning)
                        .wrap(),
                );
                if !issue.items.is_empty() {
                    line = line.child(
                        text(issue.items.join(", "))
                            .font(FONT_CAPTION)
                            .color(t.text_faint)
                            .wrap(),
                    );
                }
                if let Some(url) = &issue.url {
                    line = line.child(text(url.clone()).font(FONT_CAPTION).color(t.info).wrap());
                }
                view = view.child(line);
            }
            view
        }
        ImBotReadiness::Unknown { error } => row().w_full().child(
            text(if error.is_empty() {
                crate::t!("extensions.bots.check_unknown").to_string()
            } else {
                crate::t!("extensions.bots.check_failed", error = error).to_string()
            })
            .font(FONT_SMALL)
            .color(t.danger)
            .wrap(),
        ),
    }
}

fn bot_row(app: &App, t: &Theme, bot: &ImBot) -> El {
    let mut card = col()
        .w_full()
        .padding(12.0)
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(1.0, t.hairline_weak);
    let mut header = row().w_full().gap(8.0).center_y();
    header = header
        .child(text(bot.label.clone()).font(FONT_UI_MED).color(t.text))
        .child(panel::badge(t, &bot.platform, t.accent))
        .child(panel::badge(
            t,
            &state_label(&bot.state),
            state_color(t, &bot.state),
        ));
    if bot.enabled {
        header = header.child(panel::badge(
            t,
            crate::t!("extensions.bots.enabled"),
            t.success,
        ));
    }
    card = card.child(header);
    if !bot.app_id.is_empty() {
        card = card.child(
            text(crate::t!("extensions.bots.app_id", app_id = bot.app_id))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    if let ImBotState::Failed { error } = &bot.state
        && !error.is_empty()
    {
        card = card.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    if let Some(readiness) = app.im_bots.readiness.get(&bot.id) {
        card = card.child(readiness_view(t, readiness));
    }
    let confirming_remove = app.im_bots.confirm_remove.as_deref() == Some(bot.id.as_str());
    let edit_id = bot.id.clone();
    let remove_id = bot.id.clone();
    let mut actions = row().w_full().gap(8.0).center_y();
    actions = actions
        .child(check_button(t, bot.id.clone()))
        .child(small_action(
            t,
            crate::t!("extensions.common.edit"),
            move |app: &mut App, tx: &mut Tx| app.open_im_bot_edit(&edit_id, tx),
        ))
        .child(removing_button(t, confirming_remove, remove_id));
    card.child(actions)
}

fn small_action(t: &Theme, label: &str, on_press: impl Fn(&mut App, &mut Tx) + 'static) -> El {
    el().h(24.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        )
}

fn removing_button(t: &Theme, confirming: bool, bot_id: String) -> El {
    if confirming {
        el().h(24.0)
            .px(8.0)
            .center()
            .radius(5.0)
            .fill(t.danger)
            .hover(t.danger)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("extensions.bots.confirm_remove").to_string())
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App, tx: &mut Tx| app.remove_im_bot(&bot_id, tx))
            .child(
                text(crate::t!("extensions.bots.confirm_remove"))
                    .font(FONT_CAPTION)
                    .color(t.on_accent),
            )
    } else {
        let arm_id = bot_id.clone();
        small_action(
            t,
            crate::t!("extensions.common.remove"),
            move |app: &mut App, _tx: &mut Tx| {
                app.im_bots.confirm_remove =
                    if app.im_bots.confirm_remove.as_deref() == Some(arm_id.as_str()) {
                        None
                    } else {
                        Some(arm_id.clone())
                    };
            },
        )
    }
}

fn check_button(t: &Theme, bot_id: String) -> El {
    el().h(24.0)
        .px(8.0)
        .center()
        .radius(5.0)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("extensions.bots.check").to_string())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| app.check_im_bot(&bot_id, tx))
        .child(
            text(crate::t!("extensions.bots.check"))
                .font(FONT_CAPTION)
                .color(t.text_secondary),
        )
}
