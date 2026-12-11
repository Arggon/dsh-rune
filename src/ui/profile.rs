//! Profile patch editor and MCP connector form.

use rune::{Cursor, El, col, el, row, text};
use rune_kit::Dialog;
use crate::app::{App, ConnectorTransport, Overlay};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;

/// Raw `cordis.patch.yml` editor.
pub fn editor(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let input = rune::text_input(&app.profile_draft, FONT_CODE)
        .key("profile-editor")
        .label(crate::t!("profile.title"))
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.profile_draft);
    let field = rune::auto_grow(input, 16, 30).max_h(400.0);
    let path = app
        .profile_files
        .as_ref()
        .and_then(|files| files.patch.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "~/.dsh/profiles/sdk/cordis.patch.yml".into());
    let mut body = col().w_full().padding(16.0).gap(10.0);
    body = body
        .child(
            row()
                .w_full()
                .child(text(path).font(FONT_CAPTION).color(t.text_faint).grow(1.0))
                .child(if app.profile_busy {
                    text(crate::t!("profile.validating")).font(FONT_CAPTION).color(t.warning)
                } else {
                    el()
                }),
        )
        .child(
            col()
                .w_full()
                .h(360.0)
                .scroll(rune::ScrollSpec::default())
                .padding(10.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        );
    if let Some(error) = &app.profile_error {
        body = body.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    let footer = row()
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .justify_between()
        .child(
            button(t, crate::t!("browser.reload"), false, app.profile_busy)
                .on_press(|app: &mut App| app.open_profile_editor()),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, crate::t!("dialogs.common.close"), false, false)
                        .on_press(|app: &mut App| app.overlay = Overlay::None),
                )
                .child(
                    button(t, crate::t!("profile.save_validate"), true, app.profile_busy)
                        .disabled(app.profile_busy)
                        .on_press(|app: &mut App| app.save_profile()),
                ),
        );
    Dialog::new("profile-editor-dialog", crate::t!("profile.title"))
        .open(true)
        .modal(true)
        .width(780.0)
        .height(560.0)
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
        .footer(footer)
        .build(t.kit(), layer);
}

/// Add an MCP connector to the profile patch.
pub fn connector(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let editing = app.connector_edit_id.is_some();
    let confirm_remove = editing && app.connector_confirm_remove.is_some();
    let edit_server = app.connector_server.text.trim().to_string();
    let transport_row = row()
        .focus_group()
        .w_full()
        .gap(6.0)
        .child(transport_button(t, app, ConnectorTransport::Stdio))
        .child(transport_button(t, app, ConnectorTransport::Http));
    let mut body = col().w_full().px(20.0).pt(10.0).pb(20.0).gap(10.0);
    body = body.child(field(
        t,
        crate::t!("profile.server_name_label"),
        crate::t!("profile.server_name_hint"),
        rune::text_input(&app.connector_server, FONT_CODE)
            .key("connector-server")
            .label(crate::t!("profile.server_name_label"))
            .placeholder(crate::t!("profile.server_name_placeholder"), t.text_faint)
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.connector_server),
    ));
    match app.connector_transport {
        ConnectorTransport::Stdio => {
            body = body.child(field(
                t,
                crate::t!("profile.command_label"),
                crate::t!("profile.command_placeholder"),
                rune::text_input(&app.connector_command, FONT_CODE)
                    .key("connector-command")
                    .label(crate::t!("profile.command_label"))
                    .placeholder(crate::t!("profile.command_placeholder"), t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_command),
            ));
            body = body.child(field(
                t,
                crate::t!("profile.args_label"),
                crate::t!("profile.args_placeholder"),
                rune::text_input(&app.connector_args, FONT_CODE)
                    .key("connector-args")
                    .label(crate::t!("profile.args_label"))
                    .placeholder(crate::t!("profile.args_placeholder"), t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_args),
            ));
            body = body.child(field(
                t,
                crate::t!("profile.env_field_label"),
                crate::t!("profile.env_hint"),
                rune::text_input(&app.connector_env, FONT_CODE)
                    .key("connector-env")
                    .label(crate::t!("profile.env_label"))
                    .placeholder(crate::t!("profile.env_placeholder"), t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_env),
            ));
        }
        ConnectorTransport::Http => {
            body = body.child(field(
                t,
                crate::t!("profile.url_label"),
                crate::t!("profile.url_placeholder"),
                rune::text_input(&app.connector_url, FONT_CODE)
                    .key("connector-url")
                    .label(crate::t!("profile.url_label"))
                    .placeholder(crate::t!("profile.url_placeholder"), t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_url),
            ));
            body = body.child(field(
                t,
                crate::t!("profile.oauth_key_label"),
                crate::t!("profile.oauth_key_hint"),
                rune::text_input(&app.connector_oauth_key, FONT_CODE)
                    .key("connector-oauth-key")
                    .label(crate::t!("profile.oauth_key_label"))
                    .placeholder(crate::t!("profile.oauth_key_placeholder"), t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_oauth_key),
            ));
        }
    }
    body = body.child(
        text(crate::t!("profile.note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    );
    if let Some(error) = &app.profile_error {
        body = body.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(3)
                .wrap(),
        );
    }
    let mut footer = row()
        .w_full()
        .padding(12.0)
        .justify_end()
        .gap(8.0)
        .child(
            button(t, crate::t!("dialogs.common.cancel"), false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    if editing && confirm_remove {
        let server = edit_server.clone();
        footer = footer
            .child(
                button(t, crate::t!("profile.keep_connector"), false, false)
                    .on_press(|app: &mut App| app.connector_confirm_remove = None),
            )
            .child(
                button(t, crate::t!("extensions.connectors.confirm_remove"), false, app.profile_busy)
                    .disabled(app.profile_busy)
                    .on_press(move |app: &mut App| app.remove_connector(&server)),
            );
    } else if editing {
        let server = edit_server.clone();
        footer = footer.child(
            button(t, crate::t!("extensions.common.remove"), false, false)
                .on_press(move |app: &mut App| {
                    app.connector_confirm_remove = Some(server.clone());
                }),
        );
    }
    let footer = footer.child(
        button(
            t,
            if editing { crate::t!("profile.save_connector") } else { crate::t!("extensions.connectors.add") },
            true,
            app.profile_busy,
        )
        .disabled(app.profile_busy)
        .on_press(|app: &mut App| app.add_connector()),
    );
    let transport_bar = col().w_full().px(20.0).pt(20.0).child(transport_row);
    let scroll_body = col()
        .key("connector-body")
        .w_full()
        .shrink()
        .min_h(0.0)
        .max_h(520.0)
        .scroll(rune::ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(body);
    Dialog::new(
        "connector-dialog",
        if editing {
            crate::t!("profile.edit_title")
        } else {
            crate::t!("profile.add_title")
        },
    )
        .open(true)
        .modal(true)
        .width(560.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(transport_bar)
        .child(scroll_body)
        .footer(footer)
        .build(t.kit(), layer);
}

fn field(t: &Theme, label: &str, hint: &str, input: El) -> El {
    col()
        .w_full()
        .gap(4.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .child(text(label.to_string()).font(FONT_UI_MED).color(t.text))
                .child(text(hint.to_string()).font(FONT_CAPTION).color(t.text_faint)),
        )
        .child(
            row()
                .w_full()
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(input),
        )
}

fn transport_button(t: &Theme, app: &App, transport: ConnectorTransport) -> El {
    let active = app.connector_transport == transport;
    let label = match transport {
        ConnectorTransport::Stdio => crate::t!("profile.transport_stdio"),
        ConnectorTransport::Http => crate::t!("profile.transport_http"),
    };
    el()
        .h(26.0)
        .px(10.0)
        .center()
        .radius(6.0)
        .fill(if active { t.selected } else { t.raised })
        .border(1.0, if active { t.hairline_strong } else { t.hairline_weak })
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("tab")
        .label(label.to_string())
        .focusable(true)
        .focus_selected(active)
        .press_on_return()
        .on_press(move |app: &mut App| app.connector_transport = transport)
        .child(
            text(label.to_string())
                .font(if active { FONT_UI_MED } else { FONT_UI })
                .color(if active { t.text } else { t.text_tertiary }),
        )
}
