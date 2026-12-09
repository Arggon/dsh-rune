//! Plugin settings.

use crate::app::{App, Overlay};
use crate::theme::{Theme};
use crate::ui::dialogs::button;
use rune::{El, col};

use super::shared::detail_row;

pub(super) fn settings_plugins(app: &App, t: &Theme) -> El {
    let (enabled, disabled) = app
        .profile
        .as_ref()
        .map(|profile| {
            let enabled = profile
                .plugins
                .iter()
                .filter(|plugin| plugin.state == crate::dsh_state::PluginState::Enabled)
                .count();
            (enabled, profile.plugins.len() - enabled)
        })
        .unwrap_or((0, 0));
    let mut page = col()
        .w_full()
        .gap(10.0)
        .child(detail_row(t, "Enabled", &enabled.to_string(), false))
        .child(detail_row(t, "Disabled", &disabled.to_string(), false))
        .child(detail_row(
            t,
            "Connectors",
            &app.connectors.len().to_string(),
            false,
        ));
    if let Some(files) = &app.profile_files {
        if let Some(patch) = &files.patch {
            page = page.child(detail_row(t, "Patch", &patch.display().to_string(), true));
        }
    }
    page.child(
        button(t, "Manage plugins", false, false).on_press(|app: &mut App| {
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.overlay = Overlay::None;
        }),
    )
}
