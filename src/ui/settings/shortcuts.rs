use crate::app::App;
use crate::keymap::{COMMANDS, FIXED_BINDINGS};
use crate::theme::{FONT_CAPTION, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use rune::{El, col, el, row, text};

pub(super) fn settings_shortcuts(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(6.0);
    page = page.child(
        text(crate::t!("settings.shortcuts.assign_note"))
            .font(FONT_CAPTION)
            .color(t.text_faint)
            .wrap(),
    );
    if let Some(error) = &app.shortcut_error {
        page = page.child(
            text(error.clone())
                .font(FONT_CAPTION)
                .color(t.danger)
                .wrap(),
        );
    }
    for spec in COMMANDS {
        let recording = app.recording_shortcut.as_deref() == Some(spec.id);
        let current = match app.session_state.shortcut_binding(spec.id) {
            Some(binding) => binding.display(),
            None => crate::t!("settings.shortcuts.unbound").to_string(),
        };
        let overridden = app.session_state.keymap.contains_key(spec.id);
        let show_binding = if recording {
            crate::t!("settings.shortcuts.press_keys").to_string()
        } else {
            current
        };
        let id = spec.id.to_string();
        let id_record = id.clone();
        let id_reset = id.clone();
        let id_clear = id;
        page = page.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(spec.label).font(FONT_UI_MED).color(t.text).grow(1.0))
                .child(
                    text(show_binding)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .w(160.0),
                )
                .child(
                    button(
                        t,
                        if recording {
                            crate::t!("settings.shortcuts.recording")
                        } else {
                            crate::t!("settings.shortcuts.record")
                        },
                        recording,
                        false,
                    )
                    .label(format!(
                        "{}: {}",
                        spec.label,
                        if recording {
                            crate::t!("settings.shortcuts.recording")
                        } else {
                            crate::t!("settings.shortcuts.record")
                        }
                    ))
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.begin_recording_shortcut(&id_record, tx)
                    }),
                )
                .child(
                    button(t, crate::t!("settings.shortcuts.reset"), false, !overridden)
                        .label(format!(
                            "{}: {}",
                            spec.label,
                            crate::t!("settings.shortcuts.reset")
                        ))
                        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                            app.reset_shortcut(&id_reset, tx)
                        }),
                )
                .child(
                    button(
                        t,
                        crate::t!("settings.shortcuts.clear"),
                        false,
                        app.session_state.shortcut_binding(spec.id).is_none(),
                    )
                    .label(format!(
                        "{}: {}",
                        spec.label,
                        crate::t!("settings.shortcuts.clear")
                    ))
                    .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                        app.clear_shortcut(&id_clear, tx)
                    }),
                ),
        );
    }
    page = page.child(el().h(6.0));
    for (label, binding) in FIXED_BINDINGS {
        page = page.child(fixed_row(t, label, &binding.display()));
    }
    page.child(fixed_row(
        t,
        crate::t!("settings.shortcuts.views_fixed"),
        "Ctrl+1 … Ctrl+6",
    ))
}

fn fixed_row(t: &Theme, label: &str, binding: &str) -> El {
    row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(label.to_string())
                .font(FONT_UI_MED)
                .color(t.text_secondary)
                .grow(1.0),
        )
        .child(
            text(binding.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
}
