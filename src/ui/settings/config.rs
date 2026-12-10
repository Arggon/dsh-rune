//! Generated plugin configuration settings.

use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use rune::{El, ScrollSpec, col, el, row, text};

pub(super) fn settings_config(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(10.0);
    if let Some(error) = &app.settings_error {
        page = page.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .wrap(),
        );
    }
    let Some(rows) = &app.settings_namespaces else {
        return page.child(
            text(if app.settings_loading() {
                crate::t!("settings.config.loading")
            } else {
                crate::t!("settings.config.runtime_not_ready")
            })
            .font(FONT_SMALL)
            .color(t.text_faint),
        );
    };
    if rows.is_empty() {
        return page.child(
            text(crate::t!("settings.config.no_entries"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    let refs = crate::settings_form::credential_refs(rows);
    if !refs.is_empty() {
        page = page.child(
            text(crate::t!("settings.config.api_keys"))
                .font(FONT_UI_MED)
                .color(t.text),
        );
        for reference in refs {
            let status = app
                .credential_info
                .as_ref()
                .and_then(|info| info.get(&reference));
            let configured = status.is_some_and(|status| status.configured);
            let mut line = row()
                .w_full()
                .gap(8.0)
                .center_y()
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
            page = page.child(line);
        }
        page = page.child(
            text(crate::t!("settings.config.write_only_note"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    let index = app.settings_selected.min(rows.len() - 1);
    let namespace = &rows[index];
    let count = rows.len();
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                button(t, crate::t!("settings.config.previous"), false, false)
                    .disabled(index == 0)
                    .on_press(move |app: &mut App| {
                        app.select_settings(index.saturating_sub(1));
                    }),
            )
            .child(
                text(namespace.ns.clone())
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                text(crate::t!("settings.config.position", index = index + 1, count = count))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
            )
            .child(
                button(t, crate::t!("settings.config.next"), false, false)
                    .disabled(index + 1 >= count)
                    .on_press(move |app: &mut App| {
                        app.select_settings((index + 1).min(count - 1));
                    }),
            ),
    );
    page = page.child(
        text(crate::t!("settings.config.revision", revision = namespace.revision))
        .font(FONT_CAPTION)
        .color(t.text_faint),
    );
    let fields = crate::settings_form::fields(namespace);
    let mut form = col()
        .w_full()
        .gap(10.0)
        .scroll(ScrollSpec::default())
        .max_h(440.0);
    for field in &fields {
        form = form.child(settings_field_row(app, t, field));
    }
    if fields.is_empty() {
        form = form.child(
            text(crate::t!("settings.config.no_editable_fields"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page = page.child(form);
    page.child(
        row()
            .w_full()
            .gap(8.0)
            .child(
                button(t, crate::t!("settings.config.reload"), false, false)
                    .on_press(|app: &mut App| {
                        app.settings_namespaces = None;
                        app.request_settings();
                    }),
            )
            .child(
                button(t, crate::t!("settings.config.save_changes"), true, app.settings_busy)
                    .disabled(app.settings_busy)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| {
                        app.save_settings(tx);
                    }),
            ),
    )
}

fn settings_field_row(
    app: &App,
    t: &Theme,
    field: &crate::settings_form::SettingsField,
) -> El {
    let key = field.key.clone();
    let Some(edit) = app.settings_edits.get(&key) else {
        return el();
    };
    let draft = edit.text.clone();
    let staged_reset = app.settings_resets.contains(&key);
    let mut body = col().w_full().gap(4.0);
    let mut heading = row().w_full().gap(6.0).center_y().child(
        text(field.label.clone())
            .font(FONT_UI)
            .color(t.text)
            .grow(1.0),
    );
    if field.required {
        heading = heading.child(text(crate::t!("settings.config.required")).font(FONT_CAPTION).color(t.warning));
    }
    if field.overridden {
        heading = heading.child(
            text(crate::t!("settings.config.overridden"))
                .font(FONT_CAPTION)
                .color(t.warning),
        );
        let reset_key = key.clone();
        heading = heading.child(
            button(
                t,
                if staged_reset { crate::t!("settings.config.undo_reset") } else { crate::t!("settings.config.reset") },
                false,
                false,
            )
            .on_press(move |app: &mut App| {
                app.toggle_settings_reset(&reset_key);
            }),
        );
    }
    if field.secret {
        heading = heading.child(
            text(if field.secret_set { crate::t!("settings.config.stored") } else { crate::t!("settings.config.not_set") })
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    body = body.child(heading);
    if let Some(description) = &field.description {
        body = body.child(
            text(description.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .wrap(),
        );
    }
    let control: El = match &field.kind {
        crate::settings_form::FieldKind::Boolean => {
            let on = draft == "true";
            let toggle_key = key.clone();
            row().w_full().child(
                button(t, if on { crate::t!("settings.general.on") } else { crate::t!("settings.general.off") }, on, staged_reset)
                    .disabled(staged_reset)
                    .on_press(move |app: &mut App| {
                        app.edit_settings_field(
                            &toggle_key,
                            if on { "false" } else { "true" },
                        );
                    }),
            )
        }
        crate::settings_form::FieldKind::Enum(options) => {
            let mut choices = row().w_full().gap(4.0);
            for option in options {
                let selected = &draft == option;
                let option_key = key.clone();
                let value = option.clone();
                choices = choices.child(
                    button(t, option, selected, staged_reset)
                        .disabled(staged_reset)
                        .on_press(move |app: &mut App| {
                            app.edit_settings_field(&option_key, &value);
                        }),
                );
            }
            choices
        }
        _ => {
            let input_key = key.clone();
            let placeholder = if field.secret {
                if field.secret_set {
                    crate::t!("settings.config.keep_stored_placeholder")
                } else {
                    crate::t!("settings.config.enter_value_placeholder")
                }
            } else if matches!(field.kind, crate::settings_form::FieldKind::Json) {
                crate::t!("settings.config.json_value_placeholder")
            } else {
                ""
            };
            rune::text_input(edit, FONT_UI)
                .disabled(staged_reset)
                .key(format!("settings-field-{key}"))
                .label(field.label.clone())
                .placeholder(placeholder, t.text_faint)
                .color(t.text)
                .caret(t.accent, t.selected)
                .padding(8.0)
                .w_full()
                .on_edit(move |app: &mut App| {
                    app.settings_edits
                        .get_mut(&input_key)
                        .expect("seeded settings field")
                })
        }
    };
    body = body.child(control);
    body
}
