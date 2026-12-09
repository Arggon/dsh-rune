//! Connectors: configured MCP servers from the composed profile.

use rune::{El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, Theme};
use crate::ui::panel;

/// Header subtitle for the Connectors tab.
pub(super) fn subtitle(app: &App) -> String {
    format!(
        "{} {} · MCP servers",
        app.connectors.len(),
        if app.connectors.len() == 1 { "server" } else { "servers" }
    )
}

/// Header actions for the Connectors tab.
pub(super) fn actions(_app: &App, t: &Theme) -> Vec<El> {
    vec![
        panel::refresh_action(t),
        panel::primary_action(t, &icons::PLUS, "Add connector", |app: &mut App| {
            app.open_connector_form();
        }),
    ]
}

/// Connectors tab body.
pub(super) fn body(app: &App, t: &Theme) -> El {
    let mut body = col().w_full().gap(6.0);
    if app.connectors.is_empty() {
        body = body.child(
            text("No MCP servers configured. Add a dsh-mcp-client entry to the sdk profile, then refresh.")
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    } else {
        let mut rows = col().w_full().gap(4.0);
        for connector in &app.connectors {
            let live = app.sdk_connectors.as_ref().and_then(|connectors| {
                connectors.iter().find(|row| row.name == connector.server)
            });
            rows = rows.child(connector_row(t, connector, live));
        }
        body = body.child(rows);
    }
    body
}

fn connector_row(
    t: &Theme,
    connector: &crate::connectors::Connector,
    live: Option<&crate::host_state::SdkConnector>,
) -> El {
    let color = if connector.enabled { t.success } else { t.text_faint };
    let server = connector.server.clone();
    let auth_server = connector.server.clone();
    let needs_auth = live.is_some_and(|row| {
        row.state == "waiting-authorization"
            || matches!(
                row.authorization.as_deref(),
                Some("waiting-browser" | "starting" | "exchanging" | "failed")
            )
    });
    row()
        .key(format!("connector-{}", connector.id))
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(1.0)
                .grow(1.0)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(connector.server.clone())
                                .font(FONT_CODE)
                                .color(t.text)
                                .single_line(),
                        )
                        .child(
                            text(connector.transport.clone())
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        ),
                )
                .child(
                    text(connector.detail.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
        .child(el().size(6.0, 6.0).radius(3.0).fill(color))
        .child(
            text(if connector.enabled { "Enabled" } else { "Disabled" })
                .font(FONT_CAPTION)
                .color(color),
        )
        .child(if needs_auth {
            rune::el()
                .key(format!("connector-auth-{}", connector.id))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label("Authorize connector")
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.authorize_connector(&auth_server))
                .child(
                    text("Authorize")
                        .font(FONT_CAPTION)
                        .color(t.accent),
                )
        } else {
            el()
        })
        .child(
            rune::el()
                .key(format!("connector-restart-{}", connector.id))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label("Restart connector")
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.restart_connector(&server))
                .child(
                    rune::icon(&rune_theme_opencode::icons::OUTLINE_ROTATE_CLOCKWISE, 11.0)
                        .color(t.text_faint),
                )
                .child(
                    text(
                        live.map(|row| row.state.as_str())
                            .filter(|state| !state.is_empty())
                            .unwrap_or("Restart"),
                    )
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
                ),
        )
}
