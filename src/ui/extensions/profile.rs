//! Profile tab: validated profile patch editor entry points.

use rune::{El, Tx, col, el, row, text};

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use crate::ui::settings::shared::detail_row;

pub(super) fn subtitle(app: &App) -> String {
    if app.connectors.len() == 1 {
        crate::t!(
            "extensions.profile.subtitle_one",
            count = app.connectors.len()
        )
    } else {
        crate::t!(
            "extensions.profile.subtitle_many",
            count = app.connectors.len()
        )
    }
}

pub(super) fn actions(_app: &App, _t: &Theme) -> Vec<El> {
    Vec::new()
}

fn preset_editor(app: &App, t: &Theme, mut body: El) -> El {
    body = body.child(
        text(crate::t!("extensions.profile.agent_presets"))
            .font(FONT_UI_MED)
            .color(t.text)
            .pt(6.0),
    );
    match &app.sdk_presets {
        Some(presets) if !presets.is_empty() => {
            let mut picker = row().w_full().gap(6.0);
            for preset in presets {
                let selected = app.preset_editor_id.as_deref() == Some(preset.id.as_str());
                let id = preset.id.clone();
                let label = crate::host_state::preset_label(&preset.id);
                picker = picker.child(button(t, &label, selected, false).on_press(
                    move |app: &mut App, tx: &mut Tx| {
                        app.open_preset_editor(id.clone(), tx);
                    },
                ));
            }
            body = body.child(picker);
        }
        Some(_) => {
            body = body.child(
                text(crate::t!("extensions.profile.no_presets"))
                    .font(FONT_SMALL)
                    .color(t.text_faint),
            );
        }
        None => {
            body = body.child(
                text(crate::t!("extensions.profile.loading_presets"))
                    .font(FONT_SMALL)
                    .color(t.text_faint),
            );
        }
    }
    let Some(selected) = &app.preset_editor_id else {
        return body.child(
            text(crate::t!("extensions.profile.choose_preset"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    };
    if let Some(composition) = app
        .preset_composition
        .as_ref()
        .and_then(|rows| rows.iter().find(|row| &row.id == selected))
    {
        if let Some(broken) = &composition.broken {
            body = body.child(
                text(crate::t!(
                    "extensions.profile.broken_preset",
                    broken = broken
                ))
                .font(FONT_SMALL)
                .color(t.danger)
                .wrap(),
            );
        }
        for preset_row in &composition.rows {
            let (state_label, state_color) = match preset_row.enabled {
                crate::host_state::PresetRowEnabled::Enabled => {
                    (crate::t!("extensions.state.enabled"), t.success)
                }
                crate::host_state::PresetRowEnabled::Disabled => {
                    (crate::t!("extensions.state.disabled"), t.text_faint)
                }
                crate::host_state::PresetRowEnabled::Conditional => {
                    (crate::t!("extensions.state.conditional"), t.warning)
                }
            };
            let mut row_el = row()
                .key(format!("preset-row-{}", preset_row.module_name))
                .w_full()
                .padding(6.0)
                .gap(8.0)
                .radius(RADIUS_MD)
                .border(1.0, t.hairline_weak)
                .child(
                    text(preset_row.module_name.clone())
                        .font(FONT_UI)
                        .color(t.text)
                        .grow(1.0),
                );
            if let Some(entry_id) = &preset_row.entry_id {
                row_el = row_el.child(text(entry_id.clone()).font(FONT_CODE).color(t.text_faint));
            }
            row_el = row_el.child(text(state_label).font(FONT_CAPTION).color(state_color));
            if let Some(fiber_state) = &preset_row.fiber_state {
                row_el = row_el.child(
                    text(fiber_state.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                );
            }
            body = body.child(row_el);
            if let Some(condition) = &preset_row.condition {
                body = body.child(
                    text(crate::t!(
                        "extensions.profile.disabled_when",
                        condition = condition
                    ))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
                );
            }
        }
    } else if app.preset_document.is_some() {
        body = body.child(
            text(crate::t!("extensions.profile.loading_composition"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    if app.preset_document.is_none() {
        body = body.child(
            text(crate::t!("extensions.profile.loading_preset"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
        return body;
    }
    let input = rune::text_input(&app.preset_draft, FONT_CODE)
        .key("preset-plugins")
        .label(crate::t!("extensions.profile.preset_plugins_label"))
        .color(t.text)
        .caret(t.accent, t.selected)
        .padding(0.0)
        .w_full()
        .on_edit(|app: &mut App| &mut app.preset_draft);
    let field = rune::auto_grow(input, 10, 24).max_h(320.0);
    body = body
        .child(
            text(crate::t!(
                "extensions.profile.plugins_for_preset",
                preset = selected
            ))
            .font(FONT_SMALL)
            .color(t.text_faint),
        )
        .child(
            col()
                .w_full()
                .h(240.0)
                .scroll(rune::ScrollSpec::default())
                .padding(10.0)
                .radius(RADIUS_MD)
                .fill(t.code_bg)
                .border(1.0, t.hairline_weak)
                .child(field),
        );
    if let Some(error) = &app.preset_editor_error {
        body = body.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    body.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                button(
                    t,
                    crate::t!("extensions.profile.save_plugins_override"),
                    true,
                    app.profile_busy,
                )
                .disabled(app.profile_busy)
                .on_press(|app: &mut App| app.save_preset_override()),
            )
            .child(if app.profile_busy {
                text(crate::t!("extensions.profile.validating"))
                    .font(FONT_SMALL)
                    .color(t.warning)
            } else {
                el()
            }),
    )
}
pub(super) fn body(app: &App, t: &Theme) -> El {
    let patch = app
        .profile_files
        .as_ref()
        .and_then(|files| files.patch.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "~/.dsh/profiles/sdk/cordis.patch.yml".into());
    let config = app
        .profile_files
        .as_ref()
        .and_then(|files| files.config.as_ref())
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "~/.dsh/profiles/sdk/cordis.yml".into());
    let body = col()
        .w_full()
        .gap(8.0)
        .child(detail_row(
            t,
            crate::t!("extensions.profile.patch_label"),
            &patch,
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("extensions.profile.config_label"),
            &config,
            true,
        ))
        .child(detail_row(
            t,
            crate::t!("extensions.profile.connectors_label"),
            &app.connectors.len().to_string(),
            false,
        ))
        .child(
            text(crate::t!("extensions.profile.saving_note"))
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    button(t, crate::t!("extensions.profile.edit_patch"), true, false)
                        .on_press(|app: &mut App| app.open_profile_editor()),
                )
                .child(
                    button(t, crate::t!("extensions.connectors.add"), false, false)
                        .on_press(|app: &mut App| app.open_connector_form()),
                ),
        )
        .child(if app.profile_busy {
            text(crate::t!("extensions.profile.working"))
                .font(FONT_SMALL)
                .color(t.warning)
        } else if let Some(error) = &app.profile_error {
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap()
        } else {
            el()
        });
    preset_editor(app, t, body)
}
