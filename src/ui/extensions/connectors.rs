use rune::{El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::panel;

pub(super) fn subtitle(app: &App) -> String {
    if app.extensions_query.text.trim().is_empty() {
        if app.connectors.len() == 1 {
            crate::t!(
                "extensions.connectors.subtitle_singular",
                count = app.connectors.len()
            )
        } else {
            crate::t!(
                "extensions.connectors.subtitle_plural",
                count = app.connectors.len()
            )
        }
    } else {
        crate::t!(
            "extensions.connectors.subtitle_filtered",
            shown = visible_connectors(app).len(),
            total = app.connectors.len()
        )
    }
}

fn visible_connectors(
    app: &App,
) -> Vec<(
    &crate::connectors::Connector,
    Option<&crate::host_state::SdkConnector>,
)> {
    let query = app.extensions_query.text.trim();
    app.connectors
        .iter()
        .map(|connector| {
            let live = app
                .sdk_connectors
                .as_ref()
                .and_then(|connectors| connectors.iter().find(|row| row.name == connector.server));
            (connector, live)
        })
        .filter(|(connector, live)| {
            let label = if connector.enabled {
                crate::t!("extensions.state.enabled").to_string()
            } else {
                crate::t!("extensions.state.disabled").to_string()
            };
            super::search::connector_matches_query(
                connector,
                &label,
                live.map_or("", |row| row.state.as_str()),
                query,
            )
        })
        .collect()
}

pub(super) fn actions(_app: &App, t: &Theme) -> Vec<El> {
    vec![
        panel::refresh_action(t),
        panel::primary_action(
            t,
            &icons::PLUS,
            crate::t!("extensions.connectors.add"),
            |app: &mut App| {
                app.open_connector_form();
            },
        ),
    ]
}

pub(super) fn body(app: &App, t: &Theme) -> El {
    let query = app.extensions_query.text.trim();
    let searching = !query.is_empty();
    let configured = visible_connectors(app);
    let official: Vec<&crate::host_state::OfficialConnector> = app
        .official_connectors
        .as_deref()
        .map_or_else(Vec::new, |catalog| {
            catalog
                .iter()
                .filter(|entry| {
                    let installed = app.sdk_bundles.as_ref().is_some_and(|bundles| {
                        bundles
                            .iter()
                            .any(|bundle| bundle.name == entry.package_name && bundle.installed)
                    });
                    let label = if installed {
                        crate::t!("extensions.connectors.installed").to_string()
                    } else {
                        String::new()
                    };
                    super::search::official_matches_query(entry, &label, query)
                })
                .collect()
        });
    if searching && configured.is_empty() && official.is_empty() {
        return super::search::no_matches(app, t);
    }
    let mut body = col().w_full().gap(6.0);
    if app.connectors.is_empty() && !searching {
        body = body.child(
            text(crate::t!("extensions.connectors.empty"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    } else if !configured.is_empty() {
        let mut rows = col().w_full().gap(4.0);
        for (connector, live) in configured {
            rows = rows.child(connector_row(app, t, connector, live));
        }
        body = body.child(rows);
    }
    if app
        .official_connectors
        .as_ref()
        .is_some_and(|catalog| !catalog.is_empty())
        && !official.is_empty()
    {
        body = body.child(official_section(app, t, &official));
    }
    body
}

fn official_section(app: &App, t: &Theme, catalog: &[&crate::host_state::OfficialConnector]) -> El {
    let mut section = col().w_full().gap(6.0).pt(10.0);
    section = section.child(
        text(crate::t!("extensions.connectors.official"))
            .font(FONT_UI_MED)
            .color(t.text),
    );
    let mut rows = col().w_full().gap(4.0);
    for entry in catalog {
        rows = rows.child(official_row(app, t, entry));
    }
    section.child(rows)
}
fn official_row(app: &App, t: &Theme, entry: &crate::host_state::OfficialConnector) -> El {
    let installed = app.sdk_bundles.as_ref().is_some_and(|bundles| {
        bundles
            .iter()
            .any(|bundle| bundle.name == entry.package_name && bundle.installed)
    });
    let package = entry.package_name.clone();
    row()
        .key(format!("official-{}", entry.package_name))
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(t.raised)
        .border(crate::theme::HAIRLINE, t.hairline)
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
                        .child(text(entry.title.clone()).font(FONT_UI_MED).color(t.text))
                        .child(
                            text(entry.package_name.clone())
                                .font(FONT_CAPTION)
                                .color(t.text_faint)
                                .single_line(),
                        ),
                )
                .child(
                    text(entry.description.clone())
                        .font(FONT_SMALL)
                        .color(t.text_tertiary)
                        .max_lines(2)
                        .wrap(),
                ),
        )
        .child(if installed {
            text(crate::t!("extensions.connectors.installed"))
                .font(FONT_CAPTION)
                .color(t.success)
        } else {
            rune::el()
                .key(format!("official-install-{}", entry.package_name))
                .h(28.0)
                .px(7.0)
                .center()
                .radius(crate::theme::RADIUS_SM)
                .border(crate::theme::HAIRLINE, t.hairline)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.connectors.install_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    app.install_market_entry(&package, tx)
                })
                .child(
                    text(crate::t!("extensions.common.install"))
                        .font(FONT_CAPTION)
                        .color(t.accent),
                )
        })
}

fn connector_row(
    app: &App,
    t: &Theme,
    connector: &crate::connectors::Connector,
    live: Option<&crate::host_state::SdkConnector>,
) -> El {
    let color = if connector.enabled {
        t.success
    } else {
        t.text_faint
    };
    let server = connector.server.clone();
    let auth_server = connector.server.clone();
    let edit_id = connector.id.clone();
    let toggle_server = connector.server.clone();
    let remove_server = connector.server.clone();
    let connector_enabled = connector.enabled;
    let confirming_remove =
        app.connector_confirm_remove.as_deref() == Some(connector.server.as_str());
    let needs_auth = live.is_some_and(|row| {
        row.state == "waiting-authorization"
            || matches!(
                row.authorization.as_deref(),
                Some("waiting-browser" | "starting" | "exchanging" | "failed")
            )
    });
    let is_connected = live.is_some_and(|row| row.state == "connected");
    let signout_server = connector.server.clone();
    let mut actions = row()
        .key(format!("connector-actions-{}", connector.id))
        .w_full()
        .gap(6.0)
        .wrap()
        .justify_end();
    if is_connected {
        actions = actions.child(small_action(
            t,
            &format!("connector-signout-{}", connector.id),
            crate::t!("dialogs.common.sign_out"),
            move |app: &mut App, _tx: &mut rune::Tx| app.sign_out_connector_named(&signout_server),
        ));
    }
    if needs_auth {
        actions = actions.child(
            rune::el()
                .key(format!("connector-auth-{}", connector.id))
                .h(28.0)
                .px(7.0)
                .center()
                .radius(crate::theme::RADIUS_SM)
                .border(crate::theme::HAIRLINE, t.hairline)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.connectors.authorize_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.authorize_connector(&auth_server))
                .child(
                    text(crate::t!("extensions.connectors.authorize"))
                        .font(FONT_CAPTION)
                        .color(t.accent),
                ),
        );
    }
    actions = actions
        .child(small_action(
            t,
            &format!("connector-edit-{}", connector.id),
            crate::t!("extensions.common.edit"),
            move |app: &mut App, _tx: &mut rune::Tx| app.open_connector_edit(&edit_id),
        ))
        .child(small_action(
            t,
            &format!("connector-toggle-{}", connector.id),
            if connector_enabled {
                crate::t!("extensions.state.disable")
            } else {
                crate::t!("extensions.state.enable")
            },
            move |app: &mut App, _tx: &mut rune::Tx| {
                app.set_connector_enabled(&toggle_server, !connector_enabled)
            },
        ))
        .child(if confirming_remove {
            small_action(
                t,
                &format!("connector-remove-{}", connector.id),
                crate::t!("extensions.connectors.confirm_remove"),
                move |app: &mut App, _tx: &mut rune::Tx| app.remove_connector(&remove_server),
            )
        } else {
            small_action(
                t,
                &format!("connector-remove-{}", connector.id),
                crate::t!("extensions.common.remove"),
                move |app: &mut App, _tx: &mut rune::Tx| {
                    app.connector_confirm_remove = Some(remove_server.clone());
                },
            )
        })
        .child(
            rune::el()
                .key(format!("connector-restart-{}", connector.id))
                .h(28.0)
                .px(7.0)
                .center()
                .radius(crate::theme::RADIUS_SM)
                .border(crate::theme::HAIRLINE, t.hairline)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.connectors.restart_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.restart_connector(&server))
                .child(rune::icon(&icons::OUTLINE_ROTATE_CLOCKWISE, 11.0).color(t.text_faint))
                .child(
                    text(
                        live.map(|row| row.state.as_str())
                            .filter(|state| !state.is_empty())
                            .unwrap_or(crate::t!("extensions.connectors.restart")),
                    )
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
                ),
        );
    col()
        .key(format!("connector-{}", connector.id))
        .w_full()
        .padding(10.0)
        .gap(8.0)
        .radius(crate::theme::RADIUS_MD)
        .fill(t.raised)
        .border(crate::theme::HAIRLINE, t.hairline)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    col()
                        .min_w(0.0)
                        .gap(1.0)
                        .grow(1.0)
                        .child(
                            row()
                                .gap(6.0)
                                .wrap()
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
                    text(if connector.enabled {
                        crate::t!("extensions.state.enabled")
                    } else {
                        crate::t!("extensions.state.disabled")
                    })
                    .font(FONT_CAPTION)
                    .color(color),
                ),
        )
        .child(actions)
}

fn small_action(
    t: &Theme,
    key: &str,
    label: &str,
    on_press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    rune::el()
        .key(key.to_string())
        .h(28.0)
        .px(7.0)
        .center()
        .radius(crate::theme::RADIUS_SM)
        .border(crate::theme::HAIRLINE, t.hairline)
        .hover(t.hover)
        .cursor(rune::Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_tertiary),
        )
}
