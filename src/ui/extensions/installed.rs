//! Installed extensions: composed profile plugins and bundles.

use rune::{El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::dsh_state::PluginState;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, Theme};
use crate::ui::panel;

pub(super) fn subtitle(app: &App) -> String {
    match app.profile.as_ref() {
        Some(profile) => {
            let enabled = profile.plugins.iter().filter(|row| row.state == PluginState::Enabled).count();
            let disabled = profile.plugins.len() - enabled;
            crate::t!("extensions.installed.subtitle", enabled = enabled, disabled = disabled)
        }
        None if app.panel_busy => crate::t!("extensions.installed.reading_profile").to_string(),
        None => crate::t!("extensions.installed.profile_unavailable").to_string(),
    }
}

pub(super) fn actions(app: &App, t: &Theme) -> Vec<El> {
    vec![
        panel::refresh_action(t),
        panel::action(t, &icons::REFRESH, if app.updates_busy { crate::t!("extensions.installed.checking") } else { crate::t!("extensions.installed.check_updates") }, |app: &mut App| {
            app.check_plugin_updates();
        }),
        panel::primary_action(t, &icons::PLUS, crate::t!("extensions.installed.install_plugin"), |app: &mut App| {
            app.overlay = Overlay::InstallPlugin { action: crate::dsh_state::PluginAction::Add };
        }),
    ]
}

pub(super) fn body(app: &App, t: &Theme) -> El {
    let profile = app.profile.as_ref();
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
                    text(crate::t!("extensions.installed.changing", package = package))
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
                crate::t!("extensions.installed.no_profile_title"),
                app.panel_error
                    .as_deref()
                    .unwrap_or(crate::t!("extensions.installed.no_profile_body")),
                vec![panel::action(t, &icons::REFRESH, crate::t!("panel.refresh"), |app: &mut App| {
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
    if let Some(bundles) = &app.sdk_bundles
        && !bundles.is_empty() {
            body = body.child(panel::group_label(t, crate::t!("extensions.installed.bundles")));
            let mut rows = col().w_full().gap(4.0);
            for bundle in bundles {
                rows = rows.child(bundle_row(t, bundle));
            }
            body = body.child(rows);
        }
    body = body.child(
        row()
            .w_full()
            .pt(12.0)
            .child(
                text(crate::t!("extensions.installed.installs_note"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            ),
    );
    body
}

fn bundle_row(t: &Theme, bundle: &crate::host_state::SdkBundle) -> El {
    let name = bundle.name.clone();
    let enable = !bundle.enabled;
    let (state_label, color) = if !bundle.installed {
        (crate::t!("extensions.installed.available"), t.text_faint)
    } else if bundle.enabled {
        (crate::t!("extensions.installed.selected"), t.success)
    } else {
        (crate::t!("extensions.installed.not_selected"), t.text_faint)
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
                            panel::badge(t, crate::t!("extensions.installed.optional"), t.text_faint)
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
        card = card.child(panel::badge(t, crate::t!("extensions.installed.core"), t.text_faint));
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
                .label(if enable { crate::t!("extensions.installed.select_bundle_label") } else { crate::t!("extensions.installed.deselect_bundle_label") })
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.toggle_bundle(&name, enable))
                .child(
                    text(if enable { crate::t!("extensions.installed.select") } else { crate::t!("extensions.installed.deselect") })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        );
    } else {
        card = card.child(panel::badge(t, crate::t!("extensions.installed.not_installed"), t.text_faint));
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
        PluginState::Enabled => (crate::t!("extensions.state.enabled"), t.success),
        PluginState::Disabled => (crate::t!("extensions.state.disabled"), t.text_faint),
        PluginState::Conditional => (crate::t!("extensions.state.conditional"), t.warning),
    };
    let enable = plugin.state != PluginState::Enabled;
    let entry_id = live.map(|row| row.id.clone());
    let read_only = live.and_then(|row| row.read_only.clone()).is_some();
    let phase = live.map(|row| row.phase.clone()).unwrap_or_default();
    let id = plugin.id.clone();
    let package = plugin.package.clone();
    let configure_id = plugin.id.clone();
    let configure_package = plugin.package.clone();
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
            panel::badge(t, &crate::t!("extensions.installed.registry_badge", update = update), t.info)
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
        .child(
            rune::el()
                .key(format!("plugin-configure-{}", plugin.id))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.installed.configure_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| {
                    app.open_plugin_config(&configure_id, &configure_package);
                })
                .child(
                    text(crate::t!("extensions.installed.configure"))
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        )
        .child(if core || read_only {
            panel::badge(
                t,
                if core { crate::t!("extensions.installed.core") } else { crate::t!("extensions.installed.read_only") },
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
                .label(if enable { crate::t!("extensions.installed.enable_label") } else { crate::t!("extensions.installed.disable_label") })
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
                    text(if enable { crate::t!("extensions.state.enable") } else { crate::t!("extensions.state.disable") })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                )
        })
}
