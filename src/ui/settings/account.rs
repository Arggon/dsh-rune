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
                "Reading DeepSeek account…"
            } else {
                "Open this page after the runtime is ready."
            })
            .font(FONT_SMALL)
            .color(t.text_faint),
        );
    };
    let (label, color) = match state.status.as_str() {
        "credential-stored" => ("Signed in", t.success),
        _ => ("Signed out", t.text_faint),
    };
    page = page.child(detail_row(t, "Status", label, false));
    if let Some(attempt) = &state.attempt {
        page = page.child(detail_row(t, "Sign-in", attempt, false));
    }
    if let Some(profile) = &app.account_profile {
        if let Some(name) = &profile.name {
            page = page.child(detail_row(t, "Name", name, false));
        }
        if let Some(contact) = &profile.contact {
            page = page.child(detail_row(t, "Contact", contact, false));
        }
    }
    if let Some(balance) = &app.account_balance {
        if !balance.wallets.is_empty() {
            page = page.child(detail_row(t, "Balance", &balance.wallets.join(" · "), false));
        }
        if !balance.bonus.is_empty() {
            page = page.child(detail_row(t, "Bonus", &balance.bonus.join(" · "), false));
        }
    }
    page = page.child(
        text(format!(
            "Account state is shared with DSH Web/Desktop. Sign-in opens the DeepSeek browser flow through the loopback callback."
        ))
        .font(FONT_CAPTION)
        .color(t.text_faint)
        .wrap(),
    );
    let usage = state.usage_url.clone();
    let top_up = state.top_up_url.clone();
    let mut actions = row()
        .w_full()
        .gap(8.0)
        .child(button(t, "Refresh", false, app.account_busy).on_press(|app: &mut App| {
            app.request_account();
        }));
    if let Some(url) = &state.attempt_url {
        let url = url.clone();
        actions = actions
            .child(button(t, "Open sign-in page", true, false).on_press(
                move |app: &mut App, tx: &mut rune::Tx| {
                    app.open_url(&url, tx);
                },
            ))
            .child(
                button(t, "Cancel sign-in", false, false)
                    .on_press(|app: &mut App| app.cancel_account_signin()),
            );
    } else if state.status != "credential-stored" {
        actions = actions.child(
            button(t, "Sign in", true, app.account_busy)
                .disabled(app.account_busy)
                .on_press(|app: &mut App| app.sign_in_account()),
        );
    }
    if state.status == "credential-stored" {
        actions = actions
            .child(
                button(t, "Usage", false, false)
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_browser_url(&usage, tx);
                    }),
            )
            .child(
                button(t, "Top up", false, false)
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_browser_url(&top_up, tx);
                    }),
            )
            .child(
                button(t, "Sign out", false, false)
                    .on_press(|app: &mut App| app.overlay = Overlay::SignOutAccount),
            );
    }
    page = page.child(actions);
    if !app.account_notifications.is_empty() {
        page = page.child(text("Notifications").font(FONT_UI_MED).color(t.text).pt(6.0));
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
                row_actions = row_actions.child(
                    button(t, &action.label, primary, false)
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            app.act_account_notification(&id, &target, tx);
                        }),
                );
            }
            let dismiss_id = notification.id.clone();
            row_actions = row_actions.child(
                button(t, "Dismiss", false, false)
                    .on_press(move |app: &mut App| {
                        app.dismiss_account_notification(&dismiss_id);
                    }),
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
