use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use rune::{Cursor, El, Tx, col, el, row, text};

pub(super) fn settings_models(app: &App, t: &Theme) -> El {
    if app.provider_detail.is_some() {
        return super::provider_detail::view(app, t);
    }
    let mut page = col().w_full().gap(8.0);
    page = page.child(
        col()
            .w_full()
            .padding(10.0)
            .gap(3.0)
            .radius(RADIUS_MD)
            .fill(t.raised)
            .border(crate::theme::HAIRLINE, t.hairline)
            .child(
                row()
                    .w_full()
                    .child(
                        text(crate::t!("settings.models.current_route"))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(el().grow(1.0))
                    .child(
                        button(t, crate::t!("settings.models.change_model"), false, false)
                            .on_press(|app: &mut App| app.overlay = Overlay::Model),
                    ),
            )
            .child(
                text(format!("{} · {}", app.config.provider, app.config.model))
                    .font(FONT_UI_MED)
                    .color(t.text),
            )
            .child(
                text(crate::t!(
                    "settings.models.reasoning",
                    effort = app
                        .config
                        .effort
                        .as_deref()
                        .unwrap_or(crate::t!("settings.models.provider_default"))
                ))
                .font(FONT_SMALL)
                .color(t.text_faint),
            ),
    );
    page = page.child(
        row()
            .w_full()
            .center_y()
            .pt(4.0)
            .child(
                text(crate::t!("settings.models.providers_heading"))
                    .font(FONT_UI_MED)
                    .color(t.text),
            )
            .child(el().grow(1.0))
            .child(
                button(t, crate::t!("settings.models.add_provider"), false, false)
                    .key("settings-add-provider")
                    .on_press(|app: &mut App| app.open_integrations_from_settings()),
            ),
    );
    if let Some(profile) = &app.profile {
        for route in &profile.routes {
            let provider_id = route.provider.clone();
            let mut route_row = row()
                .key(format!("settings-route-{}", route.label))
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .center_y()
                .radius(RADIUS_MD)
                .border(crate::theme::HAIRLINE, t.hairline)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(route.label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.open_provider_detail(&provider_id))
                .child(
                    text(route.label.clone())
                        .font(FONT_UI)
                        .color(t.text)
                        .grow(1.0),
                );
            if route.provider == app.config.provider {
                route_row = route_row.child(
                    text(crate::t!("settings.models.default_label"))
                        .font(FONT_CAPTION)
                        .color(t.success),
                );
            }
            route_row = route_row
                .child(
                    text(route.provider.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(
                    text(crate::t!(
                        "settings.models.model_count",
                        count = route.models.len()
                    ))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
                );
            page = page.child(route_row);
        }
    } else {
        page = page.child(
            text(crate::t!("settings.models.profile_not_loaded"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page = page.child(
        text(crate::t!("settings.models.agent_presets"))
            .font(FONT_UI_MED)
            .color(t.text)
            .pt(6.0),
    );
    if let Some(presets) = &app.sdk_presets {
        if presets.is_empty() {
            page = page.child(
                text(crate::t!("settings.models.no_presets"))
                    .font(FONT_SMALL)
                    .color(t.text_faint),
            );
        }
        for preset in presets {
            let label = preset
                .name
                .clone()
                .unwrap_or_else(|| crate::host_state::preset_label(&preset.id));
            let mut row_el = row()
                .key(format!("settings-preset-{}", preset.id))
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .radius(RADIUS_MD)
                .border(crate::theme::HAIRLINE, t.hairline)
                .child(text(label).font(FONT_UI).color(t.text).grow(1.0))
                .child(text(preset.id.clone()).font(FONT_CODE).color(t.text_faint));
            if preset.is_default {
                row_el = row_el.child(
                    text(crate::t!("settings.models.default_label"))
                        .font(FONT_CAPTION)
                        .color(t.success),
                );
            }
            if let Some(broken) = &preset.broken {
                row_el = row_el.child(text(broken.clone()).font(FONT_CAPTION).color(t.danger));
            } else if !preset.is_default {
                let preset_id = preset.id.clone();
                row_el = row_el.child(
                    button(t, crate::t!("settings.models.make_default"), false, false).on_press(
                        move |app: &mut App, tx: &mut Tx| {
                            app.set_default_preset(preset_id.clone(), tx);
                        },
                    ),
                );
            }
            let edit_id = preset.id.clone();
            row_el = row_el.child(
                button(t, crate::t!("settings.models.edit"), false, false).on_press(
                    move |app: &mut App, tx: &mut Tx| {
                        app.open_preset_editor(edit_id.clone(), tx);
                    },
                ),
            );
            page = page.child(row_el);
        }
    } else {
        page = page.child(
            text(crate::t!("settings.models.loading_presets"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page = page.child(
        text(crate::t!("settings.models.subagent_models"))
            .font(FONT_UI_MED)
            .color(t.text)
            .pt(6.0),
    );
    let subagent = app
        .settings_namespaces
        .as_deref()
        .and_then(crate::settings_form::subagent_namespace)
        .map(crate::settings_form::subagent_value);
    match subagent {
        Some((enabled, allowed, default)) => {
            let allowed_for_toggle_enabled = allowed.clone();
            let default_for_toggle_enabled = default.clone();
            let unnamed = default
                .as_ref()
                .map(|route| crate::model::session::model_label(&route.model))
                .unwrap_or_else(|| crate::t!("settings.models.parent_route").to_string());
            page = page
                .child(
                    row()
                        .w_full()
                        .padding(8.0)
                        .gap(8.0)
                        .radius(RADIUS_MD)
                        .border(crate::theme::HAIRLINE, t.hairline)
                        .child(
                            text(if enabled {
                                crate::t!("settings.models.delegation_on")
                            } else {
                                crate::t!("settings.models.delegation_off")
                            })
                            .font(FONT_UI)
                            .color(t.text)
                            .grow(1.0),
                        )
                        .child(
                            button(
                                t,
                                if enabled {
                                    crate::t!("settings.models.turn_off")
                                } else {
                                    crate::t!("settings.models.turn_on")
                                },
                                false,
                                false,
                            )
                            .on_press(
                                move |app: &mut App, tx: &mut Tx| {
                                    app.save_subagent_models(
                                        !enabled,
                                        &allowed_for_toggle_enabled,
                                        &default_for_toggle_enabled,
                                        tx,
                                    );
                                },
                            ),
                        ),
                )
                .child(
                    text(crate::t!(
                        "settings.models.delegation_default",
                        route = unnamed
                    ))
                    .font(FONT_SMALL)
                    .color(t.text_faint),
                );
            let mut catalog = Vec::new();
            if let Some(profile) = &app.profile {
                for route in &profile.routes {
                    for model in &route.models {
                        catalog.push(crate::settings_form::ModelRoute {
                            provider: route.provider.clone(),
                            model: model.clone(),
                        });
                    }
                }
            }
            for route in &catalog {
                let is_allowed = allowed.contains(route);
                let is_default = default.as_ref() == Some(route);
                let label = crate::model::session::model_label(&route.model);
                let mut row_el = row()
                    .key(format!(
                        "settings-subagent-{}-{}",
                        route.provider, route.model
                    ))
                    .w_full()
                    .padding(8.0)
                    .gap(8.0)
                    .radius(RADIUS_MD)
                    .border(crate::theme::HAIRLINE, t.hairline)
                    .child(text(label).font(FONT_UI).color(t.text).grow(1.0))
                    .child(
                        text(route.provider.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    );
                if is_default {
                    row_el = row_el.child(
                        text(crate::t!("settings.models.default_label"))
                            .font(FONT_CAPTION)
                            .color(t.success),
                    );
                }
                if is_allowed && !is_default {
                    let route_for_default = route.clone();
                    let allowed_for_default = allowed.clone();
                    row_el = row_el.child(
                        button(t, crate::t!("settings.models.use_as_default"), false, false)
                            .on_press(move |app: &mut App, tx: &mut Tx| {
                                app.save_subagent_models(
                                    enabled,
                                    &allowed_for_default,
                                    &Some(route_for_default.clone()),
                                    tx,
                                );
                            }),
                    );
                }
                let route_for_toggle = route.clone();
                let allowed_for_toggle = allowed.clone();
                let default_for_toggle = default.clone();
                row_el = row_el.child(
                    button(
                        t,
                        if is_allowed {
                            crate::t!("settings.models.remove")
                        } else {
                            crate::t!("settings.models.allow")
                        },
                        false,
                        false,
                    )
                    .on_press(move |app: &mut App, tx: &mut Tx| {
                        let next = crate::settings_form::subagent_toggle(
                            &allowed_for_toggle,
                            &route_for_toggle,
                        );
                        let next_default = crate::settings_form::subagent_default_after(
                            &next,
                            &default_for_toggle,
                        );
                        app.save_subagent_models(enabled, &next, &next_default, tx);
                    }),
                );
                page = page.child(row_el);
            }
            for route in allowed.iter().filter(|route| !catalog.contains(route)) {
                let label = crate::model::session::model_label(&route.model);
                let route_for_toggle = route.clone();
                let allowed_for_toggle = allowed.clone();
                let default_for_toggle = default.clone();
                page = page.child(
                    row()
                        .w_full()
                        .padding(8.0)
                        .gap(8.0)
                        .radius(RADIUS_MD)
                        .border(crate::theme::HAIRLINE, t.hairline)
                        .child(text(label).font(FONT_UI).color(t.text).grow(1.0))
                        .child(
                            text(crate::t!("settings.models.saved_route_not_in_catalog"))
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        )
                        .child(
                            button(t, crate::t!("settings.models.remove"), false, false).on_press(
                                move |app: &mut App, tx: &mut Tx| {
                                    let next = crate::settings_form::subagent_toggle(
                                        &allowed_for_toggle,
                                        &route_for_toggle,
                                    );
                                    let next_default = crate::settings_form::subagent_default_after(
                                        &next,
                                        &default_for_toggle,
                                    );
                                    app.save_subagent_models(enabled, &next, &next_default, tx);
                                },
                            ),
                        ),
                );
            }
            if let Some(error) = &app.settings_error {
                page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger));
            }
        }
        None => {
            page = page.child(
                text(if app.settings_namespaces.is_some() {
                    crate::t!("settings.models.subagent_not_mounted")
                } else {
                    crate::t!("settings.models.subagent_loading")
                })
                .font(FONT_SMALL)
                .color(t.text_faint),
            );
        }
    }
    page.child(
        text(crate::t!("settings.models.applying_route_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}
