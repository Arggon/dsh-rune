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
        .label("Profile patch")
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
                    text("validating…").font(FONT_CAPTION).color(t.warning)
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
            button(t, "Reload", false, app.profile_busy)
                .on_press(|app: &mut App| app.open_profile_editor()),
        )
        .child(
            row()
                .gap(8.0)
                .child(
                    button(t, "Close", false, false)
                        .on_press(|app: &mut App| app.overlay = Overlay::None),
                )
                .child(
                    button(t, "Save and validate", true, app.profile_busy)
                        .disabled(app.profile_busy)
                        .on_press(|app: &mut App| app.save_profile()),
                ),
        );
    Dialog::new("profile-editor-dialog", "Profile patch")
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
    let mut body = col().w_full().padding(20.0).gap(10.0);
    body = body.child(
        row()
            .w_full()
            .gap(6.0)
            .child(transport_button(t, app, ConnectorTransport::Stdio))
            .child(transport_button(t, app, ConnectorTransport::Http)),
    );
    body = body.child(field(
        t,
        "Server name",
        "e.g. github (letters, digits, _ and -)",
        rune::text_input(&app.connector_server, FONT_CODE)
            .key("connector-server")
            .label("Server name")
            .placeholder("github", t.text_faint)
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
                "Command",
                "npx",
                rune::text_input(&app.connector_command, FONT_CODE)
                    .key("connector-command")
                    .label("Command")
                    .placeholder("npx", t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_command),
            ));
            body = body.child(field(
                t,
                "Arguments",
                "-y @modelcontextprotocol/server-github",
                rune::text_input(&app.connector_args, FONT_CODE)
                    .key("connector-args")
                    .label("Arguments")
                    .placeholder("-y @modelcontextprotocol/server-github", t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_args),
            ));
            body = body.child(field(
                t,
                "Env",
                "GITHUB_TOKEN=… (comma separated)",
                rune::text_input(&app.connector_env, FONT_CODE)
                    .key("connector-env")
                    .label("Environment")
                    .placeholder("KEY=VALUE, KEY2=VALUE2", t.text_faint)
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
                "URL",
                "https://mcp.example.com/mcp",
                rune::text_input(&app.connector_url, FONT_CODE)
                    .key("connector-url")
                    .label("URL")
                    .placeholder("https://mcp.example.com/mcp", t.text_faint)
                    .color(t.text)
                    .caret(t.accent, t.selected)
                    .padding(0.0)
                    .w_full()
                    .on_edit(|app: &mut App| &mut app.connector_url),
            ));
        }
    }
    body = body.child(
        text("The entry is written to cordis.patch.yml and validated with dsh --dump-config before the runtime restarts. Secrets entered here are written to the profile in plain YAML.")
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
            button(t, "Cancel", false, false)
                .on_press(|app: &mut App| app.overlay = Overlay::None),
        );
    if editing && confirm_remove {
        let server = edit_server.clone();
        footer = footer
            .child(
                button(t, "Keep connector", false, false)
                    .on_press(|app: &mut App| app.connector_confirm_remove = None),
            )
            .child(
                button(t, "Confirm remove", false, app.profile_busy)
                    .disabled(app.profile_busy)
                    .on_press(move |app: &mut App| app.remove_connector(&server)),
            );
    } else if editing {
        let server = edit_server.clone();
        footer = footer.child(
            button(t, "Remove", false, false)
                .on_press(move |app: &mut App| {
                    app.connector_confirm_remove = Some(server.clone());
                }),
        );
    }
    let footer = footer.child(
        button(
            t,
            if editing { "Save connector" } else { "Add connector" },
            true,
            app.profile_busy,
        )
        .disabled(app.profile_busy)
        .on_press(|app: &mut App| app.add_connector()),
    );
    Dialog::new(
        "connector-dialog",
        if editing {
            "Edit MCP connector"
        } else {
            "Add MCP connector"
        },
    )
        .open(true)
        .modal(true)
        .width(560.0)
        .fit()
        .close_button(false)
        .on_close(|app: &mut App| app.overlay = Overlay::None)
        .child(body)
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
        ConnectorTransport::Stdio => "stdio",
        ConnectorTransport::Http => "streamable HTTP",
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
        .press_on_return()
        .on_press(move |app: &mut App| app.connector_transport = transport)
        .child(
            text(label.to_string())
                .font(if active { FONT_UI_MED } else { FONT_UI })
                .color(if active { t.text } else { t.text_tertiary }),
        )
}
