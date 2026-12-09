//! Runtime settings.

use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, Theme};
use crate::ui::dialogs::button;
use rune::{El, col, row, text};

use super::shared::detail_row;

pub(super) fn settings_runtime(app: &App, t: &Theme) -> El {
    let phase = match &app.phase {
        crate::app::RuntimePhase::Idle => "idle",
        crate::app::RuntimePhase::Starting => "starting",
        crate::app::RuntimePhase::Ready => "ready",
        crate::app::RuntimePhase::Failed { .. } => "failed",
    };
    let mut page = col()
        .w_full()
        .gap(6.0)
        .child(detail_row(t, "Phase", phase, false))
        .child(detail_row(t, "Provider", &app.config.provider, true))
        .child(detail_row(t, "Model", &app.config.model, true))
        .child(detail_row(
            t,
            "Effort",
            app.config.effort.as_deref().unwrap_or("default"),
            false,
        ))
        .child(detail_row(
            t,
            "Repository",
            &app.config.repo_root.display().to_string(),
            true,
        ));
    if let crate::app::RuntimePhase::Failed { message } = &app.phase {
        page = page.child(
            text(message.clone())
                .font(FONT_SMALL)
                .color(t.danger)
                .max_lines(4)
                .wrap(),
        );
    }
    if !app.stderr_tail.is_empty() {
        page = page.child(detail_row(t, "stderr", &app.stderr_tail, true));
    }
    let update_text = match &app.update_check {
        Some((local, latest)) if local == latest => {
            format!("Up to date · {local}")
        }
        Some((local, latest)) => format!("Local {local} · registry {latest}"),
        None => "Version not checked".to_string(),
    };
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                col()
                    .gap(1.0)
                    .grow(1.0)
                    .child(text("Update check").font(FONT_UI_MED).color(t.text))
                    .child(
                        text(update_text)
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            )
            .child(
                button(
                    t,
                    if app.update_busy { "Checking…" } else { "Check" },
                    false,
                    false,
                )
                .on_press(|app: &mut App| app.check_update()),
            ),
    );
    if let Some(error) = &app.update_error {
        page = page.child(text(error.clone()).font(FONT_CAPTION).color(t.danger));
    }
    page = page.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Diagnostics")
                    .font(FONT_UI_MED)
                    .color(t.text)
                    .grow(1.0),
            )
            .child(
                button(t, "Copy report", false, false)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| app.copy_diagnostics(tx)),
            ),
    );
    page.child(
        text("DSH Rune · a DeepSeek Harness client built on Rune")
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}
