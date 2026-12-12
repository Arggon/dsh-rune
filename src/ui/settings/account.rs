//! Account settings.

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use rune::{El, col, el, row, text};

use super::shared::detail_row;

pub(super) fn settings_account(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    if let Some(error) = &app.account_error {
        page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }
    let Some(state) = &app.account_state else {
        return page.child(
            text(if app.account_busy {
                crate::t!("settings.account.reading")
            } else {
                crate::t!("settings.account.runtime_not_ready")
            })
            .font(FONT_SMALL)
            .color(t.text_faint),
        );
    };
    let (label, color) = match state.status.as_str() {
        "credential-stored" => (crate::t!("settings.account.signed_in"), t.success),
        _ => (crate::t!("settings.account.signed_out"), t.text_faint),
    };
    page = page.child(detail_row(
        t,
        crate::t!("settings.account.status"),
        label,
        false,
    ));
    if let Some(attempt) = &state.attempt {
        page = page.child(detail_row(
            t,
            crate::t!("settings.account.sign_in_label"),
            attempt,
            false,
        ));
    }
    if let Some(profile) = &app.account_profile {
        if let Some(name) = &profile.name {
            page = page.child(detail_row(
                t,
                crate::t!("settings.account.name"),
                name,
                false,
            ));
        }
        if let Some(contact) = &profile.contact {
            page = page.child(detail_row(
                t,
                crate::t!("settings.account.contact"),
                contact,
                false,
            ));
        }
    }
    if let Some(balance) = &app.account_balance {
        if !balance.wallets.is_empty() {
            page = page.child(detail_row(
                t,
                crate::t!("settings.account.balance"),
                &balance.wallets.join(" · "),
                false,
            ));
        }
        if !balance.bonus.is_empty() {
            page = page.child(detail_row(
                t,
                crate::t!("settings.account.bonus"),
                &balance.bonus.join(" · "),
                false,
            ));
        }
    }
    page = page.child(
        text(crate::t!("settings.account.shared_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
    );
    let usage = state.usage_url.clone();
    let top_up = state.top_up_url.clone();
    let mut actions = row().w_full().gap(8.0).child(
        button(
            t,
            crate::t!("settings.account.refresh"),
            false,
            app.account_busy,
        )
        .on_press(|app: &mut App| {
            app.request_account();
        }),
    );
    if let Some(url) = &state.attempt_url {
        let url = url.clone();
        actions = actions
            .child(
                button(
                    t,
                    crate::t!("settings.account.open_sign_in_page"),
                    true,
                    false,
                )
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_url(&url, tx);
                }),
            )
            .child(
                button(
                    t,
                    crate::t!("settings.account.cancel_sign_in"),
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.cancel_account_signin()),
            );
    } else if state.status != "credential-stored" {
        actions = actions.child(
            button(
                t,
                crate::t!("settings.account.sign_in_button"),
                true,
                app.account_busy,
            )
            .disabled(app.account_busy)
            .on_press(|app: &mut App| app.sign_in_account()),
        );
    }
    if state.status == "credential-stored" {
        actions = actions
            .child(
                button(t, crate::t!("settings.account.usage"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_browser_url(&usage, tx);
                    },
                ),
            )
            .child(
                button(t, crate::t!("settings.account.top_up"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_browser_url(&top_up, tx);
                    },
                ),
            )
            .child(
                button(t, crate::t!("settings.account.sign_out"), false, false)
                    .on_press(|app: &mut App| app.overlay = Overlay::SignOutAccount),
            );
    }
    page = page.child(actions);
    if !app.account_notifications.is_empty() {
        page = page.child(
            text(crate::t!("settings.account.notifications"))
                .font(FONT_UI_MED)
                .color(t.text)
                .pt(6.0),
        );
        for notification in &app.account_notifications {
            let mut card = col()
                .key(format!("account-notification-{}", notification.id))
                .w_full()
                .padding(10.0)
                .gap(4.0)
                .radius(RADIUS_MD)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .child(
                    text(notification.title.clone())
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .wrap(),
                )
                .child(
                    text(notification.body.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .wrap(),
                );
            let mut row_actions = row().w_full().gap(6.0).pt(4.0);
            for action in &notification.actions {
                let id = notification.id.clone();
                let target = action.target.clone();
                let primary = action.target != "dismiss";
                row_actions = row_actions.child(button(t, &action.label, primary, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.act_account_notification(&id, &target, tx);
                    },
                ));
            }
            let dismiss_id = notification.id.clone();
            row_actions = row_actions.child(
                button(t, crate::t!("settings.account.dismiss"), false, false).on_press(
                    move |app: &mut App| {
                        app.dismiss_account_notification(&dismiss_id);
                    },
                ),
            );
            card = card.child(row_actions);
            page = page.child(card);
        }
    }
    page = page.child(
        row()
            .w_full()
            .gap(6.0)
            .child(el().size(6.0, 6.0).radius(3.0).fill(color))
            .child(text(label).font(FONT_CAPTION).color(color)),
    );
    page
}
