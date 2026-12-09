//! Permission settings.

use crate::app::{App};
use crate::theme::{FONT_SMALL, Theme};
use crate::ui::dialogs::button;
use rune::{El, col, text};

use super::shared::detail_row;

pub(super) fn settings_permissions(app: &App, t: &Theme) -> El {
    col()
        .w_full()
        .gap(10.0)
        .child(detail_row(
            t,
            "Permission",
            app.session.permission.as_deref().unwrap_or("ask"),
            false,
        ))
        .child(detail_row(
            t,
            "Sandbox",
            app.session.sandbox.as_deref().unwrap_or("workspace-write"),
            false,
        ))
        .child(detail_row(
            t,
            "Plan mode",
            if app.session.plan { "on" } else { "off" },
            false,
        ))
        .child(
            text("Change the permission preset from the composer with /permission, or use the Actions menu.")
                .font(FONT_SMALL)
                .color(t.text_faint)
                .wrap(),
        )
        .child(
            button(t, "Prefill /permission", false, false)
                .on_press(|app: &mut App, tx: &mut rune::Tx| app.compose_command("/permission ", tx)),
        )
}
