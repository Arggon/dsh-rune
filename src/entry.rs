//! Application entry points shared by the window host and headless tooling.

use crate::app::App;

#[cfg(test)]
use crate::app::{Overlay, View};

pub(crate) mod keyboard;
mod scenes;
mod scenes_core_b;
mod scenes_extra;
mod scenes_extra_b;
mod scenes_phase_e;

pub use keyboard::on_key;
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
    crate::ui::shell::view(
        app,
        &theme,
        width,
        show_sidebar,
        cx.env().scale,
        cx.is_reduced_motion(),
    )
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

#[cfg(test)]
mod tests;
