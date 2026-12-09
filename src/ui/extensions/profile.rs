//! Profile tab: validated profile patch editor entry points.

use rune::{El, col, el, row, text};

use crate::app::App;
use crate::theme::{FONT_SMALL, Theme};
use crate::ui::dialogs::button;
use crate::ui::settings::shared::detail_row;

/// Header subtitle for the Profile tab.
pub(super) fn subtitle(app: &App) -> String {
    format!(
        "{} {} · profile sdk",
        app.connectors.len(),
        if app.connectors.len() == 1 {
            "connector"
        } else {
            "connectors"
        }
    )
}

/// Header actions for the Profile tab.
pub(super) fn actions(_app: &App, _t: &Theme) -> Vec<El> {
    Vec::new()
}

/// Profile tab body.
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
    col()
        .w_full()
        .gap(8.0)
        .child(detail_row(t, "Patch", &patch, true))
        .child(detail_row(t, "Config", &config, true))
        .child(detail_row(t, "Connectors", &app.connectors.len().to_string(), false))
        .child(
            text("Saving validates the composed profile with dsh --dump-config. A .bak copy is kept, and the runtime restarts on success.")
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    button(t, "Edit patch", true, false)
                        .on_press(|app: &mut App| app.open_profile_editor()),
                )
                .child(
                    button(t, "Add connector", false, false)
                        .on_press(|app: &mut App| app.open_connector_form()),
                ),
        )
        .child(if app.profile_busy {
            text("Working…").font(FONT_SMALL).color(t.warning)
        } else if let Some(error) = &app.profile_error {
            text(error.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap()
        } else {
            el()
        })
}
