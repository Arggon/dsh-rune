//! Keyboard commands that are not owned by a focused control.

use crate::app::{App, InspectorTab, Overlay, View};

/// Keyboard commands that are not owned by a focused control.
pub fn on_key(app: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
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
    if matches!(event.key, rune::Key::Escape) && matches!(app.overlay, Overlay::Model) && app.model_submenu.is_some() {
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
        _ => None,
    }
}

/// Target row index for one step over the visible flattened tree rows.
///
/// Rows are app.files in display order (folders already expanded over their
/// children). One Down/Up moves exactly one visible row and clamps at both
/// ends. With no selection, Down enters at the first row, Up and PageDown at
/// the last, PageUp at the first, mirroring the focus group entry points.
fn tree_nav_target(
    files: &[crate::workspace_files::FileEntry],
    selected: Option<&str>,
    step: TreeStep,
) -> Option<usize> {
    if files.is_empty() {
        return None;
    }
    let last = files.len() - 1;
    let current = selected.and_then(|relative| files.iter().position(|file| file.relative == relative));
    match step {
        TreeStep::Home => Some(0),
        TreeStep::End => Some(last),
        TreeStep::Down => Some(current.map_or(0, |index| (index + 1).min(last))),
        TreeStep::Up => Some(current.map_or(last, |index| index.saturating_sub(1))),
        TreeStep::PageDown => Some(current.map_or(last, |index| (index + TREE_PAGE_ROWS).min(last))),
        TreeStep::PageUp => Some(current.map_or(0, |index| index.saturating_sub(TREE_PAGE_ROWS))),
    }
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
/// instantly. A focused text field keeps its arrows for the caret.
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
    let selected = app.selected_file.as_deref().map(str::to_string);
    let Some(target) = tree_nav_target(&app.files, selected.as_deref(), step) else {
        return false;
    };
    let relative = app.files[target].relative.clone();
    app.open_file(&relative);
    tx.focus(format!("file-{target}"), true);
    tx.instant();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, relative: &str, dir: bool, depth: usize) -> crate::workspace_files::FileEntry {
        crate::workspace_files::FileEntry {
            name: name.to_string(),
            relative: relative.to_string(),
            dir,
            depth,
            bytes: 0,
        }
    }

    /// Visible rows in display order: folders expanded over their children.
    fn tree_files() -> Vec<crate::workspace_files::FileEntry> {
        vec![
            entry("docs", "docs", true, 0),
            entry("a.txt", "docs/a.txt", false, 1),
            entry("b.txt", "docs/b.txt", false, 1),
            entry("root.txt", "root.txt", false, 0),
            entry("src", "src", true, 0),
            entry("main.rs", "src/main.rs", false, 1),
        ]
    }

    fn tree_app(selected: Option<&str>) -> App {
        let mut app = App::default();
        app.inspector_open = true;
        app.inspector_tab = InspectorTab::Files;
        app.files = tree_files();
        app.selected_file = selected.map(str::to_string);
        app
    }

    fn plain(app: &mut App, key: rune::Key) -> (bool, rune::Tx) {
        let event = rune::KeyEvent { key, mods: rune::Mods::default() };
        let mut tx = rune::Tx::default();
        let handled = on_key(app, &event, &mut tx);
        (handled, tx)
    }

    #[test]
    fn tree_step_moves_one_visible_row_and_clamps() {
        let files = tree_files();
        let target = |selected: Option<&str>, step: TreeStep| tree_nav_target(&files, selected, step);
        // One press = exactly one visible row, folders included.
        assert_eq!(target(Some("docs"), TreeStep::Down), Some(1));
        assert_eq!(target(Some("docs/a.txt"), TreeStep::Down), Some(2));
        assert_eq!(target(Some("docs/b.txt"), TreeStep::Down), Some(3));
        assert_eq!(target(Some("root.txt"), TreeStep::Down), Some(4));
        assert_eq!(target(Some("src/main.rs"), TreeStep::Down), Some(5));
        assert_eq!(target(Some("root.txt"), TreeStep::Up), Some(2));
        // Boundaries clamp instead of wrapping.
        assert_eq!(target(Some("docs"), TreeStep::Up), Some(0));
        assert_eq!(target(Some("src/main.rs"), TreeStep::Down), Some(5));
        // No selection enters like the focus group does.
        assert_eq!(target(None, TreeStep::Down), Some(0));
        assert_eq!(target(None, TreeStep::Up), Some(5));
        assert_eq!(target(None, TreeStep::PageUp), Some(0));
        assert_eq!(target(None, TreeStep::PageDown), Some(5));
        // Home/End and pages clamp to the ends.
        assert_eq!(target(Some("root.txt"), TreeStep::Home), Some(0));
        assert_eq!(target(Some("root.txt"), TreeStep::End), Some(5));
        assert_eq!(target(Some("docs/a.txt"), TreeStep::PageDown), Some(5));
        assert_eq!(target(Some("src/main.rs"), TreeStep::PageUp), Some(0));
        assert_eq!(tree_nav_target(&[], Some("docs"), TreeStep::Down), None);
    }

    #[test]
    fn discrete_down_selects_one_row_focuses_it_and_repaints_instantly() {
        let mut app = tree_app(Some("docs/a.txt"));
        let (handled, tx) = plain(&mut app, rune::Key::Down);
        assert!(handled);
        assert_eq!(app.selected_file.as_deref(), Some("docs/b.txt"));
        let _ = tx;

        // Landing on a folder selects it and clears any preview.
        let mut app = tree_app(Some("root.txt"));
        app.file_preview = Some(crate::app::FilePreview {
            relative: "root.txt".to_string(),
            text: "root".to_string(),
            truncated: false,
        });
        let (handled, _tx) = plain(&mut app, rune::Key::Down);
        assert!(handled);
        assert_eq!(app.selected_file.as_deref(), Some("src"));
        assert!(app.file_preview.is_none(), "a folder row carries no preview");

        // At the last row, Down is consumed and selection stays put.
        let mut app = tree_app(Some("src/main.rs"));
        let (handled, _tx) = plain(&mut app, rune::Key::Down);
        assert!(handled);
        assert_eq!(app.selected_file.as_deref(), Some("src/main.rs"));

        // No selection: Down enters at the first row.
        let mut app = tree_app(None);
        let (handled, _tx) = plain(&mut app, rune::Key::Down);
        assert!(handled);
        assert_eq!(app.selected_file.as_deref(), Some("docs"));
    }

    #[test]
    fn modified_arrows_are_not_tree_steps() {
        let mut app = tree_app(Some("docs/a.txt"));
        let event = rune::KeyEvent {
            key: rune::Key::Down,
            mods: rune::Mods { shift: true, ..Default::default() },
        };
        let mut tx = rune::Tx::default();
        assert!(!on_key(&mut app, &event, &mut tx));
        assert_eq!(app.selected_file.as_deref(), Some("docs/a.txt"));

        // Another inspector tab, a closed inspector, and an overlay all
        // leave the key to their other handlers.
        let mut app = tree_app(Some("docs/a.txt"));
        app.inspector_tab = InspectorTab::Environment;
        let (handled, _tx) = plain(&mut app, rune::Key::Down);
        assert!(!handled);
        let mut app = tree_app(Some("docs/a.txt"));
        app.inspector_open = false;
        let (handled, _tx) = plain(&mut app, rune::Key::Down);
        assert!(!handled);
        let mut app = tree_app(Some("docs/a.txt"));
        app.overlay = Overlay::Settings;
        let (handled, _tx) = plain(&mut app, rune::Key::Down);
        assert!(!handled);
    }

    fn runtime_with(app: App) -> rune::Runtime<App> {
        let mut rt = rune::Runtime::new(app, super::super::view, (1280.0, 820.0), rune::Env::new(true, 1.0));
        rt.on_key = Some(on_key);
        rt.poll = Some(|app: &mut App, time: f64, tx: &mut rune::Tx| app.poll(time, tx));
        rt.frame(0.0);
        rt
    }

    fn press_key(rt: &mut rune::Runtime<App>, key: rune::Key) {
        rt.key(rune::KeyEvent { key, mods: rune::Mods::default() });
        rt.frame(0.1);
    }

    #[test]
    fn inspector_tree_arrows_step_one_row_from_a_clicked_row() {
        let mut rt = runtime_with(tree_app(Some("docs/a.txt")));
        rt.try_click("file-1").expect("docs/a.txt row present");
        rt.frame(0.1);
        assert_eq!(rt.state.selected_file.as_deref(), Some("docs/a.txt"));
        // One discrete press moves exactly one visible row, focus included.
        press_key(&mut rt, rune::Key::Down);
        assert_eq!(rt.state.selected_file.as_deref(), Some("docs/b.txt"));
        assert_eq!(rt.presented_focus_key(), Some("file-2"));
        // Repeated presses keep stepping one row at a time (held-key repeat
        // arrives as repeated presses).
        press_key(&mut rt, rune::Key::Down);
        assert_eq!(rt.state.selected_file.as_deref(), Some("root.txt"));
        assert_eq!(rt.presented_focus_key(), Some("file-3"));
        press_key(&mut rt, rune::Key::Up);
        assert_eq!(rt.state.selected_file.as_deref(), Some("docs/b.txt"));
        press_key(&mut rt, rune::Key::End);
        assert_eq!(rt.state.selected_file.as_deref(), Some("src/main.rs"));
        press_key(&mut rt, rune::Key::Home);
        assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
        // At the boundary the selection clamps.
        press_key(&mut rt, rune::Key::Up);
        assert_eq!(rt.state.selected_file.as_deref(), Some("docs"));
    }

    #[test]
    fn composer_arrows_keep_the_caret_and_do_not_move_the_tree() {
        let mut app = tree_app(Some("docs/a.txt"));
        app.draft = rune::TextEdit::new("one\ntwo");
        let mut rt = runtime_with(app);
        rt.try_click("composer").expect("composer present");
        rt.frame(0.1);
        assert_eq!(rt.presented_focus_key(), Some("composer"));
        press_key(&mut rt, rune::Key::Down);
        assert_eq!(rt.state.selected_file.as_deref(), Some("docs/a.txt"), "the caret owns arrows in a text field");
        assert_eq!(rt.presented_focus_key(), Some("composer"));
        assert_eq!(rt.state.draft.text, "one\ntwo");
    }
}