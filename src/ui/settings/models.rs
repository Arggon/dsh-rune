//! Model settings.

use crate::app::{App, Overlay};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};
use crate::ui::dialogs::button;
use rune::{El, Tx, col, el, row, text};

pub(super) fn settings_models(app: &App, t: &Theme) -> El {
    let mut page = col().w_full().gap(8.0);
    page = page.child(
        col()
            .w_full()
            .padding(10.0)
            .gap(3.0)
            .radius(RADIUS_MD)
            .fill(t.raised)
            .border(1.0, t.hairline_weak)
            .child(
                row()
                    .w_full()
                    .child(text("Current route").font(FONT_CAPTION).color(t.text_faint))
                    .child(el().grow(1.0))
                    .child(
                        button(t, "Change model…", false, false)
                            .on_press(|app: &mut App| app.overlay = Overlay::Model),
                    ),
            )
            .child(
                text(format!("{} · {}", app.config.provider, app.config.model))
                    .font(FONT_UI_MED)
                    .color(t.text),
            )
            .child(
                text(format!(
                    "Reasoning: {}",
                    app.config.effort.as_deref().unwrap_or("provider default")
                ))
                .font(FONT_SMALL)
                .color(t.text_faint),
            ),
    );
    if let Some(profile) = &app.profile {
        for route in &profile.routes {
            page = page.child(
                row()
                    .key(format!("settings-route-{}", route.label))
                    .w_full()
                    .padding(8.0)
                    .gap(8.0)
                    .radius(RADIUS_MD)
                    .border(1.0, t.hairline_weak)
                    .child(
                        text(route.label.clone())
                            .font(FONT_UI)
                            .color(t.text)
                            .grow(1.0),
                    )
                    .child(
                        text(route.provider.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(
                        text(format!("{} model(s)", route.models.len()))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            );
        }
    } else {
        page = page.child(
            text("The composed profile is not loaded. Refresh the Extensions panel.")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page = page.child(
        text("Agent presets")
            .font(FONT_UI_MED)
            .color(t.text)
            .pt(6.0),
    );
    if let Some(presets) = &app.sdk_presets {
        if presets.is_empty() {
            page = page.child(
                text("The runtime reports no presets.")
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
                .border(1.0, t.hairline_weak)
                .child(
                    text(label)
                        .font(FONT_UI)
                        .color(t.text)
                        .grow(1.0),
                )
                .child(text(preset.id.clone()).font(FONT_CODE).color(t.text_faint));
            if preset.is_default {
                row_el = row_el.child(text("Default").font(FONT_CAPTION).color(t.success));
            }
            if let Some(broken) = &preset.broken {
                row_el = row_el.child(text(broken.clone()).font(FONT_CAPTION).color(t.danger));
            } else if !preset.is_default {
                let preset_id = preset.id.clone();
                row_el = row_el.child(
                    button(t, "Make default", false, false).on_press(
                        move |app: &mut App, tx: &mut Tx| {
                            app.set_default_preset(preset_id.clone(), tx);
                        },
                    ),
                );
            }
            page = page.child(row_el);
        }
    } else {
        page = page.child(
            text("Loading presets…")
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    page.child(
        text("Applying a route restarts the runtime and resumes the active session.")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}
