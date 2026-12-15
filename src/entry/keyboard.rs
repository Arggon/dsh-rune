//! Keyboard commands that are not owned by a focused control.

use crate::app::{App, InspectorTab, Overlay, View};

/// Keyboard commands that are not owned by a focused control.
pub fn on_key(app: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if app.element_picker_comment_open() && matches!(event.key, rune::Key::Escape) {
        app.cancel_element_comment(tx);
        return true;
    }
    if app.element_picker.active && matches!(event.key, rune::Key::Escape) {
        app.element_picker.active = false;
        tx.instant();
        return true;
    }
    if app.recording_shortcut.is_some() {
        if matches!(event.key, rune::Key::Escape) {
            app.recording_shortcut = None;
            app.shortcut_error = None;
            tx.instant();
            return true;
        }
        if let Some(binding) = crate::keymap::Binding::from_event(event) {
            app.complete_recording_shortcut(binding, tx);
        }
        return true;
    }
    if matches!(event.key, rune::Key::Escape) && matches!(app.overlay, Overlay::PermissionMenu) {
        app.close_permission_menu();
        tx.focus("composer-permission", true);
        return true;
    }
    if matches!(event.key, rune::Key::Escape)
        && matches!(app.overlay, Overlay::Model)
        && app.model_submenu.is_some()
    {
        app.close_model_submenu(tx);
        return true;
    }
    if matches!(event.key, rune::Key::Escape) && matches!(app.overlay, Overlay::ManageModels) {
        app.close_manage_models();
        tx.focus("model-search", true);
        return true;
    }
    if matches!(event.key, rune::Key::Escape) && matches!(app.overlay, Overlay::Integrations) {
        app.close_integrations();
        tx.focus("model-search", true);
        return true;
    }
    if matches!(app.overlay, Overlay::Model)
        && event.is_command('f')
        && !event.mods.shift
        && app.toggle_selected_model_favorite(tx)
    {
        return true;
    }
    if matches!(app.overlay, Overlay::Model) && app.model_submenu.is_none() {
        match event.key {
            rune::Key::Down if app.move_model_selection(1, tx) => return true,
            rune::Key::Up if app.move_model_selection(-1, tx) => return true,
            _ => {}
        }
    }
    if inspector_tree_key(app, event, tx) {
        return true;
    }
    if sidebar_session_key(app, event, tx) {
        return true;
    }
    if matches!(event.key, rune::Key::Escape)
        && app.view == View::Extensions
        && matches!(app.overlay, Overlay::None)
        && !app.extensions_query.text.trim().is_empty()
    {
        app.clear_extensions_query();
        return true;
    }
    if matches!(event.key, rune::Key::Escape)
        && app.inspector_open
        && matches!(app.overlay, Overlay::None)
    {
        app.inspector_open = false;
        tx.focus("inspector-toggle", true);
        return true;
    }
    if matches!(event.key, rune::Key::Escape)
        && app.sidebar_open
        && app.view == View::Session
        && matches!(app.overlay, Overlay::None)
    {
        app.sidebar_open = false;
        tx.focus("toggle-sidebar", true);
        tx.instant();
        return true;
    }
    if event.is_command('k') {
        app.open_attach_chooser();
        return true;
    }
    if event.is_command('q') {
        app.request_quit(tx);
        return true;
    }
    let Some(binding) = crate::keymap::Binding::from_event(event) else {
        return false;
    };
    if crate::keymap::FIXED_VIEW_KEYS.contains(&binding.key) {
        match binding.key {
            '1' => app.view = View::Session,
            '2' => app.view = View::Workspaces,
            '3' => app.view = View::Automation,
            '4' => app.open_extensions(crate::app::ExtensionsTab::Installed),
            '5' => app.view = View::Review,
            '6' => app.open_extensions(crate::app::ExtensionsTab::Discover),
            _ => return false,
        }
        return true;
    }
    for spec in crate::keymap::COMMANDS {
        if app.session_state.shortcut_binding(spec.id) == Some(binding) {
            return dispatch_command(app, spec.id, tx);
        }
    }
    false
}

/// Run one catalog command by id.
fn dispatch_command(app: &mut App, id: &str, tx: &mut rune::Tx) -> bool {
    match id {
        "new-session" => {
            app.new_session();
            tx.instant();
        }
        "toggle-sidebar" => app.sidebar_open = !app.sidebar_open,
        "open-settings" => app.open_settings(crate::app::SettingsTab::General),
        "toggle-inspector" | "toggle-inspector-alt" => app.toggle_inspector(),
        "toggle-element-picker" => {
            app.toggle_element_picker();
            tx.instant();
        }
        "focus-search" => tx.focus("session-search", true),
        "save-file" => {
            if matches!(app.overlay, Overlay::FileEditor) {
                app.save_file_editor(tx);
            } else {
                return false;
            }
        }
        "chat-tab" => app.session_tab = crate::app::SessionTab::Chat,
        "activity-tab" | "activity-tab-alt" => app.session_tab = crate::app::SessionTab::Activity,
        "extensions-plugin-settings" => {
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.request_settings();
        }
        "settings-account" => {
            app.open_settings(crate::app::SettingsTab::Account);
            app.request_account();
        }
        "fork-session" => app.fork_session(tx),
        "extensions-skills" => app.open_extensions(crate::app::ExtensionsTab::Skills),
        "extensions-installed" => {
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.check_plugin_updates();
        }
        "terminal-tab" => {
            app.inspector_open = true;
            app.set_inspector_tab(crate::app::InspectorTab::Terminal);
        }
        "dock-undo" => {
            let session_id = app.session.id.clone();
            let layout = crate::ui::dock_surface::current_layout(
                &app.session_state,
                &session_id,
                app.inspector_tab,
            );
            if let Some(next) =
                crate::ui::dock_surface::undo(&mut app.session_state, &session_id, &layout)
            {
                crate::ui::dock_surface::sync_inspector_tab(app, &next);
                tx.instant();
            } else {
                return false;
            }
        }
        "dock-redo" => {
            let session_id = app.session.id.clone();
            let layout = crate::ui::dock_surface::current_layout(
                &app.session_state,
                &session_id,
                app.inspector_tab,
            );
            if let Some(next) =
                crate::ui::dock_surface::redo(&mut app.session_state, &session_id, &layout)
            {
                crate::ui::dock_surface::sync_inspector_tab(app, &next);
                tx.instant();
            } else {
                return false;
            }
        }
        _ => return false,
    }
    true
}

/// One inspector tree navigation step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeStep {
    /// Previous visible row.
    Up,
    /// Next visible row.
    Down,
    /// First visible row.
    Home,
    /// Last visible row.
    End,
    /// Ten visible rows up.
    PageUp,
    /// Ten visible rows down.
    PageDown,
    /// Expand a collapsed folder, or descend from an expanded one.
    Right,
    /// Collapse an expanded folder, or ascend to the parent folder.
    Left,
}

/// Rows per PageUp/PageDown step: the tree viewport is 240pt of 22pt rows.
const TREE_PAGE_ROWS: usize = 10;

/// Text fields visible beside the inspector whose arrows move the caret, not
/// the tree. The runtime routes a focused field's keys before this handler;
/// this list also covers a field that declines an arrow at its boundary.
const TREE_CARAT_KEYS: &[&str] = &["composer", "session-search", "log-filter"];

/// Map a plain (unmodified) navigation key to a tree step.
fn tree_step(event: &rune::KeyEvent) -> Option<TreeStep> {
    let m = &event.mods;
    if m.cmd || m.ctrl || m.alt || m.logo || m.shift {
        return None;
    }
    match event.key {
        rune::Key::Down => Some(TreeStep::Down),
        rune::Key::Up => Some(TreeStep::Up),
        rune::Key::Home => Some(TreeStep::Home),
        rune::Key::End => Some(TreeStep::End),
        rune::Key::PageDown => Some(TreeStep::PageDown),
        rune::Key::PageUp => Some(TreeStep::PageUp),
        rune::Key::Right => Some(TreeStep::Right),
        rune::Key::Left => Some(TreeStep::Left),
        _ => None,
    }
}

/// Target row index for one vertical step over the visible tree rows.
///
/// Visible rows are the flattened tree (see visible_entries) in display
/// order, so hidden children of collapsed folders are skipped. One
/// Down/Up moves exactly one visible row and clamps at both ends. With
/// no selection, Down enters at the first row, Up and PageDown at the
/// last, PageUp at the first, mirroring the focus group entry points.
/// Left and Right are horizontal steps handled by the caller; their
/// target here is the current row.
fn tree_nav_target(visible: &[&str], selected: Option<&str>, step: TreeStep) -> Option<usize> {
    if visible.is_empty() {
        return None;
    }
    let last = visible.len() - 1;
    let current = selected.and_then(|relative| visible.iter().position(|row| *row == relative));
    match step {
        TreeStep::Home => Some(0),
        TreeStep::End => Some(last),
        TreeStep::Down => Some(current.map_or(0, |index| (index + 1).min(last))),
        TreeStep::Up => Some(current.map_or(last, |index| index.saturating_sub(1))),
        TreeStep::PageDown => {
            Some(current.map_or(last, |index| (index + TREE_PAGE_ROWS).min(last)))
        }
        TreeStep::PageUp => Some(current.map_or(0, |index| index.saturating_sub(TREE_PAGE_ROWS))),
        TreeStep::Left | TreeStep::Right => Some(current.unwrap_or(0)),
    }
}

/// Parent folder relative path, or None at the root level.
fn parent_relative(relative: &str) -> Option<&str> {
    relative.rsplit_once('/').map(|(parent, _)| parent)
}

/// Left/Right for the inspector Files tree over the visible rows.
///
/// Right expands a collapsed folder or, on an expanded folder, moves to
/// its first visible child. Left collapses an expanded folder or, on a
/// file or collapsed folder, moves to the parent folder row. Root rows
/// and files under Right stay put. The key is consumed whenever a
/// visible row is selected, mirroring the clamped vertical steps.
fn inspector_tree_horizontal(app: &mut App, tx: &mut rune::Tx, right: bool) -> bool {
    enum HorizontalPlan {
        Toggle { relative: String, index: usize },
        Move { relative: String, index: usize },
        Stay,
    }
    let Some(selected) = app.selected_file.clone() else {
        return false;
    };
    // Plan against the borrowed visible rows first; the owned plan is
    // applied after that borrow ends.
    let plan = {
        let visible = crate::workspace_files::visible_entries(&app.files, &app.file_tree_expanded);
        let Some(index) = visible
            .iter()
            .position(|row| row.entry.relative == selected)
        else {
            return false;
        };
        let current = visible[index].entry.clone();
        let expanded = visible[index].expanded;
        if right {
            if current.dir && expanded {
                match visible.get(index + 1) {
                    Some(child)
                        if parent_relative(&child.entry.relative)
                            == Some(current.relative.as_str()) =>
                    {
                        HorizontalPlan::Move {
                            relative: child.entry.relative.clone(),
                            index: index + 1,
                        }
                    }
                    _ => HorizontalPlan::Stay,
                }
            } else if current.dir {
                HorizontalPlan::Toggle {
                    relative: current.relative,
                    index,
                }
            } else {
                HorizontalPlan::Stay
            }
        } else if current.dir && expanded {
            HorizontalPlan::Toggle {
                relative: current.relative,
                index,
            }
        } else {
            match parent_relative(&selected)
                .and_then(|parent| visible.iter().position(|row| row.entry.relative == parent))
            {
                Some(parent_index) => HorizontalPlan::Move {
                    relative: visible[parent_index].entry.relative.clone(),
                    index: parent_index,
                },
                None => HorizontalPlan::Stay,
            }
        }
    };
    match plan {
        HorizontalPlan::Toggle { relative, index } => {
            app.toggle_file_folder(&relative);
            tx.focus(format!("file-{index}"), true);
        }
        HorizontalPlan::Move { relative, index } => {
            app.open_file(&relative);
            tx.focus(format!("file-{index}"), true);
        }
        HorizontalPlan::Stay => {}
    }
    tx.instant();
    true
}

/// Arrow/Home/End/Page navigation for the inspector Files tree.
///
/// The tree rows are a Rune focus group with focus-follows, so when a row
/// itself holds focus the runtime moves focus and presses the landed row
/// before this handler runs. This handler covers the states the focus group
/// cannot: nothing focused, focus on the preview pane, and Page keys (the
/// tree role is not paged by the focus group). Either way a discrete press
/// selects exactly one visible row (clamped), loads its preview through the
/// same path as a click, returns focus to the selected row, and repaints
/// instantly. Left and Right expand, collapse, descend, and ascend over
/// the same visible rows. A focused text field keeps its arrows for the
/// caret.
fn inspector_tree_key(app: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if !app.inspector_open
        || !matches!(app.inspector_tab, InspectorTab::Files)
        || !matches!(app.overlay, Overlay::None)
        || !matches!(app.view, View::Session)
        || app.files.is_empty()
    {
        return false;
    }
    let Some(step) = tree_step(event) else {
        return false;
    };
    if matches!(tx.focused(), Some(key) if TREE_CARAT_KEYS.contains(&key)) {
        return false;
    }
    let visible = crate::workspace_files::visible_entries(&app.files, &app.file_tree_expanded);
    if visible.is_empty() {
        return false;
    }
    match step {
        TreeStep::Left => inspector_tree_horizontal(app, tx, false),
        TreeStep::Right => inspector_tree_horizontal(app, tx, true),
        _ => {
            let relatives: Vec<&str> = visible
                .iter()
                .map(|row| row.entry.relative.as_str())
                .collect();
            let selected = app.selected_file.as_deref().map(str::to_string);
            let Some(target) = tree_nav_target(&relatives, selected.as_deref(), step) else {
                return false;
            };
            let relative = visible[target].entry.relative.clone();
            app.open_file(&relative);
            tx.focus(format!("file-{target}"), true);
            tx.instant();
            true
        }
    }
}

/// Owned rows of the sidebar session list, in display order. Mirrors
/// `ui::sidebar::view`: current session first, then saved sessions that
/// pass the query and are not archived. Live Tab lands on each row
/// ancestor (`session-current`/`session-{index}`), so roving targets
/// those keys; the leaf buttons inside share the same order.
fn sidebar_session_leaves(app: &App) -> Vec<String> {
    let query = app.session_query.text.trim().to_lowercase();
    let matches = |title: &str, workspace: &str, id: &str| {
        query.is_empty()
            || title.to_lowercase().contains(&query)
            || workspace.to_lowercase().contains(&query)
            || id.to_lowercase().contains(&query)
    };
    let mut leaves = Vec::with_capacity(app.saved.len() + 1);
    leaves.push("session-current".to_string());
    for (index, session) in app.saved.iter().enumerate() {
        if app.session_state.archived.contains(&session.id) {
            continue;
        }
        if !matches(&session.title, &session.workspace, &session.id) {
            continue;
        }
        leaves.push(format!("session-{index}"));
    }
    leaves
}

/// Up/Down routing for the sidebar session list.
///
/// Rune's generic directional focus does not move between the session
/// rows in the live window, and the app-level `on_key` never runs with
/// a row focused, so each row carries its own handler instead:
/// Down/Up step focus to the neighbouring row (clamped), Home/End jump
/// to the ends. Only plain arrows act. `index` is the row's position
/// in the same display order `sidebar_session_leaves` mirrors
/// (None = current session, first).
pub fn session_row_key(
    app: &mut App,
    index: Option<usize>,
    event: &rune::KeyEvent,
    tx: &mut rune::Tx,
) -> bool {
    let step = match tree_step(event) {
        Some(TreeStep::Down) => 1isize,
        Some(TreeStep::Up) => -1,
        Some(TreeStep::Home) => isize::MIN,
        Some(TreeStep::End) => isize::MAX,
        _ => return false,
    };
    if !matches!(app.overlay, Overlay::None) {
        return false;
    }
    let leaves = sidebar_session_leaves(app);
    if leaves.len() < 2 {
        return false;
    }
    let own_key = match index {
        Some(index) => format!("session-{index}"),
        None => "session-current".to_string(),
    };
    let Some(current) = leaves.iter().position(|key| *key == own_key) else {
        return false;
    };
    let target = if step == isize::MIN {
        0
    } else if step == isize::MAX {
        leaves.len() - 1
    } else {
        (current as isize + step).clamp(0, leaves.len() as isize - 1) as usize
    };
    if target == current {
        return true;
    }
    tx.focus(leaves[target].clone(), true);
    tx.instant();
    true
}

/// Fallback routing used when no row handler fires (harness clicks).
fn sidebar_session_key(app: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let Some(focused) = tx.focused().map(str::to_string) else {
        return false;
    };
    let leaves = sidebar_session_leaves(app);
    let Some(pos) = leaves.iter().position(|key| *key == focused) else {
        return false;
    };
    let index = if pos == 0 { None } else { Some(pos - 1) };
    session_row_key(app, index, event, tx)
}

#[cfg(test)]
mod tests;
