//! Composed profile plugins: what the SDK runtime loads, grouped by bundle.

use rune::{El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::dsh_state::PluginState;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, Theme};
use crate::ui::panel;

/// Panel body.
pub fn view(app: &App, t: &Theme) -> El {
    let actions = vec![
        panel::refresh_action(t),
        panel::action(t, &icons::REFRESH, if app.updates_busy { "Checking…" } else { "Check updates" }, |app: &mut App| {
            app.check_plugin_updates();
        }),
        panel::primary_action(t, &icons::PLUS, "Install plugin", |app: &mut App| {
            app.overlay = Overlay::InstallPlugin { action: crate::dsh_state::PluginAction::Add };
        }),
    ];
    let profile = app.profile.as_ref();
    let subtitle = match profile {
        Some(profile) => {
            let enabled = profile.plugins.iter().filter(|row| row.state == PluginState::Enabled).count();
            let disabled = profile.plugins.len() - enabled;
            format!("{} enabled · {} disabled or conditional · profile sdk", enabled, disabled)
        }
        None if app.panel_busy => "Reading the composed sdk profile…".to_string(),
        None => "Profile inventory unavailable".to_string(),
    };
    let mut body = col().w_full().gap(6.0);
    if let Some(package) = &app.plugin_busy {
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(6.0)
                .fill(t.info_bg)
                .child(rune::icon(&icons::OUTLINE_ROTATE_CLOCKWISE, 14.0).color(t.info))
                .child(
                    text(format!("Changing {package} · the runtime restarts when pnpm finishes"))
                        .font(FONT_SMALL)
                        .color(t.info),
                ),
        );
    }
    match profile {
        None => {
            body = body.child(panel::empty(
                t,
                &icons::EXTENSIONS,
                "No profile inventory",
                app.panel_error
                    .as_deref()
                    .unwrap_or("The runtime checkout could not be read. Set DSH_RUNE_REPO and refresh."),
                vec![panel::action(t, &icons::REFRESH, "Refresh", |app: &mut App| {
                    app.refresh_panels()
                })],
            ));
        }
        Some(profile) => {
            let mut sections: Vec<&str> = Vec::new();
            for plugin in &profile.plugins {
                if !sections.contains(&plugin.section.as_str()) {
                    sections.push(&plugin.section);
                }
            }
            for section in sections {
                body = body.child(panel::group_label(t, &format!("@deepseek-ai/dsh-{section}")));
                let mut rows = col().w_full().gap(4.0);
                for plugin in profile.plugins.iter().filter(|plugin| plugin.section == section) {
                    let live = app.sdk_plugins.as_ref().and_then(|plugins| {
                        plugins.iter().find(|row| row.module == plugin.package)
                    });
                    let installed = app.plugin_versions.get(&plugin.package).map(String::as_str);
                    let latest = app.plugin_updates.as_ref().and_then(|updates| updates.get(&plugin.package)).map(String::as_str);
                    let update = latest.filter(|latest| installed != Some(*latest));
                    rows = rows.child(plugin_row(t, plugin, live, installed, update));
                }
                body = body.child(rows);
            }
        }
    }
    if let Some(bundles) = &app.sdk_bundles {
        if !bundles.is_empty() {
            body = body.child(panel::group_label(t, "Bundles"));
            let mut rows = col().w_full().gap(4.0);
            for bundle in bundles {
                rows = rows.child(bundle_row(t, bundle));
            }
            body = body.child(rows);
        }
    }
    body = body.child(panel::group_label(t, "Connectors (MCP)"));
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
    body = body.child(
        row()
            .w_full()
            .pt(12.0)
            .child(
                text("Installs and removals run the official dsh plugin command against the sdk profile.")
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            ),
    );
    panel::page(t, "Plugins", &subtitle, actions, body)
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

fn bundle_row(t: &Theme, bundle: &crate::host_state::SdkBundle) -> El {
    let name = bundle.name.clone();
    let enable = !bundle.enabled;
    let (state_label, color) = if !bundle.installed {
        ("Available", t.text_faint)
    } else if bundle.enabled {
        ("Selected", t.success)
    } else {
        ("Not selected", t.text_faint)
    };
    let mut card = row()
        .key(format!("bundle-{}", bundle.name))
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
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(bundle.name.clone())
                                .font(FONT_CODE)
                                .color(t.text)
                                .single_line()
                                .truncate(),
                        )
                        .child(
                            text(bundle.version.clone().unwrap_or_default())
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        )
                        .child(if bundle.optional {
                            panel::badge(t, "Optional", t.text_faint)
                        } else {
                            el()
                        }),
                )
                .child(
                    text(bundle.description.clone().unwrap_or_default())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
        .child(el().size(6.0, 6.0).radius(3.0).fill(color))
        .child(text(state_label).font(FONT_CAPTION).color(color));
    let core = bundle.name == "@deepseek-ai/dsh-base" || bundle.name == "@deepseek-ai/dsh-sdk-app";
    if core {
        card = card.child(panel::badge(t, "Core", t.text_faint));
    } else if bundle.installed {
        card = card.child(
            rune::el()
                .key(format!("bundle-toggle-{}", bundle.name))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(if enable { "Select bundle" } else { "Deselect bundle" })
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.toggle_bundle(&name, enable))
                .child(
                    text(if enable { "Select" } else { "Deselect" })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        );
    } else {
        card = card.child(panel::badge(t, "Not installed", t.text_faint));
    }
    card
}

fn plugin_row(
    t: &Theme,
    plugin: &crate::dsh_state::PluginRow,
    live: Option<&crate::host_state::SdkPlugin>,
    version: Option<&str>,
    update: Option<&str>,
) -> El {
    let (label, color) = match plugin.state {
        PluginState::Enabled => ("Enabled", t.success),
        PluginState::Disabled => ("Disabled", t.text_faint),
        PluginState::Conditional => ("Conditional", t.warning),
    };
    let enable = plugin.state != PluginState::Enabled;
    let entry_id = live.map(|row| row.id.clone());
    let read_only = live.and_then(|row| row.read_only.clone()).is_some();
    let phase = live.map(|row| row.phase.clone()).unwrap_or_default();
    let id = plugin.id.clone();
    let package = plugin.package.clone();
    let core = package.contains("dsh-sdk-jsonrpc-server") || package.contains("dsh-sdk-app");
    let badge = version;
    row()
        .key(format!("plugin-{}", plugin.id))
        .w_full()
        .min_h(38.0)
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
                    text(plugin.package.clone())
                        .font(FONT_CODE)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(plugin.id.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
        .child(if let Some(version) = badge {
            panel::badge(t, version, t.info)
        } else {
            el()
        })
        .child(if let Some(update) = update {
            panel::badge(t, &format!("Registry {update}"), t.info)
        } else {
            el()
        })
        .child(el().size(6.0, 6.0).radius(3.0).fill(color))
        .child(text(label).font(FONT_CAPTION).color(color))
        .child(if phase.is_empty() {
            el()
        } else {
            text(phase.clone()).font(FONT_CAPTION).color(t.text_faint)
        })
        .child(if core || read_only {
            panel::badge(
                t,
                if core { "Core" } else { "Read-only" },
                t.text_faint,
            )
        } else {
            rune::el()
                .key(format!("plugin-toggle-{}", plugin.id))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(if enable { "Enable plugin" } else { "Disable plugin" })
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    app.toggle_plugin_live(
                        entry_id.as_deref(),
                        id.clone(),
                        package.clone(),
                        enable,
                    );
                })
                .child(
                    text(if enable { "Enable" } else { "Disable" })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                )
        })
}
