//! Application entry points shared by the window host and headless tooling.

use crate::app::{App, Overlay, View};

mod scenes;
mod scenes_extra;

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
            rune::TrayItem::action("show", "Show window"),
            rune::TrayItem::action("hide", "Hide to tray"),
            rune::TrayItem::action("new-window", "New window"),
            rune::TrayItem::action("quit", "Quit"),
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
        "settings-config" => {
            app.open_settings(crate::app::SettingsTab::Config);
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
}
