//! Integrations dialog: connected providers, the add-provider template
//! catalog, and the per-template add form. Templates come from
//! `provider_templates`, which only lists routes the pi-ai repertoire
//! can add end-to-end; submitting runs the same validated profile
//! patch path as every other profile write.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::provider_templates::{TemplateSection, provider_templates, template_matches};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

use super::model_picker::section_heading;
use super::{button, modal};
use crate::ui::settings::shared::{back_row, field};

/// Mount the integrations dialog: catalog list, or one template's form.
pub(super) fn integrations(app: &App, t: &Theme, layer: &mut Vec<El>) {
    let in_form = app.integrations_template.is_some();
    let body = if in_form {
        form_body(app, t)
    } else {
        catalog_body(app, t)
    };
    let footer = if in_form {
        row()
            .w_full()
            .padding(12.0)
            .gap(8.0)
            .justify_end()
            .child(
                button(t, crate::t!("dialogs.common.cancel"), false, false)
                    .on_press(|app: &mut App| app.close_integrations_template()),
            )
            .child(
                button(
                    t,
                    crate::t!("dialogs.model.add_provider"),
                    true,
                    app.profile_busy,
                )
                .disabled(app.profile_busy)
                .on_press(|app: &mut App, tx: &mut Tx| app.submit_provider_form(tx)),
            )
    } else {
        row().w_full().padding(12.0).justify_end().child(
            button(t, crate::t!("dialogs.common.close"), false, false)
                .on_press(|app: &mut App| app.close_integrations()),
        )
    };
    modal(
        "integrations-dialog",
        crate::t!("dialogs.integrations.title"),
        520.0,
    )
    .on_close(|app: &mut App| app.close_integrations())
    .child(body)
    .footer(footer)
    .build(t.kit(), layer);
}

fn connected_route_matches(route: &crate::dsh_state::ProviderRoute, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || route.label.to_lowercase().contains(&needle)
        || route.provider.to_lowercase().contains(&needle)
        || route
            .models
            .iter()
            .any(|model| model.to_lowercase().contains(&needle))
}

fn catalog_body(app: &App, t: &Theme) -> El {
    let query = app.integrations_query.text.trim().to_string();
    let field = rune::text_input(&app.integrations_query, FONT_UI)
        .key("integrations-search")
        .autofocus()
        .label(crate::t!("dialogs.integrations.search_placeholder"))
        .placeholder(
            crate::t!("dialogs.integrations.search_placeholder"),
            t.text_faint,
        )
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.integrations_query);
    let mut body = col().w_full().padding(16.0).gap(4.0);
    body = body.child(back_row(
        t,
        "integrations-back",
        crate::t!("dialogs.common.back"),
        |app: &mut App| {
            app.close_integrations();
        },
    ));
    body = body.child(
        text(crate::t!("dialogs.integrations.subtitle"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap()
            .px(4.0)
            .pb(4.0),
    );
    body = body.child(
        row()
            .w_full()
            .padding(8.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_MD)
            .fill(t.raised)
            .border(1.0, t.hairline_weak)
            .child(rune::icon(&icons::MAGNIFYING_GLASS, 14.0).color(t.text_faint))
            .child(el().w_full().min_w(0.0).child(field)),
    );
    let routes = app.model_picker_routes();
    let connected: Vec<_> = routes
        .iter()
        .filter(|route| connected_route_matches(route, &query))
        .collect();
    let mut any_visible = !connected.is_empty();
    if any_visible {
        body = body.child(section_heading(
            t,
            crate::t!("dialogs.integrations.connected"),
            "",
        ));
    }
    for route in &connected {
        let mut row_el = row()
            .key(format!("integrations-connected-{}", route.provider))
            .w_full()
            .padding(10.0)
            .gap(10.0)
            .center_y()
            .radius(RADIUS_MD)
            .fill(t.raised)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(route.label.clone())
                            .font(FONT_UI)
                            .color(t.text)
                            .w_full()
                            .single_line()
                            .truncate(),
                    )
                    .child(
                        text(format!(
                            "{} · {}",
                            route.provider,
                            crate::t!("settings.models.model_count", count = route.models.len())
                        ))
                        .font(FONT_SMALL)
                        .color(t.text_faint)
                        .w_full()
                        .single_line()
                        .truncate(),
                    ),
            );
        if route.provider == app.config.provider {
            row_el = row_el.child(
                text(crate::t!("dialogs.integrations.default_badge"))
                    .font(FONT_CAPTION)
                    .color(t.success),
            );
        }
        body = body.child(row_el);
    }
    let sections = [
        (
            TemplateSection::Popular,
            crate::t!("dialogs.integrations.popular").to_string(),
        ),
        (
            TemplateSection::Services,
            crate::t!("dialogs.integrations.services").to_string(),
        ),
        (
            TemplateSection::Custom,
            crate::t!("dialogs.integrations.custom_section").to_string(),
        ),
    ];
    for (section, heading) in &sections {
        let visible: Vec<_> = provider_templates()
            .iter()
            .filter(|template| template.section == *section && template_matches(template, &query))
            .collect();
        if visible.is_empty() {
            continue;
        }
        any_visible = true;
        body = body.child(section_heading(t, heading, ""));
        for template in visible {
            let id = template.id.to_string();
            let title = if template.custom {
                crate::t!("dialogs.integrations.custom_provider").to_string()
            } else {
                template.display_name.to_string()
            };
            let sub = if template.custom {
                crate::t!("dialogs.integrations.custom_hint").to_string()
            } else {
                template.provider.to_string()
            };
            body = body.child(
                row()
                    .key(format!("integrations-template-{}", template.id))
                    .w_full()
                    .padding(10.0)
                    .gap(10.0)
                    .center_y()
                    .radius(RADIUS_MD)
                    .fill(t.raised)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(title.clone())
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| {
                        app.open_integrations_template(&id);
                        app.auto_detect_zen_proxy();
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                text(title)
                                    .font(FONT_UI_MED)
                                    .color(t.text)
                                    .w_full()
                                    .single_line()
                                    .truncate(),
                            )
                            .child(text(sub).font(FONT_SMALL).color(t.text_faint).wrap()),
                    )
                    .child(rune::icon(&icons::CHEVRON_RIGHT, 14.0).color(t.text_faint)),
            );
        }
    }
    if !any_visible && !query.is_empty() {
        body = body.child(
            text(crate::t!("dialogs.integrations.no_results", query = query))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap()
                .px(4.0)
                .pt(6.0),
        );
    }
    body
}

fn form_body(app: &App, t: &Theme) -> El {
    let template_id = app.integrations_template.as_deref().unwrap_or_default();
    let show_protocol = crate::provider_templates::template_by_id(template_id)
        .is_some_and(|template| template.custom || template.api.is_some());
    let show_base_url = crate::provider_templates::template_by_id(template_id)
        .is_some_and(|template| template.custom || template.base_url.is_some());
    let catalog_template = app.is_catalog_form_template();
    let models_hint = if catalog_template {
        crate::t!("dialogs.integrations.form_models_catalog_hint")
    } else {
        crate::t!("dialogs.integrations.form_models_hint")
    };
    let mut body = col().w_full().padding(16.0).gap(10.0);
    body = body.child(back_row(
        t,
        "integrations-form-back",
        crate::t!("dialogs.common.back"),
        |app: &mut App| {
            app.close_integrations_template();
        },
    ));
    if show_protocol {
        body = body.child(protocol_picker(app, t));
    }
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_provider_id"),
        None,
        rune::text_input(&app.provider_form_provider, FONT_UI)
            .key("provider-form-provider")
            .label(crate::t!("dialogs.integrations.form_provider_id"))
            .placeholder(
                crate::t!("dialogs.integrations.form_provider_id"),
                t.text_faint,
            )
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_provider),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_display_name"),
        None,
        rune::text_input(&app.provider_form_display_name, FONT_UI)
            .key("provider-form-name")
            .label(crate::t!("dialogs.integrations.form_display_name"))
            .placeholder(
                crate::t!("dialogs.integrations.form_display_name"),
                t.text_faint,
            )
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_display_name),
    ));
    if show_base_url {
        body = body.child(field(
            t,
            crate::t!("dialogs.integrations.form_base_url"),
            None,
            rune::text_input(&app.provider_form_base_url, FONT_UI)
                .key("provider-form-base-url")
                .label(crate::t!("dialogs.integrations.form_base_url"))
                .placeholder(
                    crate::t!("dialogs.integrations.form_base_url"),
                    t.text_faint,
                )
                .color(t.text)
                .caret(t.accent, t.selected)
                .padding(0.0)
                .w_full()
                .on_edit(|app: &mut App| &mut app.provider_form_base_url),
        ));
    }
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_api_key_env"),
        None,
        rune::text_input(&app.provider_form_api_key_env, FONT_UI)
            .key("provider-form-key-env")
            .label(crate::t!("dialogs.integrations.form_api_key_env"))
            .placeholder(
                crate::t!("dialogs.integrations.form_api_key_env"),
                t.text_faint,
            )
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_api_key_env),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_api_key"),
        Some(crate::t!("dialogs.integrations.form_api_key_hint")),
        rune::text_input(&app.provider_form_api_key, FONT_UI)
            .key("provider-form-api-key")
            .secure()
            .label(crate::t!("dialogs.integrations.form_api_key"))
            .placeholder(crate::t!("dialogs.integrations.form_api_key"), t.text_faint)
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_api_key),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_models"),
        Some(models_hint),
        rune::text_input(&app.provider_form_models, FONT_UI)
            .key("provider-form-models")
            .label(crate::t!("dialogs.integrations.form_models"))
            .placeholder(crate::t!("dialogs.integrations.form_models"), t.text_faint)
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_models),
    ));
    body = body.child(detection_section(app, t));
    if app.integrations_template.as_deref() == Some(crate::app::ZEN_PROXY_TEMPLATE) {
        body = body.child(zen_enable_row(app, t));
    }
    if let Some(error) = &app.integrations_error {
        body = body.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    body.child(
        text(crate::t!("dialogs.model.route_change_note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap(),
    )
}

fn protocol_picker(app: &App, t: &Theme) -> El {
    let mut row_el = row().focus_group().w_full().gap(6.0).center_y().flex_wrap();
    for api in crate::profile_config::SUPPORTED_APIS {
        let selected = app.provider_form_api.as_deref() == Some(api);
        let value = api.to_string();
        row_el = row_el.child(
            el().key(format!("provider-form-api-{api}"))
                .h(26.0)
                .px(9.0)
                .center()
                .radius(5.0)
                .fill(if selected {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(api)
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App| app.provider_form_api = Some(value.clone()))
                .child(
                    text(api.to_string())
                        .font(if selected { FONT_UI_MED } else { FONT_UI })
                        .color(if selected { t.text } else { t.text_tertiary }),
                ),
        );
    }
    col()
        .w_full()
        .gap(4.0)
        .child(
            text(crate::t!("dialogs.integrations.form_protocol"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(row_el)
}

/// Detect-models controls and checklist for the add form. Detection
/// runs on a worker; this renders only typed form state.
fn detection_section(app: &App, t: &Theme) -> El {
    use crate::app::ModelDetectionState;
    let detecting = matches!(app.provider_form_detection, ModelDetectionState::Detecting)
        || app.live_detection_pending();
    let label = if detecting {
        crate::t!("dialogs.integrations.detect_models_busy")
    } else {
        crate::t!("dialogs.integrations.detect_models")
    };
    let catalog_template = app.is_catalog_form_template();
    let heading = if catalog_template {
        crate::t!("dialogs.integrations.catalog_models_heading")
    } else {
        crate::t!("dialogs.integrations.detect_models_heading")
    };
    let search_placeholder = if catalog_template {
        crate::t!("dialogs.integrations.catalog_search_placeholder")
    } else {
        crate::t!("dialogs.integrations.detect_search_placeholder")
    };
    let live_catalog = app.is_live_catalog_form_template();
    let head = if catalog_template && live_catalog {
        col()
            .w_full()
            .gap(6.0)
            .child(
                text(crate::t!("dialogs.integrations.catalog_models_note"))
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .wrap(),
            )
            .child(
                row().w_full().center_y().child(
                    button(t, label, false, detecting)
                        .disabled(detecting)
                        .on_press(|app: &mut App| {
                            app.start_model_detection(false);
                        }),
                ),
            )
    } else if catalog_template {
        text(crate::t!("dialogs.integrations.catalog_models_note"))
            .font(FONT_SMALL)
            .color(t.text_faint)
            .wrap()
    } else {
        row().w_full().center_y().child(
            button(t, label, false, detecting)
                .disabled(detecting)
                .on_press(|app: &mut App| {
                    app.start_model_detection(false);
                }),
        )
    };
    let mut col_el = col().w_full().gap(6.0).child(head);
    match &app.provider_form_detection {
        ModelDetectionState::Failed(error) => {
            col_el = col_el.child(
                text(app.detection_error_text(error))
                    .font(FONT_SMALL)
                    .color(t.danger)
                    .max_lines(4)
                    .wrap(),
            );
        }
        ModelDetectionState::Done(ids) => {
            let visible = app.visible_detected_models();
            let selected = app.provider_form_detection_selection.len();
            if let Some(error) = &app.provider_form_live_warning {
                col_el = col_el.child(
                    text(app.detection_error_text(error))
                        .font(FONT_SMALL)
                        .color(t.danger)
                        .max_lines(4)
                        .wrap(),
                );
            }
            col_el = col_el
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(text(heading).font(FONT_UI_MED).color(t.text))
                        .child(
                            text(crate::t!(
                                "dialogs.integrations.detect_selected_count",
                                count = selected
                            ))
                            .font(FONT_SMALL)
                            .color(t.text_faint),
                        )
                        .child(
                            button(
                                t,
                                crate::t!("dialogs.integrations.detect_select_all"),
                                false,
                                false,
                            )
                            .on_press(|app: &mut App| app.select_all_detected()),
                        )
                        .child(
                            button(
                                t,
                                crate::t!("dialogs.integrations.detect_select_none"),
                                false,
                                false,
                            )
                            .on_press(|app: &mut App| app.select_none_detected()),
                        ),
                )
                .child(
                    rune::text_input(&app.provider_form_detect_filter, FONT_UI)
                        .key("provider-form-detect-filter")
                        .label(search_placeholder)
                        .placeholder(search_placeholder, t.text_faint)
                        .color(t.text)
                        .caret(t.accent, t.selected)
                        .padding(0.0)
                        .w_full()
                        .on_edit(|app: &mut App| &mut app.provider_form_detect_filter),
                );
            if visible.is_empty() {
                col_el = col_el.child(
                    text(crate::t!(
                        "dialogs.integrations.detect_no_match",
                        query = app.provider_form_detect_filter.text.trim()
                    ))
                    .font(FONT_SMALL)
                    .color(t.text_faint)
                    .wrap(),
                );
            }
            let mut list = col().w_full().gap(2.0);
            for id in visible.iter().take(80) {
                let checked = app.provider_form_detection_selection.contains(id);
                let row_id = id.clone();
                list = list.child(
                    row()
                        .key(format!("provider-form-detected-{row_id}"))
                        .w_full()
                        .h(26.0)
                        .px(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(5.0)
                        .hover(t.hover)
                        .cursor(Cursor::Pointer)
                        .role("button")
                        .label(id.clone())
                        .focusable(true)
                        .press_on_return()
                        .on_press(move |app: &mut App| app.toggle_detected_model(&row_id))
                        .child(check_box(t, checked))
                        .child(
                            text(id.clone())
                                .font(FONT_UI)
                                .color(t.text)
                                .grow(1.0)
                                .min_w(0.0)
                                .single_line()
                                .truncate(),
                        ),
                );
            }
            col_el = col_el.child(list.max_h(180.0).scroll(rune::ScrollSpec::default()));
            let _ = ids;
        }
        _ => {}
    }
    col_el
}

/// Small square checkbox used by the checklist and the Zen enable row.
fn check_box(t: &Theme, checked: bool) -> El {
    let mut box_el = el()
        .size(16.0, 16.0)
        .radius(4.0)
        .center()
        .border(1.0, if checked { t.accent } else { t.hairline_weak })
        .fill(if checked {
            t.selected
        } else {
            rune::Color::TRANSPARENT
        });
    if checked {
        box_el = box_el.child(rune::icon(&icons::CHECK, 12.0).color(t.accent));
    }
    box_el
}

/// "Enable the Zen proxy plugin" checkbox row, Zen template only.
fn zen_enable_row(app: &App, t: &Theme) -> El {
    let checked = app.provider_form_enable_zen_proxy;
    row()
        .key("provider-form-enable-zen-proxy")
        .w_full()
        .h(28.0)
        .px(6.0)
        .gap(8.0)
        .center_y()
        .radius(5.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(crate::t!("dialogs.integrations.detect_enable_zen_proxy"))
        .focusable(true)
        .press_on_return()
        .on_press(|app: &mut App| {
            app.provider_form_enable_zen_proxy = !app.provider_form_enable_zen_proxy;
        })
        .child(check_box(t, checked))
        .child(
            text(crate::t!("dialogs.integrations.detect_enable_zen_proxy"))
                .font(FONT_UI)
                .color(t.text)
                .wrap(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route() -> crate::dsh_state::ProviderRoute {
        crate::dsh_state::ProviderRoute {
            provider: "deepseek-official".to_string(),
            label: "DeepSeek API".to_string(),
            models: vec!["deepseek-flash".to_string(), "deepseek-v4-pro".to_string()],
            model_efforts: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn connected_route_matches_empty_query() {
        let route = route();
        assert!(connected_route_matches(&route, ""));
        assert!(connected_route_matches(&route, "  "));
    }

    #[test]
    fn connected_route_matches_label_provider_and_models_case_insensitively() {
        let route = route();
        assert!(connected_route_matches(&route, "deepseek api"));
        assert!(connected_route_matches(&route, "DEEPSEEK-OFFICIAL"));
        assert!(connected_route_matches(&route, "V4-Pro"));
        assert!(connected_route_matches(&route, "flash"));
    }

    #[test]
    fn connected_route_rejects_non_matching_query() {
        let route = route();
        assert!(!connected_route_matches(&route, "zzzznope"));
        assert!(!connected_route_matches(&route, "openai"));
    }
}
