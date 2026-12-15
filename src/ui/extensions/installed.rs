use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::dsh_state::PluginState;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, Theme};
use crate::ui::panel;

mod settings_groups;

use self::settings_groups::{api_keys_group, settings_groups};

pub(super) fn subtitle(app: &App) -> String {
    match app.profile.as_ref() {
        Some(profile) => {
            let enabled = profile
                .plugins
                .iter()
                .filter(|row| row.state == PluginState::Enabled)
                .count();
            let disabled = profile.plugins.len() - enabled;
            crate::t!(
                "extensions.installed.subtitle",
                enabled = enabled,
                disabled = disabled
            )
        }
        None if app.panel_busy => crate::t!("extensions.installed.reading_profile").to_string(),
        None => crate::t!("extensions.installed.profile_unavailable").to_string(),
    }
}

pub(super) fn actions(app: &App, t: &Theme) -> Vec<El> {
    vec![
        panel::refresh_action(t),
        panel::action(
            t,
            &icons::REFRESH,
            if app.updates_busy {
                crate::t!("extensions.installed.checking")
            } else {
                crate::t!("extensions.installed.check_updates")
            },
            |app: &mut App| {
                app.check_plugin_updates();
            },
        ),
        panel::primary_action(
            t,
            &icons::PLUS,
            crate::t!("extensions.installed.install_plugin"),
            |app: &mut App| {
                app.plugin_install_is_bundle = false;
                app.overlay = Overlay::InstallPlugin {
                    action: crate::dsh_state::PluginAction::Add,
                };
            },
        ),
    ]
}

pub(super) fn body(app: &App, t: &Theme) -> El {
    let query = app.extensions_query.text.trim();
    let profile = app.profile.as_ref();
    let mut body = col().w_full().gap(6.0);
    if let Some(package) = &app.plugin_busy {
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(crate::theme::RADIUS_MD)
                .fill(t.info_bg)
                .child(rune::icon(&icons::OUTLINE_ROTATE_CLOCKWISE, 14.0).color(t.info))
                .child(
                    text(crate::t!(
                        "extensions.installed.changing",
                        package = package
                    ))
                    .font(FONT_SMALL)
                    .color(t.info),
                ),
        );
    }
    let (settings_el, settings_count) = settings_groups(app, t);
    let (api_keys_el, api_keys_count) = api_keys_group(app, t);
    let sections = profile.map_or_else(Vec::new, |profile| {
        super::search::plugin_sections(&profile.plugins, query, plugin_state_label)
    });
    let composed_count: usize = sections.iter().map(|(_, rows)| rows.len()).sum();
    let bundles = app.sdk_bundles.as_deref().map_or_else(Vec::new, |bundles| {
        super::search::filter_bundles(bundles, query, bundle_state_label)
    });
    let matched = settings_count + api_keys_count + composed_count + bundles.len();
    if !query.is_empty() && profile.is_some() && matched == 0 {
        return body.child(super::search::no_matches(app, t));
    }
    body = body.child(settings_el);
    body = body.child(api_keys_el);
    match profile {
        None => {
            body = body.child(panel::empty(
                t,
                &icons::EXTENSIONS,
                crate::t!("extensions.installed.no_profile_title"),
                app.panel_error
                    .as_deref()
                    .unwrap_or(crate::t!("extensions.installed.no_profile_body")),
                vec![panel::action(
                    t,
                    &icons::REFRESH,
                    crate::t!("panel.refresh"),
                    |app: &mut App| app.refresh_panels(),
                )],
            ));
        }
        Some(_) => {
            for (section, plugins) in &sections {
                body = body.child(panel::group_label(
                    t,
                    &format!("@deepseek-ai/dsh-{section}"),
                ));
                let mut rows = col().w_full().gap(4.0);
                for plugin in plugins {
                    let live = app.sdk_plugins.as_ref().and_then(|plugins| {
                        plugins.iter().find(|row| row.module == plugin.package)
                    });
                    let installed = app.plugin_versions.get(&plugin.package).map(String::as_str);
                    let latest = app
                        .plugin_updates
                        .as_ref()
                        .and_then(|updates| updates.get(&plugin.package))
                        .map(String::as_str);
                    let update = latest.filter(|latest| installed != Some(*latest));
                    rows = rows.child(plugin_row(t, plugin, live, installed, update));
                }
                body = body.child(rows);
            }
        }
    }
    if let Some(error) = &app.bundle_error {
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(crate::theme::RADIUS_MD)
                .fill(t.raised)
                .border(crate::theme::HAIRLINE, t.hairline)
                .child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap()),
        );
    }
    if app
        .sdk_bundles
        .as_ref()
        .is_some_and(|bundles| !bundles.is_empty())
        && !bundles.is_empty()
    {
        body = body.child(panel::group_label(
            t,
            crate::t!("extensions.installed.bundles"),
        ));
        let mut rows = col().w_full().gap(4.0);
        for bundle in &bundles {
            let busy = app.bundle_busy.as_deref() == Some(bundle.name.as_str());
            rows = rows.child(bundle_row(t, bundle, busy));
        }
        body = body.child(rows);
    }
    body = body.child(
        row().w_full().pt(12.0).child(
            text(crate::t!("extensions.installed.installs_note"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        ),
    );
    body
}

fn plugin_state_label(plugin: &crate::dsh_state::PluginRow) -> String {
    match plugin.state {
        PluginState::Enabled => crate::t!("extensions.state.enabled").to_string(),
        PluginState::Disabled => crate::t!("extensions.state.disabled").to_string(),
        PluginState::Conditional => crate::t!("extensions.state.conditional").to_string(),
    }
}

fn bundle_state_label(bundle: &crate::host_state::SdkBundle) -> String {
    if bundle.installed {
        crate::t!("extensions.installed.installed").to_string()
    } else {
        crate::t!("extensions.installed.not_installed").to_string()
    }
}

fn bundle_row(t: &Theme, bundle: &crate::host_state::SdkBundle, busy: bool) -> El {
    let name = bundle.name.clone();
    let kind = crate::app::bundles::bundle_kind(bundle);
    let state_label = bundle_state_label(bundle);
    let color = if bundle.installed && bundle.enabled {
        t.success
    } else {
        t.text_faint
    };
    let press_name = name.clone();
    let details_press_name = name.clone();
    let mut card = row()
        .key(format!("bundle-{}", bundle.name))
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(crate::theme::RADIUS_MD)
        .fill(t.raised)
        .border(crate::theme::HAIRLINE, t.hairline)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(bundle.name.clone())
        .focusable(true)
        .tab_always(true)
        .focus_on_press()
        .press_on_return()
        .on_press(move |app: &mut App| app.open_bundle_detail(&press_name))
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
                            panel::badge(
                                t,
                                crate::t!("extensions.installed.optional"),
                                t.text_faint,
                            )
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
        .child(text(state_label).font(FONT_CAPTION).color(color))
        .child(
            rune::el()
                .key(format!("bundle-details-{}", bundle.name))
                .h(28.0)
                .px(7.0)
                .center()
                .radius(crate::theme::RADIUS_SM)
                .border(crate::theme::HAIRLINE, t.hairline)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(crate::t!("extensions.installed.details_label"))
                .focusable(true)
                .tab_always(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.open_bundle_detail(&details_press_name))
                .child(
                    text(crate::t!("extensions.installed.details"))
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                ),
        );
    match kind {
        crate::app::bundles::BundleKind::Core => {
            card = card.child(panel::badge(
                t,
                crate::t!("extensions.installed.core"),
                t.text_faint,
            ));
        }
        crate::app::bundles::BundleKind::Installed => {
            let enable = !bundle.enabled;
            let action_name = name.clone();
            card = card.child(
                rune::el()
                    .key(format!("bundle-toggle-{}", bundle.name))
                    .h(28.0)
                    .px(7.0)
                    .center()
                    .radius(crate::theme::RADIUS_SM)
                    .border(crate::theme::HAIRLINE, t.hairline)
                    .hover(t.hover)
                    .cursor(rune::Cursor::Pointer)
                    .role("button")
                    .label(if enable {
                        crate::t!("extensions.installed.enable_bundle_label")
                    } else {
                        crate::t!("extensions.installed.disable_bundle_label")
                    })
                    .focusable(true)
                    .tab_always(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.install_bundle(&action_name))
                    .child(
                        text(if busy {
                            crate::t!("dialogs.install_plugin.working")
                        } else if enable {
                            crate::t!("extensions.state.enable")
                        } else {
                            crate::t!("extensions.state.disable")
                        })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                    ),
            );
        }
        crate::app::bundles::BundleKind::Available => {
            let action_name = name.clone();
            card = card.child(
                rune::el()
                    .key(format!("bundle-toggle-{}", bundle.name))
                    .h(28.0)
                    .px(7.0)
                    .center()
                    .radius(crate::theme::RADIUS_SM)
                    .border(crate::theme::HAIRLINE, t.hairline)
                    .hover(t.hover)
                    .cursor(rune::Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("extensions.installed.enable_bundle_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.install_bundle(&action_name))
                    .child(
                        text(if busy {
                            crate::t!("dialogs.install_plugin.working")
                        } else {
                            crate::t!("extensions.state.enable")
                        })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                    ),
            );
        }
        crate::app::bundles::BundleKind::Catalog => {
            let action_name = name.clone();
            card = card.child(
                rune::el()
                    .key(format!("bundle-install-{}", bundle.name))
                    .h(28.0)
                    .px(7.0)
                    .center()
                    .radius(crate::theme::RADIUS_SM)
                    .border(crate::theme::HAIRLINE, t.hairline)
                    .hover(t.hover)
                    .cursor(rune::Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("extensions.bundle_detail.install_label"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.install_bundle(&action_name))
                    .child(
                        text(if busy {
                            crate::t!("dialogs.install_plugin.working")
                        } else {
                            crate::t!("extensions.bundle_detail.install_label")
                        })
                        .font(FONT_CAPTION)
                        .color(t.text_tertiary),
                    ),
            );
        }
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
    let entry_id = if plugin.rune_patch {
        None
    } else {
        live.map(|row| row.id.clone())
    };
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
        .radius(crate::theme::RADIUS_MD)
        .fill(t.raised)
        .border(crate::theme::HAIRLINE, t.hairline)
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
            panel::badge(
                t,
                &crate::t!("extensions.installed.registry_badge", update = update),
                t.info,
            )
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
                .h(28.0)
                .px(7.0)
                .center()
                .radius(crate::theme::RADIUS_SM)
                .border(crate::theme::HAIRLINE, t.hairline)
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
                if core {
                    crate::t!("extensions.installed.core")
                } else {
                    crate::t!("extensions.installed.read_only")
                },
                t.text_faint,
            )
        } else {
            rune::el()
                .key(format!("plugin-toggle-{}", plugin.id))
                .h(28.0)
                .px(7.0)
                .center()
                .radius(crate::theme::RADIUS_SM)
                .border(crate::theme::HAIRLINE, t.hairline)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label(if enable {
                    crate::t!("extensions.installed.enable_label")
                } else {
                    crate::t!("extensions.installed.disable_label")
                })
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
                    text(if enable {
                        crate::t!("extensions.state.enable")
                    } else {
                        crate::t!("extensions.state.disable")
                    })
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
                )
        })
}
