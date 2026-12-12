//! Plugin configuration detail inside Extensions > Installed.

use rune::{El, col, el, row, text};

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_H2, FONT_SMALL, FONT_UI, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;

pub(super) fn view(app: &App, t: &Theme) -> El {
    let Some(detail) = &app.extensions_detail else {
        return el();
    };
    let mut page = col().w_full().gap(12.0);
    page = page.child(row().w_full().child(
        button(t, crate::t!("extensions.detail.back"), false, false).on_press(|app: &mut App| {
            app.close_plugin_detail();
        }),
    ));
    page = page.child(
        row()
            .w_full()
            .gap(12.0)
            .center_y()
            .child(initial_box(t, &detail.title))
            .child(
                col().gap(2.0).grow(1.0).child(
                    text(detail.title.clone())
                        .font(FONT_H2)
                        .color(t.text)
                        .single_line()
                        .truncate(),
                ),
            ),
    );
    if !detail.description.is_empty() {
        page = page.child(
            text(detail.description.clone())
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        );
    }
    if let Some(error) = &app.settings_error {
        page = page.child(text(error.clone()).font(FONT_SMALL).color(t.danger).wrap());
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
    if detail.namespaces.is_empty() {
        return page.child(
            text(crate::t!("settings.config.no_entries"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    for name in &detail.namespaces {
        let Some(namespace) = rows.iter().find(|row| &row.ns == name) else {
            continue;
        };
        page = page.child(namespace_section(app, t, namespace));
    }
    page.child(row().w_full().pt(4.0).child(
        button(t, crate::t!("settings.config.reload"), false, false).on_press(|app: &mut App| {
            app.settings_namespaces = None;
            app.request_settings();
        }),
    ))
}

fn namespace_section(
    app: &App,
    t: &Theme,
    namespace: &crate::settings_form::SettingsNamespace,
) -> El {
    let mut section = col().w_full().gap(8.0);
    section = section.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text(namespace.ns.clone())
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                text(crate::t!(
                    "settings.config.revision",
                    revision = namespace.revision
                ))
                .font(FONT_CAPTION)
                .color(t.text_faint),
            ),
    );
    let fields = crate::settings_form::fields(namespace);
    if fields.is_empty() {
        section = section.child(
            text(crate::t!("settings.config.no_editable_fields"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    for field in &fields {
        section = section.child(settings_field_row(app, t, field));
    }
    let ns = namespace.ns.clone();
    section.child(
        row().w_full().child(
            button(
                t,
                crate::t!("settings.config.save_changes"),
                true,
                app.settings_busy,
            )
            .disabled(app.settings_busy)
            .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                app.save_settings_namespace(&ns, tx);
            }),
        ),
    )
}

pub(super) fn initial_box(t: &Theme, title: &str) -> El {
    let initial = title
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().collect::<String>())
        .unwrap_or_default();
    el().size(36.0, 36.0)
        .radius(8.0)
        .fill(t.selected)
        .center()
        .child(text(initial).font(FONT_UI_MED).color(t.text))
}

fn settings_field_row(app: &App, t: &Theme, field: &crate::settings_form::SettingsField) -> El {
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
        heading = heading.child(
            text(crate::t!("settings.config.required"))
                .font(FONT_CAPTION)
                .color(t.warning),
        );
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
                if staged_reset {
                    crate::t!("settings.config.undo_reset")
                } else {
                    crate::t!("settings.config.reset")
                },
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
            text(if field.secret_set {
                crate::t!("settings.config.stored")
            } else {
                crate::t!("settings.config.not_set")
            })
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
                button(
                    t,
                    if on {
                        crate::t!("settings.general.on")
                    } else {
                        crate::t!("settings.general.off")
                    },
                    on,
                    staged_reset,
                )
                .disabled(staged_reset)
                .on_press(move |app: &mut App| {
                    app.edit_settings_field(&toggle_key, if on { "false" } else { "true" });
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
    body.child(control)
}
