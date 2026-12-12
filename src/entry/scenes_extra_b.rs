//! Extracted fixture scenes (line-cap split from scenes_extra.rs).

use crate::app::{App, RuntimePhase};
use crate::model::fixtures;

use super::scenes::Scene;

fn inspector_preview_error_scene(app: &mut App) {
    app.session = fixtures::chat();
    app.inspector_open = true;
    app.inspector_tab = crate::app::InspectorTab::Files;
    app.environment = fixtures::panel_environment();
    app.files = fixtures::panel_files();
    app.file_tree_expanded = fixtures::panel_expanded_folders();
    app.selected_file = Some("apps/rune/src/main.rs".into());
    app.file_preview = None;
    app.file_preview_error = Some(crate::app::FilePreviewError {
        relative: "apps/rune/src/main.rs".into(),
        message: "binary file".into(),
    });
    app.phase = RuntimePhase::Idle;
}

fn dock_split_scene(app: &mut App) {
    app.session = fixtures::chat();
    // Two-pane dock: Files left, Terminal-seeded right (split keeps Files).
    let mut layout =
        crate::ui::dock_surface::seed_inspector_layout(crate::app::InspectorTab::Files);
    let pane_id = layout.active_pane_id.clone();
    if let Some(ops) = crate::ui::dock_surface::split_pane_batch(&layout, &pane_id)
        && let Ok(next) = crate::dockkit::replay(&layout, &ops)
    {
        layout = next;
    }
    app.session_state
        .dock_by_session
        .insert(app.session.id.clone(), layout);
    app.inspector_open = true;
    app.phase = RuntimePhase::Idle;
}

pub static EXTRA_SCENES_B: &[Scene] = &[
    ("inspector-preview-error", inspector_preview_error_scene),
    ("dock-split", dock_split_scene),
];
