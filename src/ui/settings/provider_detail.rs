//! Provider detail page inside Settings > Models: models with their
//! picker state, the provider-tied credential reference, and — for
//! patch-managed pi-ai routes — the edit and remove controls. Shipped
//! DeepSeek routes show their facts read-only.

use rune::{Cursor, El, Tx, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::model_picker::model_key;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use crate::ui::settings::shared::detail_row;

/// The detail page for `app.provider_detail`.
pub(super) fn view(app: &App, t: &Theme) -> El {
    let provider = app.provider_detail.clone().unwrap_or_default();
    let route = app
        .profile
        .as_ref()
        .and_then(|profile| profile.routes.iter().find(|route| route.provider == provider));
    let label = route
        .map(|route| route.label.clone())
        .unwrap_or_else(|| provider.clone());
    let shipped = crate::app::is_shipped_provider(&provider);
    let edit_section_present = !shipped
        && app.provider_detail_spec.as_ref().is_some_and(|spec| spec.provider == provider);
    let mut page = col().w_full().gap(8.0);
    page = page.child(back_row(t));
    let mut title_row = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text(label).font(FONT_UI_MED).color(t.text).min_w(0.0).single_line().truncate())
        .child(text(provider.clone()).font(FONT_CODE).color(t.text_faint).min_w(0.0).single_line().truncate());
    if provider == app.config.provider {
        title_row = title_row.child(
            text(crate::t!("settings.models.default_label"))
                .font(FONT_CAPTION)
                .color(t.success),
        );
    }
    page = page.child(title_row);
    if !edit_section_present && let Some(error) = &app.provider_error {
        page = page.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    page = page.child(credential_section(app, t, &provider));
    page = page.child(models_section(app, t, &provider));
    if shipped {
        page = page.child(
            text(crate::t!("settings.models.provider_shipped_note"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    } else if let Some(spec) = app
        .provider_detail_spec
        .as_ref()
        .filter(|spec| spec.provider == provider)
    {
        page = page.child(edit_section(app, t, spec));
    } else if app.profile_busy {
        page = page.child(
            text(crate::t!("settings.models.provider_loading"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    } else {
        page = page.child(
            text(crate::t!("settings.models.provider_not_in_patch"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    }
    page
}

fn back_row(t: &Theme) -> El {
    row()
        .w_full()
        .child(
            el()
                .key("provider-detail-back")
                .h(28.0)
                .px(8.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("settings.models.provider_back"))
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.close_provider_detail())
                .child(rune::icon(&icons::ARROW_LEFT, 14.0).color(t.text_faint))
                .child(
                    text(crate::t!("settings.models.provider_back"))
                        .font(FONT_UI_MED)
                        .color(t.text_secondary),
                ),
        )
        .child(el().grow(1.0))
}

fn credential_section(app: &App, t: &Theme, provider: &str) -> El {
    let mut body = col()
        .w_full()
        .gap(4.0)
        .child(
            text(crate::t!("settings.models.provider_credential"))
                .font(FONT_UI_MED)
                .color(t.text)
                .pt(6.0),
        );
    if provider != "deepseek-account" {
        let reference = app
            .provider_detail_spec
            .as_ref()
            .filter(|spec| spec.provider == provider)
            .map(|spec| spec.api_key_env.trim().to_string())
            .filter(|reference| !reference.is_empty())
            .or_else(|| {
                app.settings_namespaces
                    .as_deref()
                    .and_then(|rows| crate::settings_form::credential_ref_for_provider(rows, provider))
            });
        if let Some(reference) = reference {
            let status = app
                .credential_info
                .as_ref()
                .and_then(|info| info.get(&reference));
            let configured = status.is_some_and(|status| status.configured);
            let reference_for_set = reference.clone();
            let mut line = row()
                .key(format!("provider-credential-{reference}"))
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .center_y()
                .radius(RADIUS_MD)
                .border(1.0, t.hairline_weak)
                .child(
                    text(reference.clone())
                        .font(FONT_CODE)
                        .color(t.text_secondary)
                        .grow(1.0)
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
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
                    .on_press(move |app: &mut App, tx: &mut Tx| {
                        app.open_credential(&reference_for_set, tx);
                    }),
                );
            if configured {
                let reference_for_remove = reference.clone();
                line = line.child(
                    button(t, crate::t!("settings.config.remove"), false, false)
                        .on_press(move |app: &mut App, tx: &mut Tx| {
                            app.remove_credential(&reference_for_remove, tx);
                        }),
                );
            }
            body = body.child(line);
            return body;
        }
    }
    if provider == "deepseek-account" {
        body = body.child(
            text(crate::t!("settings.models.provider_account_note"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    }
    body
}

fn models_section(app: &App, t: &Theme, provider: &str) -> El {
    let mut body = col()
        .w_full()
        .gap(4.0)
        .child(
            text(crate::t!("settings.models.provider_models"))
                .font(FONT_UI_MED)
                .color(t.text)
                .pt(6.0),
        );
    body = body.child(
        text(crate::t!("settings.models.model_count", count = model_ids(app, provider).len()))
            .font(FONT_CAPTION)
            .color(t.text_faint),
    );
    for model in model_ids(app, provider) {
        let key = model_key(provider, &model);
        let favorite = app.session_state.model_favorites.contains(&key);
        let hidden = app.session_state.model_hidden.contains(&key);
        let reasoning = app.session_state.model_reasoning_level(&key);
        let mut row_el = row()
            .key(format!("provider-model-{provider}-{model}"))
            .w_full()
            .padding(8.0)
            .gap(8.0)
            .center_y()
            .radius(RADIUS_MD)
            .border(1.0, t.hairline_weak)
            .child(
                text(crate::model::session::model_label(&model))
                    .font(FONT_UI)
                    .color(if hidden { t.text_faint } else { t.text })
                    .grow(1.0)
                    .min_w(0.0)
                    .single_line()
                    .truncate(),
            )
            .child(
                text(model.clone())
                    .font(FONT_CODE)
                    .color(t.text_faint)
                    .min_w(0.0)
                    .single_line()
                    .truncate(),
            );
        if favorite {
            row_el = row_el.child(
                text(crate::t!("settings.models.provider_favorite"))
                    .font(FONT_CAPTION)
                    .color(t.success),
            );
        }
        if hidden {
            row_el = row_el.child(
                text(crate::t!("settings.models.provider_hidden"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            );
        }
        if let Some(level) = reasoning {
            row_el = row_el.child(
                text(crate::t!("settings.models.reasoning", effort = level))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            );
        }
        body = body.child(row_el);
    }
    body
}

fn model_ids(app: &App, provider: &str) -> Vec<String> {
    if let Some(route) = app
        .profile
        .as_ref()
        .and_then(|profile| profile.routes.iter().find(|route| route.provider == provider))
    {
        return route.models.clone();
    }
    app.provider_detail_spec
        .as_ref()
        .filter(|spec| spec.provider == provider)
        .map(|spec| spec.models.clone())
        .unwrap_or_default()
}

fn edit_section(app: &App, t: &Theme, spec: &crate::profile_config::ProviderSpec) -> El {
    let mut body = col().w_full().gap(8.0);
    body = body.child(
        text(crate::t!("settings.models.provider_edit_heading"))
            .font(FONT_UI_MED)
            .color(t.text)
            .pt(6.0),
    );
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_provider_id"),
        rune::text_input(&app.provider_form_provider, FONT_UI)
            .key("provider-detail-provider")
            .label(crate::t!("dialogs.integrations.form_provider_id"))
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_provider),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_display_name"),
        rune::text_input(&app.provider_form_display_name, FONT_UI)
            .key("provider-detail-name")
            .label(crate::t!("dialogs.integrations.form_display_name"))
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_display_name),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_base_url"),
        rune::text_input(&app.provider_form_base_url, FONT_UI)
            .key("provider-detail-base-url")
            .label(crate::t!("dialogs.integrations.form_base_url"))
            .placeholder(crate::t!("dialogs.integrations.form_base_url"), t.text_faint)
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_base_url),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_api_key_env"),
        rune::text_input(&app.provider_form_api_key_env, FONT_UI)
            .key("provider-detail-key-env")
            .label(crate::t!("dialogs.integrations.form_api_key_env"))
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_api_key_env),
    ));
    body = body.child(field(
        t,
        crate::t!("dialogs.integrations.form_models"),
        rune::text_input(&app.provider_form_models, FONT_UI)
            .key("provider-detail-models")
            .label(crate::t!("dialogs.integrations.form_models"))
            .color(t.text)
            .caret(t.accent, t.selected)
            .padding(0.0)
            .w_full()
            .on_edit(|app: &mut App| &mut app.provider_form_models),
    ));
    if let Some(api) = &spec.api {
        body = body.child(detail_row(
            t,
            crate::t!("dialogs.integrations.form_protocol"),
            api,
            true,
        ));
    }
    let confirm = app.provider_confirm_remove;
    if confirm {
        body = body.child(
            text(crate::t!(
                "settings.models.provider_remove_confirm_body",
                provider = spec.provider.clone()
            ))
            .font(FONT_SMALL)
            .color(t.danger)
            .wrap(),
        );
    }
    if let Some(error) = &app.provider_error {
        body = body.child(
            text(error.clone()).key("provider-detail-error")
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    let mut button_row = row()
        .w_full()
        .gap(8.0)
        .pt(4.0)
        .child(
            button(t, crate::t!("settings.models.provider_save"), true, app.profile_busy)
                .disabled(app.profile_busy)
                .on_press(|app: &mut App, tx: &mut Tx| app.save_provider_detail(tx)),
        )
        .child(el().grow(1.0));
    if confirm {
        button_row = button_row.child(
            button(t, crate::t!("settings.models.provider_remove_cancel"), false, false)
                .on_press(|app: &mut App| {
                    app.provider_confirm_remove = false;
                }),
        );
    }
    button_row = button_row.child(
        button(
            t,
            if confirm {
                crate::t!("settings.models.provider_remove_confirm")
            } else {
                crate::t!("settings.models.provider_remove")
            },
            false,
            app.profile_busy,
        )
        .on_press(|app: &mut App, tx: &mut Tx| app.request_remove_provider(tx)),
    );
    body = body.child(button_row);
    body
}

fn field(t: &Theme, label: &str, input: El) -> El {
    col()
        .w_full()
        .min_w(0.0)
        .gap(4.0)
        .child(text(label.to_string()).font(FONT_UI_MED).color(t.text).wrap())
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .padding(8.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(input),
        )
}
