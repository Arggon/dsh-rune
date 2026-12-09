//! Application entry points shared by the window host and headless tooling.

use crate::app::{App, Overlay, View};

mod scenes;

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
    if matches!(event.key, rune::Key::Escape)
        && app.inspector_open
        && matches!(app.overlay, Overlay::None)
    {
        app.inspector_open = false;
        tx.focus("inspector-toggle", true);
        return true;
    }
    if event.is_command('n') {
        app.new_session();
        tx.instant();
        true
    } else if event.is_command('q') {
        app.request_quit(tx);
        true
    } else if event.is_command('b') {
        app.sidebar_open = !app.sidebar_open;
        true
    } else if event.is_command(',') {
        app.open_settings(crate::app::SettingsTab::General);
        true
    } else if event.is_command('i') {
        app.toggle_inspector();
        true
    } else if event.is_command('k') {
        app.open_attach_chooser();
        true
    } else if event.is_command('s') {
        if matches!(app.overlay, Overlay::FileEditor) {
            app.save_file_editor(tx);
            true
        } else {
            false
        }
    } else if event.is_command('f') {
        tx.focus("session-search", true);
        true
    } else if let Some(letter) = command_shift_letter(event) {
        match letter {
            't' => app.session_tab = crate::app::SessionTab::Activity,
            's' => app.session_tab = crate::app::SessionTab::Activity,
            'c' => app.session_tab = crate::app::SessionTab::Chat,
            'f' => {
                app.open_settings(crate::app::SettingsTab::Config);
                app.request_settings();
            }
            'a' => {
                app.open_settings(crate::app::SettingsTab::Account);
                app.request_account();
            }
            'i' => app.toggle_inspector(),
            'k' => app.fork_session(tx),
            'l' => {
                app.open_extensions(crate::app::ExtensionsTab::Skills);
            }
            'u' => {
                app.open_extensions(crate::app::ExtensionsTab::Installed);
                app.check_plugin_updates();
            }
            'x' => {
                app.inspector_open = true;
                app.set_inspector_tab(crate::app::InspectorTab::Terminal);
            }
            _ => return false,
        }
        true
    } else if let Some(digit) = command_digit(event) {
        match digit {
            '1' => app.view = View::Session,
            '2' => app.view = View::Workspaces,
            '3' => app.view = View::Automation,
            '4' => app.open_extensions(crate::app::ExtensionsTab::Installed),
            '6' => {
                app.open_extensions(crate::app::ExtensionsTab::Discover);
            }
            '5' => app.view = View::Review,
            _ => return false,
        }
        true
    } else {
        false
    }
}

/// Match Ctrl+Shift+letter through either the command key or its text form.
fn command_shift_letter(event: &rune::KeyEvent) -> Option<char> {
    if !event.mods.cmd || !event.mods.shift {
        return None;
    }
    let letter = match &event.key {
        rune::Key::Command(letter) => *letter,
        rune::Key::Text(text) if text.len() == 1 => text.chars().next()?,
        _ => return None,
    };
    letter
        .is_ascii_alphabetic()
        .then(|| letter.to_ascii_lowercase())
}

/// Match Ctrl+1..5 whether the platform reports a command key or its text.
fn command_digit(event: &rune::KeyEvent) -> Option<char> {
    if !event.mods.cmd {
        return None;
    }
    match &event.key {
        rune::Key::Command(digit) if digit.is_ascii_digit() => Some(*digit),
        rune::Key::Text(text) if text.len() == 1 => {
            let digit = text.chars().next()?;
            digit.is_ascii_digit().then_some(digit)
        }
        _ => None,
    }
}
