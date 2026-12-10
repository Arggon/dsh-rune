//! Keyboard commands that are not owned by a focused control.

use crate::app::{App, Overlay, View};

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
