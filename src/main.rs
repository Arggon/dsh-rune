//! DSH Rune: a native DeepSeek Harness desktop client drawn with Rune.

#![forbid(unsafe_code)]

mod action_card;
mod app;
mod brand;
mod connectors;
mod diagnostics;
mod dsh_state;
mod entry;
mod export;
mod history;
mod hunk;
mod i18n;
mod keymap;
mod host_state;
mod market;
// No call site until the provider-form UI wires detection in a later wave.
#[allow(dead_code)]
mod model_detection;
mod model_picker;
mod notify;
mod model;
mod profile_config;
mod provider_templates;
mod remote_profile;
mod forge;
mod review;
mod settings_form;
mod session_state;
mod runtime;
mod terminal;
mod trajectory;
mod workspace_files;
mod theme;
mod ui;
mod update_client;
mod voice;

use rune::{AppSpec, CloseResponse, QuitResponse, Tx, Waker, WindowSpec};

use crate::app::App;

fn init() -> App {
    App::default()
}

/// The first-frame setup: install the waker and start the SDK runtime. Headless
/// snapshot runs never spawn a process.
fn setup(app: &mut App, waker: Waker) {
    crate::i18n::activate_saved(app.session_state.language.as_deref());
    app.wake = Some(waker.clone());
    app.image_cache = Some(std::sync::Arc::new(rune::ImageCache::new(waker.clone())));
    if !entry::is_headless_run() {
        entry::install_tray(waker);
    }
    if !entry::is_headless_run() {
        app.start_runtime();
        app.start_history();
        if let Some(url) = std::env::var_os("DSH_RUNE_BROWSER_URL") {
            app.open_browser_at(&url.to_string_lossy());
        }
        if let Some(link) = entry::launch_link() {
            app.open_deep_link(&link);
        }
        app.refresh_panels();
    }
}

fn poll(app: &mut App, time: f64, tx: &mut Tx) -> bool {
    if entry::take_tray_quit() {
        app.request_quit(tx);
        return true;
    }
    app.poll(time, tx)
}

fn confirm_quit(app: &mut App, _tx: &mut Tx) -> QuitResponse {
    if app.allow_quit {
        return QuitResponse::Quit;
    }
    if matches!(app.session.status, crate::model::RunStatus::Running) || app.awaiting_turn {
        app.overlay = crate::app::Overlay::ConfirmQuit;
        QuitResponse::Defer
    } else {
        QuitResponse::Quit
    }
}

fn close_to_tray(_app: &mut App, _tx: &mut Tx) -> CloseResponse {
    entry::hide_window();
    CloseResponse::Defer
}

fn main() {
    rune::set_app_id("ai.dsh.rune");
    notify::register_identity();
    let spec = AppSpec::<App> {
        min_size: Some((900.0, 600.0)),
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        scenes: entry::scenes(),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(entry::on_key),
        ..AppSpec::new("DSH Rune", (1280.0, 820.0), init, entry::view)
    };
    let window = WindowSpec::new("main", spec)
        .on_close_request(close_to_tray)
        .on_quit_request(confirm_quit)
        .on_created(entry::set_window);
    rune::run_windows(move |_| [window]);
}
