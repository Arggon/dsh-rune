//! Phase E scene fixtures: diagnostics, microphone, and update states.

use crate::app::{Overlay, RuntimePhase};
use crate::model::fixtures;

use super::scenes::Scene;

/// Phase E fixture scenes.
pub static SCENES: &[Scene] = &[
    ("diagnostics", |app| {
        app.session = fixtures::chat();
        app.settings_tab = crate::app::SettingsTab::Runtime;
        app.phase = RuntimePhase::Failed {
            message: "runtime exited: token=SCENESECRETVALUE".into(),
        };
        app.stderr_tail = "host ready\ntoken=STDERRSCENESECRET\nerror: connection refused".into();
        app.overlay = Overlay::Settings;
    }),
    ("mic-denied", |app| {
        app.session = fixtures::chat();
        app.voice.permission = rune_media::MicPermission::Denied;
        app.voice.error = Some(crate::voice::RecordingError::Permission);
        app.phase = RuntimePhase::Idle;
    }),
    ("settings-runtime-update", |app| {
        app.session = fixtures::chat();
        app.settings_tab = crate::app::SettingsTab::Runtime;
        app.update_client.origin = "https://updates.example.invalid".into();
        app.update_client.state = crate::update_client::UpdateState::Available {
            version: "0.3.0".into(),
            size: 12_345_678,
        };
        app.overlay = Overlay::Settings;
        app.phase = RuntimePhase::Ready;
    }),
];
