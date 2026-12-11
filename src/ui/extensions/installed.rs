//! Installed extensions: composed profile plugins and bundles.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, Overlay};
use crate::dsh_state::PluginState;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, Theme};
use crate::ui::dialogs::button;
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
            app.plugin_install_is_bundle = false;
            app.overlay = Overlay::InstallPlugin { action: crate::dsh_state::PluginAction::Add };
        }),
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
                vec![panel::action(t, &icons::REFRESH, crate::t!("panel.refresh"), |app: &mut App| {
                    app.refresh_panels()
                })],
            ));
        }
        Some(_) => {
            for (section, plugins) in &sections {
                body = body.child(panel::group_label(t, &format!("@deepseek-ai/dsh-{section}")));
                let mut rows = col().w_full().gap(4.0);
                for plugin in plugins {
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
    if let Some(error) = &app.bundle_error {
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(6.0)
                .fill(t.raised)
                .border(1.0, t.hairline_weak)
                .child(
                    text(error.clone())
                        .font(FONT_SMALL)
                        .color(t.danger)
                        .wrap(),
                ),
        );
    }
    if app.sdk_bundles.as_ref().is_some_and(|bundles| !bundles.is_empty())
        && !bundles.is_empty()
    {
        body = body.child(panel::group_label(t, crate::t!("extensions.installed.bundles")));
        let mut rows = col().w_full().gap(4.0);
        for bundle in &bundles {
            let busy = app.bundle_busy.as_deref() == Some(bundle.name.as_str());
            rows = rows.child(bundle_row(t, bundle, busy));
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

fn bundle_row(
    t: &Theme,
    bundle: &crate::host_state::SdkBundle,
    busy: bool,
) -> El {
    let name = bundle.name.clone();
    let kind = crate::app::bundles::bundle_kind(bundle);
    let state_label = bundle_state_label(bundle);
    let color = if bundle.installed && bundle.enabled { t.success } else { t.text_faint };
    let press_name = name.clone();
    let details_press_name = name.clone();
    let mut card = row()
        .key(format!("bundle-{}", bundle.name))
        .w_full()
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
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
        .child(text(state_label).font(FONT_CAPTION).color(color))
        .child(
            rune::el()
                .key(format!("bundle-details-{}", bundle.name))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .border(1.0, t.hairline_weak)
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
            card = card.child(panel::badge(t, crate::t!("extensions.installed.core"), t.text_faint));
        }
        crate::app::bundles::BundleKind::Installed => {
            let enable = !bundle.enabled;
            let action_name = name.clone();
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
                    .label(if enable { crate::t!("extensions.installed.enable_bundle_label") } else { crate::t!("extensions.installed.disable_bundle_label") })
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
                    .h(22.0)
                    .px(7.0)
                    .center()
                    .radius(4.0)
                    .border(1.0, t.hairline_weak)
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
                    .h(22.0)
                    .px(7.0)
                    .center()
                    .radius(4.0)
                    .border(1.0, t.hairline_weak)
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
    // A Rune-patch entry toggles through the profile overlay path: the
    // live manager writes its override below the Rune patch, where the
    // composer skips it.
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

fn settings_groups(app: &App, t: &Theme) -> (El, usize) {
    let query = app.extensions_query.text.trim();
    let mut body = col().w_full().gap(4.0);
    if query.is_empty() {
        body = body.child(panel::group_label(t, crate::t!("extensions.installed.built_in_settings")));
        let Some(rows) = &app.settings_namespaces else {
            return (
                body.child(
                    row().w_full().padding(10.0).child(
                        text(if app.settings_loading() {
                            crate::t!("settings.config.loading")
                        } else {
                            crate::t!("settings.config.runtime_not_ready")
                        })
                        .font(FONT_SMALL)
                        .color(t.text_faint),
                    ),
                ),
                0,
            );
        };
        if rows.is_empty() {
            return (
                body.child(
                    row().w_full().padding(10.0).child(
                        text(crate::t!("settings.config.no_entries"))
                            .font(FONT_SMALL)
                            .color(t.text_faint),
                    ),
                ),
                0,
            );
        }
        let owners = app.settings_plugin_owners();
        let (groups, advanced) = crate::settings_form::group_namespaces(rows, &owners);
        let count = groups.len() + advanced.len();
        for group in &groups {
            body = body.child(builtin_row(app, t, group));
        }
        if !advanced.is_empty() {
            body = body.child(panel::group_label(t, crate::t!("extensions.installed.advanced_settings")));
            let mut list = col().w_full().gap(4.0);
            for name in &advanced {
                let field_count = rows
                    .iter()
                    .find(|row| &row.ns == name)
                    .map_or(0, |row| crate::settings_form::fields(row).len());
                list = list.child(advanced_row(t, name, field_count));
            }
            body = body.child(list);
        }
        return (body, count);
    }
    let Some(rows) = &app.settings_namespaces else {
        return (el(), 0);
    };
    if rows.is_empty() {
        return (el(), 0);
    }
    let owners = app.settings_plugin_owners();
    let (groups, advanced) = crate::settings_form::group_namespaces(rows, &owners);
    let mut count = 0;
    let mut builtin_rows = col().w_full().gap(4.0);
    let mut builtin_count = 0;
    for group in &groups {
        let (title, description) = builtin_title_description(app, group);
        if super::search::builtin_matches_query(
            &title,
            &group.owner.id,
            &group.owner.package,
            &description,
            query,
        ) {
            builtin_rows = builtin_rows.child(builtin_row(app, t, group));
            builtin_count += 1;
        }
    }
    if builtin_count > 0 {
        count += builtin_count;
        body = body
            .child(panel::group_label(t, crate::t!("extensions.installed.built_in_settings")))
            .child(builtin_rows);
    }
    let mut advanced_list = col().w_full().gap(4.0);
    let mut advanced_count = 0;
    for name in &advanced {
        let field_count = rows
            .iter()
            .find(|row| &row.ns == name)
            .map_or(0, |row| crate::settings_form::fields(row).len());
        if super::search::advanced_matches_query(name, &advanced_description(field_count), query) {
            advanced_list = advanced_list.child(advanced_row(t, name, field_count));
            advanced_count += 1;
        }
    }
    if advanced_count > 0 {
        count += advanced_count;
        body = body
            .child(panel::group_label(t, crate::t!("extensions.installed.advanced_settings")))
            .child(advanced_list);
    }
    if count == 0 {
        (el(), 0)
    } else {
        (body, count)
    }
}

fn builtin_title_description(
    app: &App,
    group: &crate::settings_form::PluginSettingsGroup,
) -> (String, String) {
    let title = group
        .owner
        .id
        .rsplit(':')
        .next()
        .unwrap_or(&group.owner.id)
        .to_string();
    let description = app
        .sdk_bundles
        .as_deref()
        .and_then(|bundles| bundles.iter().find(|bundle| bundle.name == group.owner.package))
        .and_then(|bundle| bundle.description.clone())
        .unwrap_or_else(|| group.owner.package.clone());
    (title, description)
}

fn builtin_row(
    app: &App,
    t: &Theme,
    group: &crate::settings_form::PluginSettingsGroup,
) -> El {
    let (title, description) = builtin_title_description(app, group);
    let namespaces = group.namespaces.clone();
    let press_title = title.clone();
    let press_description = description.clone();
    row()
        .key(format!("builtin-plugin-{}", group.namespaces.first().map_or("", String::as_str)))
        .w_full()
        .min_h(38.0)
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(title.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.open_plugin_detail(&press_title, &press_description, namespaces.clone());
        })
        .child(super::detail::initial_box(t, &title))
        .child(
            col().w_full().min_w(0.0).gap(1.0).grow(1.0)
                .child(text(title).font(FONT_UI).color(t.text).single_line().truncate())
                .child(text(description).font(FONT_CAPTION).color(t.text_faint).single_line().truncate()),
        )
}

fn advanced_description(field_count: usize) -> String {
    if field_count == 1 {
        crate::t!("extensions.installed.advanced_description_one").to_string()
    } else {
        crate::t!("extensions.installed.advanced_description", count = field_count).to_string()
    }
}

fn advanced_row(t: &Theme, name: &str, field_count: usize) -> El {
    let title = name.to_string();
    let description = advanced_description(field_count);
    let press_title = title.clone();
    let press_description = description.clone();
    row()
        .key(format!("advanced-namespace-{name}"))
        .w_full()
        .min_h(38.0)
        .padding(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(t.raised)
        .border(1.0, t.hairline_weak)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(title.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| {
            app.open_plugin_detail(&press_title, &press_description, vec![press_title.clone()]);
        })
        .child(super::detail::initial_box(t, &title))
        .child(
            col().w_full().min_w(0.0).gap(1.0).grow(1.0)
                .child(text(title).font(FONT_UI).color(t.text).single_line().truncate())
                .child(text(description).font(FONT_CAPTION).color(t.text_faint).single_line().truncate()),
        )
}

fn api_keys_group(app: &App, t: &Theme) -> (El, usize) {
    let Some(rows) = &app.settings_namespaces else {
        return (el(), 0);
    };
    let query = app.extensions_query.text.trim();
    // Provider-tied references live on the provider detail page in
    // Settings > Models; only untied references stay in this group.
    let tied = crate::settings_form::provider_tied_refs(rows);
    let mut refs: Vec<String> = crate::settings_form::credential_refs(rows)
        .into_iter()
        .filter(|reference| !tied.contains(reference))
        .collect();
    if !query.is_empty() {
        refs.retain(|reference| {
            let status = app.credential_info.as_ref().and_then(|info| info.get(reference));
            let label = if status.is_some_and(|status| status.configured) {
                crate::t!("settings.config.configured").to_string()
            } else if status.is_some() {
                crate::t!("settings.config.not_set").to_string()
            } else {
                crate::t!("settings.config.unknown").to_string()
            };
            super::search::api_key_matches_query(reference, &label, query)
        });
    }
    if refs.is_empty() {
        return (el(), 0);
    }
    let count = refs.len();
    let mut body = col().w_full().gap(4.0);
    body = body.child(panel::group_label(t, crate::t!("settings.config.api_keys")));
    let mut list = col().w_full().gap(4.0);
    for reference in &refs {
        let status = app.credential_info.as_ref().and_then(|info| info.get(reference));
        let configured = status.is_some_and(|status| status.configured);
        let mut line = row()
            .key(format!("api-key-{reference}"))
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(t.raised)
            .border(1.0, t.hairline_weak)
            .child(
                text(reference.clone())
                    .font(FONT_CODE)
                    .color(t.text_secondary)
                    .grow(1.0),
            )
            .child(
                text(match status {
                    Some(status) if status.configured => status
                        .masked
                        .clone()
                        .unwrap_or_else(|| crate::t!("settings.config.configured").into()),
                    Some(_) => crate::t!("settings.config.not_set").into(),
                    None => crate::t!("settings.config.unknown").into(),
                })
                .font(FONT_CAPTION)
                .color(if configured { t.success } else { t.text_faint }),
            )
            .child(
                button(t, if configured { crate::t!("settings.config.replace") } else { crate::t!("settings.config.set") }, false, false)
                    .on_press({
                        let reference = reference.clone();
                        move |app: &mut App, tx: &mut rune::Tx| {
                            app.open_credential(&reference, tx);
                        }
                    }),
            );
        if configured {
            let reference = reference.clone();
            line = line.child(
                button(t, crate::t!("settings.config.remove"), false, false)
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.remove_credential(&reference, tx);
                    }),
            );
        }
        list = list.child(line);
    }
    body = body.child(list).child(
        row().w_full().pt(4.0).child(
            text(crate::t!("settings.config.write_only_note"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        ),
    );
    (body, count)
}
