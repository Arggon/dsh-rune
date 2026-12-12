//! Installed extensions: composed profile plugins and bundles.

use rune::{Cursor, El, col, el, row, text};

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, Theme};
use crate::ui::dialogs::button;
use crate::ui::panel;

pub(super) fn settings_groups(app: &App, t: &Theme) -> (El, usize) {
    let query = app.extensions_query.text.trim();
    let mut body = col().w_full().gap(4.0);
    if query.is_empty() {
        body = body.child(panel::group_label(
            t,
            crate::t!("extensions.installed.built_in_settings"),
        ));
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
            body = body.child(panel::group_label(
                t,
                crate::t!("extensions.installed.advanced_settings"),
            ));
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
        if crate::ui::extensions::search::builtin_matches_query(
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
            .child(panel::group_label(
                t,
                crate::t!("extensions.installed.built_in_settings"),
            ))
            .child(builtin_rows);
    }
    let mut advanced_list = col().w_full().gap(4.0);
    let mut advanced_count = 0;
    for name in &advanced {
        let field_count = rows
            .iter()
            .find(|row| &row.ns == name)
            .map_or(0, |row| crate::settings_form::fields(row).len());
        if crate::ui::extensions::search::advanced_matches_query(
            name,
            &advanced_description(field_count),
            query,
        ) {
            advanced_list = advanced_list.child(advanced_row(t, name, field_count));
            advanced_count += 1;
        }
    }
    if advanced_count > 0 {
        count += advanced_count;
        body = body
            .child(panel::group_label(
                t,
                crate::t!("extensions.installed.advanced_settings"),
            ))
            .child(advanced_list);
    }
    if count == 0 { (el(), 0) } else { (body, count) }
}

pub(super) fn builtin_title_description(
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
        .and_then(|bundles| {
            bundles
                .iter()
                .find(|bundle| bundle.name == group.owner.package)
        })
        .and_then(|bundle| bundle.description.clone())
        .unwrap_or_else(|| group.owner.package.clone());
    (title, description)
}

pub(super) fn builtin_row(
    app: &App,
    t: &Theme,
    group: &crate::settings_form::PluginSettingsGroup,
) -> El {
    let (title, description) = builtin_title_description(app, group);
    let namespaces = group.namespaces.clone();
    let press_title = title.clone();
    let press_description = description.clone();
    row()
        .key(format!(
            "builtin-plugin-{}",
            group.namespaces.first().map_or("", String::as_str)
        ))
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
        .child(crate::ui::extensions::detail::initial_box(t, &title))
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(1.0)
                .grow(1.0)
                .child(
                    text(title)
                        .font(FONT_UI)
                        .color(t.text)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(description)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
}

pub(super) fn advanced_description(field_count: usize) -> String {
    if field_count == 1 {
        crate::t!("extensions.installed.advanced_description_one").to_string()
    } else {
        crate::t!(
            "extensions.installed.advanced_description",
            count = field_count
        )
        .to_string()
    }
}

pub(super) fn advanced_row(t: &Theme, name: &str, field_count: usize) -> El {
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
        .child(crate::ui::extensions::detail::initial_box(t, &title))
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .gap(1.0)
                .grow(1.0)
                .child(
                    text(title)
                        .font(FONT_UI)
                        .color(t.text)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(description)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate(),
                ),
        )
}

pub(super) fn api_keys_group(app: &App, t: &Theme) -> (El, usize) {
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
            let status = app
                .credential_info
                .as_ref()
                .and_then(|info| info.get(reference));
            let label = if status.is_some_and(|status| status.configured) {
                crate::t!("settings.config.configured").to_string()
            } else if status.is_some() {
                crate::t!("settings.config.not_set").to_string()
            } else {
                crate::t!("settings.config.unknown").to_string()
            };
            crate::ui::extensions::search::api_key_matches_query(reference, &label, query)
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
        let status = app
            .credential_info
            .as_ref()
            .and_then(|info| info.get(reference));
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
                button(
                    t,
                    if configured {
                        crate::t!("settings.config.replace")
                    } else {
                        crate::t!("settings.config.set")
                    },
                    false,
                    false,
                )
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
                button(t, crate::t!("settings.config.remove"), false, false).on_press(
                    move |app: &mut App, tx: &mut rune::Tx| {
                        app.remove_credential(&reference, tx);
                    },
                ),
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
