//! IM bot create/edit dialog: platform, credentials, access lists, and
//! the dispatcher fields, submitting through `App::submit_im_bot`.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use super::{button, footer_row, modal};
use crate::app::App;
use crate::app::im_bots::{ImBotDraftMode, ImBotProvisionState};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, RADIUS_MD, Theme};

fn field_label(t: &Theme, label: &str) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
}

fn text_field(
    t: &Theme,
    edit: &rune::TextEdit,
    key: &'static str,
    label: &str,
    placeholder: &str,
    secure: bool,
    on_edit: fn(&mut App) -> &mut rune::TextEdit,
) -> El {
    let mut input = rune::text_input(edit, FONT_SMALL)
        .key(key)
        .label(label.to_string())
        .placeholder(placeholder.to_string(), t.text_faint)
        .color(t.text)
        .caret(t.accent, t.selected)
        .w_full()
        .on_edit(on_edit);
    if secure {
        input = input.secure();
    }
    col().w_full().gap(4.0).child(field_label(t, label)).child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(input),
    )
}

fn check_row(
    t: &Theme,
    key: &'static str,
    label: &str,
    checked: bool,
    set: fn(&mut App, bool),
) -> El {
    let mut box_el = el()
        .size(16.0, 16.0)
        .radius(4.0)
        .center()
        .border(1.0, if checked { t.accent } else { t.hairline_weak })
        .fill(if checked {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        });
    if checked {
        box_el = box_el.child(rune::icon(&icons::CHECK, 12.0).color(t.accent));
    }
    row()
        .key(key)
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("checkbox")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| set(app, !checked))
        .child(box_el)
        .child(text(label.to_string()).font(FONT_UI).color(t.text).wrap())
}

/// Mount the IM bot dialog into the modal layer.
pub(super) fn im_bot(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let edit = matches!(app.im_bots.draft.mode, ImBotDraftMode::Edit { .. });
    let draft = &app.im_bots.draft;
    let busy = app.im_bots.write_request.is_some();
    let mut body = col().w_full().padding(20.0).gap(12.0);

    if !edit {
        body = body.child(field_label(t, crate::t!("extensions.bots.field_platform")));
        if app.im_bots.platforms.is_empty() {
            body = body.child(text_field(
                t,
                &draft.platform_edit,
                "im-bot-platform",
                crate::t!("extensions.bots.field_platform"),
                "",
                false,
                |app: &mut App| &mut app.im_bots.draft.platform_edit,
            ));
        } else {
            let mut chips = row().w_full().gap(6.0).flex_wrap();
            for platform in &app.im_bots.platforms {
                let selected = draft.platform == *platform;
                let value = platform.clone();
                chips = chips.child(button(t, platform, selected, false).on_press(
                    move |app: &mut App| {
                        app.im_bots.draft.platform = value.clone();
                    },
                ));
            }
            body = body.child(chips);
        }
    }

    body = body
        .child(text_field(
            t,
            &draft.label,
            "im-bot-label",
            crate::t!("extensions.bots.field_label"),
            crate::t!("extensions.bots.label_placeholder"),
            false,
            |app: &mut App| &mut app.im_bots.draft.label,
        ))
        .child(text_field(
            t,
            &draft.app_id,
            "im-bot-app-id",
            crate::t!("extensions.bots.field_app_id"),
            "",
            false,
            |app: &mut App| &mut app.im_bots.draft.app_id,
        ))
        .child(text_field(
            t,
            &draft.secret,
            "im-bot-secret",
            if edit {
                crate::t!("extensions.bots.field_secret_keep")
            } else {
                crate::t!("extensions.bots.field_secret")
            },
            "",
            true,
            |app: &mut App| &mut app.im_bots.draft.secret,
        ))
        .child(check_row(
            t,
            "im-bot-enabled",
            crate::t!("extensions.bots.field_enabled"),
            draft.enabled,
            |app: &mut App, value: bool| app.im_bots.draft.enabled = value,
        ))
        .child(text_field(
            t,
            &draft.users,
            "im-bot-users",
            crate::t!("extensions.bots.field_users"),
            crate::t!("extensions.bots.users_placeholder"),
            false,
            |app: &mut App| &mut app.im_bots.draft.users,
        ))
        .child(text_field(
            t,
            &draft.chats,
            "im-bot-chats",
            crate::t!("extensions.bots.field_chats"),
            crate::t!("extensions.bots.chats_placeholder"),
            false,
            |app: &mut App| &mut app.im_bots.draft.chats,
        ))
        .child(check_row(
            t,
            "im-bot-writable",
            crate::t!("extensions.bots.field_writable"),
            draft.writable,
            |app: &mut App, value: bool| app.im_bots.draft.writable = value,
        ));

    body = body
        .child(field_label(
            t,
            crate::t!("extensions.bots.dispatch_heading"),
        ))
        .child(
            text(crate::t!("extensions.bots.dispatch_hint"))
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        )
        .child(text_field(
            t,
            &draft.dispatch_preset,
            "im-bot-dispatch-preset",
            crate::t!("extensions.bots.field_dispatch_preset"),
            crate::t!("extensions.bots.dispatch_preset_placeholder"),
            false,
            |app: &mut App| &mut app.im_bots.draft.dispatch_preset,
        ))
        .child(text_field(
            t,
            &draft.dispatch_provider,
            "im-bot-dispatch-provider",
            crate::t!("extensions.bots.field_dispatch_provider"),
            "",
            false,
            |app: &mut App| &mut app.im_bots.draft.dispatch_provider,
        ))
        .child(text_field(
            t,
            &draft.dispatch_model,
            "im-bot-dispatch-model",
            crate::t!("extensions.bots.field_dispatch_model"),
            "",
            false,
            |app: &mut App| &mut app.im_bots.draft.dispatch_model,
        ))
        .child(text_field(
            t,
            &draft.dispatch_cwd,
            "im-bot-dispatch-cwd",
            crate::t!("extensions.bots.field_dispatch_cwd"),
            crate::t!("extensions.bots.dispatch_cwd_placeholder"),
            false,
            |app: &mut App| &mut app.im_bots.draft.dispatch_cwd,
        ));

    if let Some(error) = &draft.error {
        body = body.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
    }

    if !edit {
        body = body.child(provision_section(app, t));
    }

    let title = if edit {
        crate::t!("extensions.bots.edit_title")
    } else {
        crate::t!("extensions.bots.create_title")
    };
    let submit_label = if edit {
        crate::t!("dialogs.common.save")
    } else {
        crate::t!("extensions.bots.create_submit")
    };
    let footer = footer_row(
        t,
        true,
        vec![
            button(t, crate::t!("dialogs.common.cancel"), false, busy)
                .on_press(|app: &mut App| app.overlay = crate::app::Overlay::None),
            button(t, submit_label, true, busy)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.submit_im_bot(tx)),
        ],
    );
    modal("im-bot-dialog", title, 560.0)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

/// Provision-by-QR/link section (create mode only): reuses the platform,
/// label, and access fields above (no secret field — the Host provisions
/// the credentials itself). The latest notice replaces earlier ones; the
/// Open button appears only for an http/https page.
fn provision_section(app: &App, t: &Theme) -> El {
    let draft = &app.im_bots.draft;
    let provision = &app.im_bots.provision;
    let mut section = col().w_full().gap(8.0);
    section = section
        .child(field_label(
            t,
            crate::t!("extensions.bots.provision_heading"),
        ))
        .child(
            text(crate::t!("extensions.bots.provision_hint"))
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        )
        .child(check_row(
            t,
            "im-bot-admit-owner",
            crate::t!("extensions.bots.provision_admit_owner"),
            draft.admit_owner,
            |app: &mut App, value: bool| app.im_bots.draft.admit_owner = value,
        ));

    match provision {
        ImBotProvisionState::Idle => {
            section = section.child(
                row().gap(6.0).child(
                    button(
                        t,
                        crate::t!("extensions.bots.provision_start"),
                        false,
                        false,
                    )
                    .on_press(|app: &mut App, tx: &mut rune::Tx| {
                        app.start_im_bot_provision(tx);
                    }),
                ),
            );
        }
        ImBotProvisionState::Pending { notice, .. } => {
            let mut actions = row().gap(6.0);
            if let Some(notice) = notice
                && let Some(url) = notice.openable_url()
            {
                let url = url.to_string();
                actions = actions.child(
                    button(
                        t,
                        crate::t!("extensions.bots.provision_open_link"),
                        true,
                        false,
                    )
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.open_url(&url, tx);
                    }),
                );
            }
            actions = actions.child(
                button(
                    t,
                    crate::t!("extensions.bots.provision_cancel"),
                    false,
                    false,
                )
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.cancel_im_bot_provision(tx);
                }),
            );
            section = section.child(actions);
            if let Some(notice) = notice {
                let line = match &notice.code {
                    Some(code) => format!("{} · {}", notice.message, code),
                    None => notice.message.clone(),
                };
                section = section.child(text(line).font(FONT_SMALL).color(t.text).wrap());
            }
        }
        ImBotProvisionState::Done { bot_id } => {
            section = section.child(
                text(
                    crate::t!("extensions.bots.provision_created", label = bot_id.clone())
                        .to_string(),
                )
                .font(FONT_SMALL)
                .color(t.text)
                .wrap(),
            );
        }
        ImBotProvisionState::Failed { error } => {
            section = section.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
            section = section.child(
                row().gap(6.0).child(
                    button(
                        t,
                        crate::t!("extensions.bots.provision_start"),
                        false,
                        false,
                    )
                    .on_press(|app: &mut App, tx: &mut rune::Tx| {
                        app.im_bots.provision = ImBotProvisionState::Idle;
                        app.start_im_bot_provision(tx);
                    }),
                ),
            );
        }
    }
    section
}
