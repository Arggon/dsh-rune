//! Application entry points shared by the window host and headless tooling.

use crate::app::{App, Overlay, View};

mod scenes;
mod scenes_extra;
mod scenes_phase_e;

pub use scenes::scenes;

/// Set by the tray "Quit" item; drained by the frame poll.
static TRAY_QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The main window handle, used to hide to and restore from the tray.
static WINDOW: std::sync::Mutex<Option<rune::WindowHandle>> = std::sync::Mutex::new(None);

/// Remember the first native window.
pub fn set_window(handle: rune::WindowHandle) {
    if let Ok(mut window) = WINDOW.lock() {
        *window = Some(handle);
    }
}

/// Hide the main window without closing it.
pub fn hide_window() {
    if let Ok(window) = WINDOW.lock()
        && let Some(window) = window.as_ref()
    {
        window.hide();
    }
}

/// Show and focus the main window.
pub fn show_window() {
    if let Ok(window) = WINDOW.lock()
        && let Some(window) = window.as_ref()
    {
        window.show();
        window.focus();
    }
}

/// Drain a tray quit request.
pub fn take_tray_quit() -> bool {
    TRAY_QUIT.swap(false, std::sync::atomic::Ordering::AcqRel)
}

/// Install the system-tray icon for the app's lifetime.
pub fn install_tray(wake: rune::Waker) {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let inside = dx * dx + dy * dy <= 49.0;
            pixels.extend_from_slice(if inside {
                &[77, 148, 255, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    let icon = rune::TrayIcon::rgba(16, 16, pixels);
    let spec = rune::TraySpec::new("ai.dsh.rune", "DSH Rune", icon)
        .tooltip("DSH Rune")
        .menu_on_primary_click(true)
        .menu(vec![
            rune::TrayItem::action("show", crate::t!("tray.show")),
            rune::TrayItem::action("hide", crate::t!("tray.hide")),
            rune::TrayItem::action("new-window", crate::t!("tray.new_window")),
            rune::TrayItem::action("quit", crate::t!("tray.quit")),
        ]);
    match rune::Tray::new(spec, move |event| {
        match event {
            rune::TrayEvent::Activate { .. } => show_window(),
            rune::TrayEvent::Menu(id) => match id.as_str() {
                "show" => show_window(),
                "hide" => hide_window(),
                "quit" => {
                    TRAY_QUIT.store(true, std::sync::atomic::Ordering::Release);
                }
                "new-window" => {
                    if let Ok(executable) = std::env::current_exe() {
                        let _ = std::process::Command::new(executable).spawn();
                    }
                }
                _ => {}
            },
            _ => {}
        }
        wake();
    }) {
        Ok(tray) => std::mem::forget(tray),
        Err(error) => eprintln!("tray unavailable: {error}"),
    }
}

/// Generate a client-side session id in the reference client's format.
pub(crate) fn mint_session_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("session-{nanos:032x}")
}

/// Whether this process was started by Rune's headless tooling.
pub fn is_headless_run() -> bool {
    const FLAGS: &[&str] = &[
        "--snap",
        "--tree",
        "--scene",
        "--list-scenes",
        "--script",
        "--trace",
        "--strip",
        "--html",
        "--video",
        "--list-windows",
    ];
    std::env::args().any(|arg| FLAGS.iter().any(|flag| arg == *flag))
}

/// The window view: page, sidebar, content card, and modal layer.
pub fn view(app: &App, cx: &mut rune::Cx<App>) -> rune::El {
    let theme = app.theme(cx.system_dark());
    cx.focus_ring(2.0, 1.0, theme.focus);
    let width = cx
        .layout_size("app-root")
        .map(|size| size[0])
        .unwrap_or(1280.0);
    let show_sidebar = app.sidebar_open && width >= 940.0;
    crate::ui::shell::view(app, &theme, width, show_sidebar, cx.env().scale)
        .on_window_focus(|app: &mut App, focused: bool, _tx: &mut rune::Tx| {
            app.window_focused = focused;
        })
}

/// Deep link from the process arguments.
///
/// Accepts `dsh://session/<id>`, `dsh://sessions/<id>`, other `dsh://` view
/// links, and `--session <id>`.
pub fn launch_link() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--session" {
            return args.next().filter(|id| !id.is_empty());
        }
        if arg.starts_with("dsh://") {
            return Some(arg);
        }
    }
    None
}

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

#[cfg(test)]
mod tests {
    use super::*;

    fn press(app: &mut App, key: rune::Key, shift: bool) -> bool {
        let event = rune::KeyEvent { key, mods: rune::Mods { cmd: true, shift, ..Default::default() } };
        let mut tx = rune::Tx::default();
        on_key(app, &event, &mut tx)
    }

    #[test]
    fn ctrl_digit_view_keys_still_switch_views() {
        let mut app = App::default();
        assert!(press(&mut app, rune::Key::Command('2'), false));
        assert_eq!(app.view, View::Workspaces);
        assert!(press(&mut app, rune::Key::Command('3'), false));
        assert_eq!(app.view, View::Automation);
        assert!(press(&mut app, rune::Key::Command('4'), false));
        assert_eq!(app.view, View::Extensions);
        assert_eq!(app.extensions_tab, crate::app::ExtensionsTab::Installed);
        assert!(press(&mut app, rune::Key::Command('5'), false));
        assert_eq!(app.view, View::Review);
        assert!(press(&mut app, rune::Key::Command('6'), false));
        assert_eq!(app.extensions_tab, crate::app::ExtensionsTab::Discover);
        assert!(press(&mut app, rune::Key::Command('1'), false));
        assert_eq!(app.view, View::Session);
    }

    #[test]
    fn ctrl_shift_t_and_s_open_the_activity_tab() {
        let mut app = App::default();
        assert!(press(&mut app, rune::Key::Command('t'), true));
        assert_eq!(app.session_tab, crate::app::SessionTab::Activity);
        app.session_tab = crate::app::SessionTab::Chat;
        assert!(press(&mut app, rune::Key::Text("S".to_string()), true));
        assert_eq!(app.session_tab, crate::app::SessionTab::Activity);
    }

    #[test]
    fn ctrl_k_attach_and_ctrl_q_quit_stay_fixed() {
        let mut app = App::default();
        assert!(press(&mut app, rune::Key::Command('k'), false));
        assert!(matches!(app.overlay, Overlay::AttachChooser));
        app.overlay = Overlay::None;
        assert!(press(&mut app, rune::Key::Command('q'), false));
        assert!(app.allow_quit);
    }

    #[test]
    fn locked_shortcut_map_is_unchanged() {
        // Every catalog default must round-trip through an event, so the
        // enumeration below covers the whole customizable map by construction.
        for spec in crate::keymap::COMMANDS {
            let event = rune::KeyEvent {
                key: rune::Key::Command(spec.default.key),
                mods: rune::Mods { cmd: true, shift: spec.default.shift, ..Default::default() },
            };
            assert_eq!(crate::keymap::Binding::from_event(&event), Some(spec.default), "{}", spec.id);
        }
        let mut app = App::default();
        // Ctrl+N new session clears the draft and returns to the chat tab.
        app.draft = rune::TextEdit::new("draft");
        app.session_tab = crate::app::SessionTab::Activity;
        assert!(press(&mut app, rune::Key::Command('n'), false));
        assert_eq!(app.draft.text, "");
        assert_eq!(app.session_tab, crate::app::SessionTab::Chat);
        // Ctrl+B toggles the sidebar.
        assert!(press(&mut app, rune::Key::Command('b'), false));
        assert!(!app.sidebar_open);
        // Ctrl+, opens Settings on the General tab.
        assert!(press(&mut app, rune::Key::Command(','), false));
        assert!(matches!(app.overlay, Overlay::Settings));
        assert_eq!(app.settings_tab, crate::app::SettingsTab::General);
        app.overlay = Overlay::None;
        // Ctrl+I and Ctrl+Shift+I both toggle the inspector.
        app.inspector_open = true;
        assert!(press(&mut app, rune::Key::Command('i'), false));
        assert!(!app.inspector_open);
        app.inspector_open = true;
        assert!(press(&mut app, rune::Key::Command('i'), true));
        assert!(!app.inspector_open);
        // Ctrl+F focuses session search (claimed, no view change).
        assert!(press(&mut app, rune::Key::Command('f'), false));
        // Ctrl+Shift+C returns to the chat tab.
        app.session_tab = crate::app::SessionTab::Activity;
        assert!(press(&mut app, rune::Key::Command('c'), true));
        assert_eq!(app.session_tab, crate::app::SessionTab::Chat);
        // Ctrl+Shift+F opens Extensions plugin settings; Ctrl+Shift+A opens Settings Account.
        assert!(press(&mut app, rune::Key::Command('f'), true));
        assert_eq!(app.view, View::Extensions);
        assert_eq!(app.extensions_tab, crate::app::ExtensionsTab::Installed);
        assert!(app.extensions_detail.is_none());
        assert!(press(&mut app, rune::Key::Command('a'), true));
        assert_eq!(app.settings_tab, crate::app::SettingsTab::Account);
        app.overlay = Overlay::None;
        // Ctrl+Shift+K forks; without a session it only reports that. A
        // shifted K arrives as text, as in the activity-alt test above.
        assert!(press(&mut app, rune::Key::Text("K".to_string()), true));
        assert!(app.toast.is_some());
        // Ctrl+Shift+L and Ctrl+Shift+U open Extensions tabs.
        assert!(press(&mut app, rune::Key::Command('l'), true));
        assert_eq!(app.view, View::Extensions);
        assert_eq!(app.extensions_tab, crate::app::ExtensionsTab::Skills);
        assert!(press(&mut app, rune::Key::Command('u'), true));
        assert_eq!(app.extensions_tab, crate::app::ExtensionsTab::Installed);
        // Ctrl+Shift+X opens the inspector on the terminal tab.
        assert!(press(&mut app, rune::Key::Command('x'), true));
        assert!(app.inspector_open);
        assert_eq!(app.inspector_tab, crate::app::InspectorTab::Terminal);
        app.inspector_open = false;
        // Ctrl+S saves only inside the file editor.
        assert!(!press(&mut app, rune::Key::Command('s'), false));
        app.overlay = Overlay::FileEditor;
        assert!(press(&mut app, rune::Key::Command('s'), false));
        assert!(matches!(app.overlay, Overlay::FileEditor));
    }

    #[test]
    fn recording_assigns_rejects_conflicts_and_esc_cancels() {
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.begin_recording_shortcut("new-session", &mut tx);
        assert!(press(&mut app, rune::Key::Command('n'), true));
        assert_eq!(app.session_state.shortcut_binding("new-session"), Some(crate::keymap::Binding::primary_shift('n')));
        assert!(app.recording_shortcut.is_none());
        assert!(!press(&mut app, rune::Key::Command('n'), false));
        assert!(press(&mut app, rune::Key::Command('n'), true));
        app.begin_recording_shortcut("new-session", &mut tx);
        assert!(press(&mut app, rune::Key::Command('k'), false));
        assert!(app.shortcut_error.is_some());
        assert_eq!(app.session_state.shortcut_binding("new-session"), Some(crate::keymap::Binding::primary_shift('n')));
        assert!(press(&mut app, rune::Key::Escape, false));
        assert!(app.recording_shortcut.is_none());
        app.session_state.keymap.remove("new-session");
        app.session_state.save();
    }

    fn runtime_with(app: App) -> rune::Runtime<App> {
        let mut rt = rune::Runtime::new(app, view, (1280.0, 820.0), rune::Env::new(true, 1.0));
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
    fn settings_tabs_rove_with_arrow_keys_and_activate_on_enter() {
        let mut app = App::default();
        app.overlay = Overlay::Settings;
        let mut rt = runtime_with(app);
        rt.try_click("settings-tab-General").expect("general tab present");
        rt.frame(0.1);
        assert_eq!(rt.presented_focus_key(), Some("settings-tab-General"));
        press_key(&mut rt, rune::Key::Right);
        assert_eq!(rt.presented_focus_key(), Some("settings-tab-Models"));
        press_key(&mut rt, rune::Key::Enter);
        assert_eq!(rt.state.settings_tab, crate::app::SettingsTab::Models);
        press_key(&mut rt, rune::Key::Left);
        assert_eq!(rt.presented_focus_key(), Some("settings-tab-General"));
        press_key(&mut rt, rune::Key::End);
        assert_eq!(rt.presented_focus_key(), Some("settings-tab-Shortcuts"));
    }

    #[test]
    fn escape_closes_settings_and_restores_focus_to_the_invoker() {
        let mut rt = runtime_with(App::default());
        rt.try_click("open-settings").expect("settings gear present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::Settings));
        press_key(&mut rt, rune::Key::Escape);
        assert!(matches!(rt.state.overlay, Overlay::None));
        assert_eq!(rt.presented_focus_key(), Some("open-settings"));
    }

    fn permission_app() -> App {
        let mut app = App::default();
        app.session = crate::model::fixtures::chat();
        app.settings_namespaces = Some(vec![crate::model::fixtures::permission_namespace()]);
        app
    }

    fn has_key<S>(rt: &rune::Runtime<S>, key: &str) -> bool {
        rt.elements().iter().any(|e| e.key.as_deref() == Some(key))
    }

    fn extensions_search_app() -> App {
        let mut app = App::default();
        app.session = crate::model::fixtures::chat();
        app.settings_namespaces = Some(crate::model::fixtures::settings_namespaces());
        app.profile = Some(crate::model::fixtures::panel_profile());
        app.sdk_plugins = Some(crate::model::fixtures::sdk_plugins());
        app.sdk_bundles = Some(crate::model::fixtures::sdk_bundles());
        app.profile.as_mut().expect("profile fixture").plugins.push(crate::dsh_state::PluginRow {
            section: "sdk-rune".into(),
            id: "llm-zen-proxy".into(),
            package: "@deepseek-ai/dsh-llm-zen-proxy".into(),
            state: crate::dsh_state::PluginState::Disabled,
            rune_patch: true,
        });
        app.open_extensions(crate::app::ExtensionsTab::Installed);
        app
    }

    #[test]
    fn extensions_search_filters_rows_clear_button_and_escape_restore() {
        let mut app = extensions_search_app();
        app.extensions_query = rune::TextEdit::new("zen");
        let mut rt = runtime_with(app);
        assert!(has_key(&rt, "extensions-search"), "shared search field present");
        assert!(has_key(&rt, "extensions-search-clear"), "clear affordance present for a non-empty query");
        assert!(has_key(&rt, "plugin-llm-zen-proxy"), "the zen row stays visible");
        assert!(has_key(&rt, "plugin-toggle-llm-zen-proxy"), "the zen toggle stays present");
        assert!(!has_key(&rt, "plugin-agent"), "non-matching plugin rows are hidden");
        assert_eq!(
            rt.state.profile.as_ref().expect("profile fixture").plugins.len(),
            8,
            "filtering leaves the underlying inventory untouched"
        );
        rt.try_click("extensions-search-clear").expect("clear button present");
        rt.frame(0.1);
        assert_eq!(rt.state.extensions_query.text, "", "clear button empties the query");
        assert!(has_key(&rt, "plugin-agent"), "clearing restores the full list");

        let mut app = extensions_search_app();
        app.extensions_query = rune::TextEdit::new("zen");
        let mut rt = runtime_with(app);
        assert!(!has_key(&rt, "plugin-agent"), "query filters again");
        rt.try_click("extensions-search").expect("search field present");
        rt.frame(0.1);
        press_key(&mut rt, rune::Key::Escape);
        assert_eq!(rt.state.extensions_query.text, "", "escape clears the query");
        assert!(has_key(&rt, "plugin-agent"), "escape restores the full list");
    }

    #[test]
    fn extensions_search_persists_across_tabs_and_hides_on_profile() {
        let mut app = extensions_search_app();
        app.extensions_query = rune::TextEdit::new("zen");
        let mut rt = runtime_with(app);
        rt.try_click("extensions-tab-Skills").expect("skills tab present");
        rt.frame(0.1);
        assert_eq!(rt.state.extensions_tab, crate::app::ExtensionsTab::Skills);
        assert_eq!(rt.state.extensions_query.text, "zen", "query persists across tab switches");
        assert!(has_key(&rt, "extensions-search"), "the one field shows on Skills");
        rt.try_click("extensions-tab-Profile").expect("profile tab present");
        rt.frame(0.1);
        rt.frame(0.2);
        assert!(!has_key(&rt, "extensions-search"), "the field hides on Profile");
        rt.try_click("extensions-tab-Installed").expect("installed tab present");
        rt.frame(0.1);
        rt.frame(0.2);
        assert_eq!(rt.state.extensions_query.text, "zen", "query still there back on Installed");
        assert!(has_key(&rt, "plugin-llm-zen-proxy"), "filtered row still shown");
        rt.state.extensions_query = rune::TextEdit::new("");
    }
    #[test]
    fn permission_dropdown_opens_and_escape_returns_focus_to_the_chip() {
        let mut rt = runtime_with(permission_app());
        rt.try_click("composer-permission").expect("permission chip present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::PermissionMenu));
        assert!(has_key(&rt, "permission-preset-read-only"), "current preset rows present");
        assert!(has_key(&rt, "permission-preset-workspace-write"));
        assert!(has_key(&rt, "permission-preset-danger-full-access"));
        assert!(has_key(&rt, "permission-default-read-only"), "footer default rows present");
        assert!(has_key(&rt, "permission-reset-base"), "overridden fixture offers reset to base");
        press_key(&mut rt, rune::Key::Escape);
        assert!(matches!(rt.state.overlay, Overlay::None), "escape closes the dropdown");
        assert_eq!(rt.presented_focus_key(), Some("composer-permission"));
    }

    #[test]
    fn permission_dropdown_outside_press_closes_it() {
        let mut rt = runtime_with(permission_app());
        rt.try_click("composer-permission").expect("permission chip present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::PermissionMenu));
        rt.try_click("permission-menu-scrim").expect("dismiss scrim present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::None), "outside press closes the dropdown");
    }

    #[test]
    fn permission_dropdown_arrows_rove_and_enter_applies_the_preset() {
        let mut rt = runtime_with(permission_app());
        rt.try_click("composer-permission").expect("permission chip present");
        rt.frame(0.1);
        assert_eq!(
            rt.presented_focus_key(),
            Some("permission-preset-workspace-write"),
            "open focuses the current preset row"
        );
        press_key(&mut rt, rune::Key::Up);
        assert_eq!(
            rt.presented_focus_key(),
            Some("permission-preset-read-only"),
            "arrows rove between preset rows"
        );
        press_key(&mut rt, rune::Key::Enter);
        assert!(matches!(rt.state.overlay, Overlay::None), "enter selection closes the dropdown");
        assert_eq!(rt.state.draft.text, "/permission read-only");
        assert_eq!(rt.state.session.permission.as_deref(), Some("workspace-write"));
        // The frame poll persists the draft; clear it so the shared state file stays clean.
        rt.state.draft = rune::TextEdit::new("");
        rt.frame(0.1);
    }

    fn model_picker_app() -> App {
        let mut app = App::default();
        app.profile = Some(crate::model::fixtures::panel_profile());
        app.session_state.model_favorites.clear();
        app.session_state.model_recents.clear();
        app.session_state.model_hidden.clear();
        app.session_state.model_reasoning.clear();
        app.overlay = Overlay::Model;
        app
    }

    fn press_command_key(rt: &mut rune::Runtime<App>, key: char) {
        rt.key(rune::KeyEvent {
            key: rune::Key::Command(key),
            mods: rune::Mods { cmd: true, ..Default::default() },
        });
        rt.frame(0.1);
    }

    #[test]
    fn model_picker_arrows_move_and_ctrl_f_favorites_the_selected_row() {
        let mut rt = runtime_with(model_picker_app());
        assert!(has_key(&rt, "model-search"), "search field present");
        assert!(has_key(&rt, "model-manage"), "manage-models button present");
        assert!(has_key(&rt, "model-add-provider"), "add-provider button present");
        press_key(&mut rt, rune::Key::Down);
        assert_eq!(rt.presented_focus_key(), Some("model-row-1"), "arrows move rows");
        press_command_key(&mut rt, 'f');
        let key = crate::model_picker::model_key("deepseek-official", "deepseek-v4-pro");
        assert!(
            rt.state.session_state.model_favorites.contains(&key),
            "ctrl+f favorites the selected model"
        );
        assert_eq!(
            rt.presented_focus_key(),
            Some("model-row-0"),
            "focus follows the row into Favorites"
        );
        // The toggle persisted to the real state file; undo it.
        rt.state.session_state.toggle_model_favorite(&key);
    }

    #[test]
    fn model_picker_escape_closes_submenu_before_the_dialog() {
        let mut rt = runtime_with(model_picker_app());
        rt.try_click("model-reasoning-0").expect("reasoning affordance present");
        rt.frame(0.1);
        assert!(rt.state.model_submenu.is_some(), "submenu opens");
        assert!(has_key(&rt, "model-level-high"), "reasoning levels present");
        press_key(&mut rt, rune::Key::Escape);
        assert!(rt.state.model_submenu.is_none(), "first escape closes only the submenu");
        assert!(matches!(rt.state.overlay, Overlay::Model), "dialog stays open");
        press_key(&mut rt, rune::Key::Escape);
        assert!(matches!(rt.state.overlay, Overlay::None), "second escape closes the dialog");
    }

    #[test]
    fn model_picker_reasoning_choice_stores_level_records_recent_and_applies() {
        let mut rt = runtime_with(model_picker_app());
        rt.try_click("model-reasoning-0").expect("reasoning affordance present");
        rt.frame(0.1);
        rt.try_click("model-level-high").expect("high level present");
        rt.frame(0.1);
        let key = crate::model_picker::model_key("deepseek-official", "deepseek-flash");
        assert_eq!(rt.state.config.effort.as_deref(), Some("high"), "route applies the level");
        assert_eq!(
            rt.state.session_state.model_reasoning_level(&key),
            Some("high".to_string()),
            "level stored per model"
        );
        assert_eq!(rt.state.session_state.model_recents.first(), Some(&key));
        assert!(matches!(rt.state.overlay, Overlay::None));
        // The choice persisted to the real state file; restore defaults.
        rt.state.session_state.model_reasoning.clear();
        rt.state.session_state.model_recents.clear();
        rt.state.session_state.save();
    }

    /// Profile with a DeepSeek route beside an id-only proxy route,
    /// mirroring the reported zen-proxy shape.
    fn model_picker_mixed_profile_app() -> App {
        let mut app = App::default();
        app.profile = Some(crate::dsh_state::ProfileInventory {
            sections: vec![],
            plugins: vec![],
            routes: vec![
                crate::dsh_state::ProviderRoute::with_model_efforts(
                    "deepseek-official".into(),
                    "DeepSeek API".into(),
                    vec!["deepseek-flash".into()],
                    &crate::dsh_state::DEEPSEEK_EFFORTS,
                ),
                crate::dsh_state::ProviderRoute {
                    provider: "opencode-zen-proxy".into(),
                    label: "OpenCode Zen (proxy)".into(),
                    models: vec!["muse-ember-1.1-free".into()],
                    model_efforts: std::collections::BTreeMap::new(),
                },
            ],
            default_provider: None,
            default_model: None,
        });
        app.session_state.model_favorites.clear();
        app.session_state.model_recents.clear();
        app.session_state.model_hidden.clear();
        app.session_state.model_reasoning.clear();
        app.overlay = Overlay::Model;
        app
    }

    #[test]
    fn unsupported_effort_is_not_offered_or_carried_over_to_id_only_model() {
        let mut app = model_picker_mixed_profile_app();
        let zen_key = crate::model_picker::model_key("opencode-zen-proxy", "muse-ember-1.1-free");
        let deepseek_key = crate::model_picker::model_key("deepseek-official", "deepseek-flash");
        // Regression: the picker offered the global DeepSeek levels for
        // every row, and a plain click carried the current max effort
        // onto the id-only model, so initialize failed with -32603.
        assert_eq!(
            app.model_reasoning_levels("opencode-zen-proxy", "muse-ember-1.1-free"),
            vec!["default"],
            "id-only model offers only Default"
        );
        assert_eq!(
            app.model_reasoning_levels("deepseek-official", "deepseek-flash"),
            vec!["default", "low", "high", "max"],
            "deepseek model keeps its supported levels"
        );
        app.config.effort = Some("max".to_string());
        assert_eq!(
            app.model_row_effort("opencode-zen-proxy", "muse-ember-1.1-free"),
            None,
            "current max effort is not carried onto the id-only model"
        );
        app.session_state.model_reasoning.insert(zen_key.clone(), "max".into());
        app.session_state.model_reasoning.insert(deepseek_key.clone(), "high".into());
        assert_eq!(
            app.model_row_effort("opencode-zen-proxy", "muse-ember-1.1-free"),
            None,
            "stored max is not applied to the id-only model"
        );
        assert_eq!(
            app.model_row_effort("deepseek-official", "deepseek-flash"),
            Some("high".to_string()),
            "stored high still applies to the deepseek model"
        );
        // Restore the persisted picker stores this test borrowed.
        app.session_state.model_reasoning.clear();
        app.session_state.save();
    }

    #[test]
    fn stored_poisoned_level_is_sanitized_and_supported_level_survives() {
        let mut app = model_picker_mixed_profile_app();
        let zen_key = crate::model_picker::model_key("opencode-zen-proxy", "muse-ember-1.1-free");
        let deepseek_key = crate::model_picker::model_key("deepseek-official", "deepseek-flash");
        let unknown_key = crate::model_picker::model_key("mystery", "mystery-model");
        app.session_state.model_reasoning.insert(zen_key.clone(), "max".into());
        app.session_state.model_reasoning.insert(deepseek_key.clone(), "high".into());
        app.session_state.model_reasoning.insert(unknown_key.clone(), "max".into());
        app.config.provider = "opencode-zen-proxy".into();
        app.config.model = "muse-ember-1.1-free".into();
        app.config.effort = Some("max".to_string());
        assert!(app.sanitize_stored_reasoning(), "poisoned stored level is dropped");
        assert_eq!(app.session_state.model_reasoning_level(&zen_key), None, "zen max level removed");
        assert_eq!(app.session_state.model_reasoning_level(&deepseek_key), Some("high".to_string()), "supported stored level survives");
        assert_eq!(app.session_state.model_reasoning_level(&unknown_key), Some("max".to_string()), "unknown route level is not proved unsupported");
        assert!(app.sanitize_current_route_effort(), "current max effort is dropped before initialize");
        assert_eq!(app.config.effort, None, "reconnect cannot resend the rejected effort");
        app.session_state.model_reasoning.clear();
        app.session_state.save();
    }

    #[test]
    fn id_only_model_submenu_offers_no_reasoning_levels() {
        let mut app = model_picker_mixed_profile_app();
        app.config.provider = "deepseek-official".into();
        app.config.model = "deepseek-flash".into();
        let mut rt = runtime_with(app);
        // Rows follow route order: deepseek first, then the proxy model.
        rt.try_click("model-reasoning-1").expect("proxy reasoning affordance present");
        rt.frame(0.1);
        assert!(has_key(&rt, "model-level-default"), "Default is offered");
        assert!(!has_key(&rt, "model-level-max"), "max is not offered for the id-only model");
        assert!(!has_key(&rt, "model-level-high"), "high is not offered for the id-only model");
        assert!(!has_key(&rt, "model-level-low"), "low is not offered for the id-only model");
    }
    #[test]
    fn model_picker_manage_back_preserves_search_and_integrations_returns() {
        let mut app = model_picker_app();
        app.model_query = rune::TextEdit::new("deepseek");
        let mut rt = runtime_with(app);
        rt.try_click("model-manage").expect("manage-models button present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::ManageModels));
        assert!(has_key(&rt, "model-manage-back"), "manage view has a back affordance");
        rt.try_click("model-manage-back").expect("back button present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::Model), "back returns to the picker");
        assert_eq!(rt.state.model_query.text, "deepseek", "search preserved across manage");
        rt.try_click("model-add-provider").expect("add-provider button present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::Integrations), "plus opens integrations");
        assert!(has_key(&rt, "integrations-search"), "integrations search stub present");
        rt.try_click("integrations-back").expect("integrations back present");
        rt.frame(0.1);
        assert!(matches!(rt.state.overlay, Overlay::Model), "integrations back returns");
    }
    #[test]
    fn install_plugin_dialog_focuses_its_package_field_on_open() {
        let mut app = App::default();
        app.overlay = Overlay::InstallPlugin { action: crate::dsh_state::PluginAction::Add };
        let rt = runtime_with(app);
        assert_eq!(rt.presented_focus_key(), Some("plugin-package"));
    }

    #[test]
    fn schedule_create_dialog_focuses_its_title_field_on_open() {
        let mut app = App::default();
        app.overlay = Overlay::CreateSchedule;
        let rt = runtime_with(app);
        assert_eq!(rt.presented_focus_key(), Some("schedule-title"));
    }

    #[test]
    fn sidebar_sessions_rove_with_up_and_down_arrows() {
        let mut app = App::default();
        app.saved.push(crate::model::Session::new("sess-a", "/work"));
        app.saved.push(crate::model::Session::new("sess-b", "/work"));
        let mut rt = runtime_with(app);
        rt.try_click("session-current").expect("current session row present");
        rt.frame(0.1);
        assert_eq!(rt.presented_focus_key(), Some("session-current"));
        press_key(&mut rt, rune::Key::Down);
        assert_eq!(rt.presented_focus_key(), Some("session-0"));
        press_key(&mut rt, rune::Key::Down);
        assert_eq!(rt.presented_focus_key(), Some("session-1"));
        press_key(&mut rt, rune::Key::Up);
        assert_eq!(rt.presented_focus_key(), Some("session-0"));
    }
}
