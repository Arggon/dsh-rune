use super::*;

struct RecordingBackend {
    sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, serde_json::Value)>>>,
}

impl crate::runtime::backend::Backend for RecordingBackend {
    fn dispatch(&self, id: u64, method: &str, params: serde_json::Value) {
        self.sent
            .lock()
            .expect("recording lock")
            .push((id, method.to_string(), params));
    }

    fn respond(&self, _id: crate::runtime::RpcId, _result: serde_json::Value) {}

    fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}

    fn shutdown(&self, _id: u64) {}
}

type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, serde_json::Value)>>>;

fn app_with_recording_bridge() -> (App, SentFrames) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    let app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    (app, sent)
}

fn catalog_fixture(phase: &str) -> serde_json::Value {
    serde_json::json!({
        "providers": [{
            "id": "sensevoice-local",
            "name": "SenseVoice Local",
            "location": "host-local",
            "languages": ["auto", "en"],
            "preparation": { "phase": phase },
        }],
        "selection": { "mode": "auto", "providerId": "sensevoice-local", "language": "auto" },
        "maxAudioBytes": 4194304,
        "maxDurationSeconds": 120,
    })
}

fn sent_methods(sent: &SentFrames) -> Vec<String> {
    sent.lock()
        .expect("recording lock")
        .iter()
        .map(|(_, method, _)| method.clone())
        .collect()
}

#[test]
fn catalog_without_bridge_dispatches_nothing() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.request_speech_catalog(&mut tx);
    assert_eq!(app.voice.speech_catalog_request, None);
    app.configure_speech(serde_json::json!({ "language": "en" }), &mut tx);
    assert_eq!(app.voice.speech_configure_request, None);
    app.cancel_speech_preparation(&mut tx);
    assert_eq!(app.voice.speech_cancel_request, None);
}

#[test]
fn catalog_configure_and_prepare_ack_fold_and_refetch() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.request_speech_catalog(&mut tx);
    let catalog_id = app.voice.speech_catalog_request.expect("catalog id");
    assert_eq!(sent_methods(&sent), ["speech/catalog"]);
    // The resolved provider is unprepared: folding the catalog must
    // dispatch the prepare trigger before any capture round.
    app.handle_response_host(catalog_id, Ok(catalog_fixture("unprepared")), &mut tx)
        .expect("handled");
    assert_eq!(app.voice.speech_catalog_request, None);
    assert!(app.voice.speech_catalog.is_some());
    let (prepare_id, provider_id) = app
        .voice
        .speech_prepare_request
        .clone()
        .expect("prepare dispatched");
    assert_eq!(provider_id, "sensevoice-local");
    assert_eq!(
        app.voice.preparing_provider.as_deref(),
        Some("sensevoice-local")
    );
    assert_eq!(sent_methods(&sent), ["speech/catalog", "speech/prepare"]);
    assert_eq!(
        sent.lock().expect("recording lock")[1].2,
        serde_json::json!({ "providerId": "sensevoice-local" })
    );
    // The prepare ack carries no roster: exactly one catalog refetch
    // follows, and a second fold never re-dispatches prepare.
    app.handle_response_host(prepare_id, Ok(serde_json::json!({})), &mut tx)
        .expect("handled");
    assert_eq!(app.voice.speech_prepare_request, None);
    assert!(app.voice.speech_catalog_request.is_some());
    let refetch_id = app.voice.speech_catalog_request.expect("refetch id");
    app.handle_response_host(refetch_id, Ok(catalog_fixture("downloading")), &mut tx)
        .expect("handled");
    assert_eq!(sent_methods(&sent).len(), 3, "no second prepare dispatch");
    assert_eq!(app.voice.preparing_provider, None);
    // Configure rides the same wire and folds into one catalog refetch.
    app.configure_speech(serde_json::json!({ "language": "en" }), &mut tx);
    let configure_id = app.voice.speech_configure_request.expect("configure id");
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("speech/configure")
    );
    app.handle_response_host(configure_id, Ok(serde_json::json!({})), &mut tx)
        .expect("handled");
    assert_eq!(app.voice.speech_configure_request, None);
    assert!(app.voice.speech_catalog_request.is_some());
}

#[test]
fn ready_provider_never_prepares_and_toggle_off_cancels() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.request_speech_catalog(&mut tx);
    let catalog_id = app.voice.speech_catalog_request.expect("catalog id");
    app.handle_response_host(catalog_id, Ok(catalog_fixture("ready")), &mut tx)
        .expect("handled");
    assert_eq!(app.voice.speech_prepare_request, None);
    assert_eq!(sent_methods(&sent), ["speech/catalog"]);
    // A triggered prepare cancelled by the mic toggle off: one
    // cancel-preparation dispatch, marker cleared, draft untouched.
    app.voice.preparing_provider = Some("sensevoice-local".to_string());
    app.voice.speech_prepare_request = Some((7, "sensevoice-local".to_string()));
    app.draft = rune::TextEdit::new("keep me");
    app.cancel_speech_preparation(&mut tx);
    assert_eq!(app.voice.preparing_provider, None);
    assert_eq!(app.voice.speech_prepare_request, None);
    let cancel_id = app.voice.speech_cancel_request.expect("cancel id");
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("speech/cancel-preparation")
    );
    assert_eq!(app.draft.text, "keep me");
    app.handle_response_host(cancel_id, Ok(serde_json::json!({})), &mut tx)
        .expect("handled");
    assert_eq!(app.voice.speech_cancel_request, None);
    assert!(app.voice.speech_catalog_request.is_some());
}

#[test]
fn denied_permission_blocks_capture_with_typed_error() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.voice.permission = MicPermission::Denied;
    app.toggle_mic(&mut tx);
    assert_eq!(
        app.voice.error,
        Some(crate::voice::RecordingError::Permission)
    );
    assert!(!app.voice.recording);
    assert!(app.voice.finished.is_none());
}

#[test]
fn recording_finishes_to_wav_and_transcribe_without_bridge_refuses_typed() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.voice.stream = rune_media::AudioInputStream::open_synthetic(
        rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
    )
    .map(|(stream, feeder)| {
        feeder.push_sine(220.0, 0.4, 8000);
        stream
    })
    .ok();
    app.voice.capture = crate::voice::VoiceCapture {
        samples: Vec::new(),
        source_rate: crate::voice::SAMPLE_RATE,
    };
    app.voice.recording = true;
    assert!(app.voice.recording);
    app.finish_recording(&mut tx);
    assert!(!app.voice.recording);
    let finished = app.voice.finished.clone().expect("wav");
    let _ = &finished;
    assert_eq!(&finished.wav[0..4], b"RIFF");
    assert!(finished.wav.len() > 44);
    app.transcribe_finished(&mut tx);
    assert_eq!(
        app.voice.error,
        Some(crate::voice::RecordingError::Unavailable)
    );
    assert!(
        app.draft.text.is_empty(),
        "transcript refusal must not touch the draft"
    );
}

#[test]
fn mic_selection_resolves_unknown_and_empty_to_system_default() {
    let mut app = App::default();
    app.voice.mic_devices = vec![
        rune_media::AudioInputDevice::new("mic-a", "Mic A", true, 1, 48_000),
        rune_media::AudioInputDevice::new("mic-b", "Mic B", false, 1, 48_000),
    ];
    // No stored selection: the system default carries no device id.
    assert_eq!(app.selected_mic_device_id(), None);
    app.session_state.mic_device_id = Some("mic-b".to_string());
    assert_eq!(app.selected_mic_device_id().as_deref(), Some("mic-b"));
    // An unknown stored id (unplugged) falls back, never an error.
    app.session_state.mic_device_id = Some("mic-gone".to_string());
    assert_eq!(app.selected_mic_device_id(), None);
}

#[test]
fn mic_selection_persists_and_restarts_preview_headless() {
    let (mut app, _sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    // The preview lifecycle is exercised against the synthetic
    // stream only; the resolution logic is pinned by the pure
    // helper tests in `voice::tests`.
    app.voice.mic_devices = vec![rune_media::AudioInputDevice::new(
        "mic-usb",
        "USB Microphone",
        true,
        1,
        48_000,
    )];
    app.overlay = crate::app::Overlay::VoiceSetup;
    app.select_mic_device("mic-usb", &mut tx);
    assert_eq!(app.session_state.mic_device_id.as_deref(), Some("mic-usb"));
    assert_eq!(app.selected_mic_device_id().as_deref(), Some("mic-usb"));
    // Open the synthetic preview directly through the poll sync:
    // a stale/foreign preview device restarts on the selection.
    let (stream, feeder) = rune_media::AudioInputStream::open_synthetic(
        rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
    )
    .expect("synthetic");
    feeder.push_sine(220.0, 0.4, 8000);
    app.voice.preview_stream = Some(stream);
    app.voice.preview_device_id = "foreign".to_string();
    assert!(app.sync_mic_preview(&mut tx));
    // The restart opened the preview on the selected device (or
    // failed typed on a host with no such device); either way the
    // foreign device marker is gone.
    assert_ne!(app.voice.preview_device_id, "foreign");
    // Closing the dialog stops the preview via the poll sync.
    app.overlay = crate::app::Overlay::None;
    assert!(app.sync_mic_preview(&mut tx));
    assert!(app.voice.preview_stream.is_none());
    assert_eq!(app.voice.preview_level, 0.0);
}

#[test]
fn capture_sync_folds_synthetic_rms_and_drains_samples() {
    // The synthetic feeder at amplitude 0.4 reads back an RMS near
    // 0.28 (≈ -11 dBFS), which the Web dB scale maps to 7 lit bars.
    let mut app = App::default();
    let mut tx = Tx::default();
    let (stream, feeder) = rune_media::AudioInputStream::open_synthetic(
        rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
    )
    .expect("synthetic");
    feeder.push_sine(220.0, 0.4, crate::voice::SAMPLE_RATE as usize / 2);
    app.voice.stream = Some(stream);
    app.voice.capture = crate::voice::VoiceCapture {
        samples: Vec::new(),
        source_rate: crate::voice::SAMPLE_RATE,
    };
    app.voice.recording = true;
    assert!(app.sync_capture_level(), "first fold reads the live RMS");
    assert!(
        app.voice.capture_level > 0.2,
        "capture level {} must reflect the synthetic feed",
        app.voice.capture_level
    );
    assert_eq!(
        crate::voice::level_bars(app.voice.capture_level),
        7,
        "≈ -11 dBFS lights seven of eight segments"
    );
    assert!(
        !app.voice.capture.samples.is_empty(),
        "the same tick drains samples into the capture"
    );
    // The preview fold is untouched: capture and preview levels
    // never share a field.
    assert_eq!(app.voice.preview_level, 0.0);
    // A steady feed reports no further change (threshold gate).
    assert!(!app.sync_capture_level());
    // Finishing resets the level so no lit meter survives.
    app.finish_recording(&mut tx);
    assert!(!app.voice.recording);
    assert_eq!(app.voice.capture_level, 0.0);
    assert!(
        !app.sync_capture_level(),
        "no sync without an active capture"
    );
}

#[test]
fn capture_sync_is_inert_without_recording_or_stream() {
    let mut app = App::default();
    app.voice.recording = false;
    app.voice.capture_level = 0.5;
    assert!(!app.sync_capture_level());
    assert_eq!(app.voice.capture_level, 0.5, "idle ticks never fold");
    // Recording flag without a stream: level resets silently.
    app.voice.recording = true;
    assert!(!app.sync_capture_level());
    assert_eq!(app.voice.capture_level, 0.0);
}

#[test]
fn capture_waveform_push_shifts_and_height_edges() {
    // Pure history helpers (Web Waveform.tsx): shift-left push with
    // the newest sample last, and the 1 + min(1, level*5) * 17 height
    // mapping (silent baseline 1, full 18 at RMS 0.2, clamped).
    let mut history = [0.0; crate::voice::CAPTURE_WAVEFORM_BARS];
    crate::voice::push_capture_level(&mut history, 0.1);
    crate::voice::push_capture_level(&mut history, 0.2);
    assert_eq!(
        history[crate::voice::CAPTURE_WAVEFORM_BARS - 2],
        0.1,
        "oldest first"
    );
    assert_eq!(
        history[crate::voice::CAPTURE_WAVEFORM_BARS - 1],
        0.2,
        "newest last"
    );
    assert_eq!(history[0], 0.0, "untouched head stays silent");
    for _ in 0..crate::voice::CAPTURE_WAVEFORM_BARS {
        crate::voice::push_capture_level(&mut history, 0.3);
    }
    assert!(
        history.iter().all(|level| *level == 0.3),
        "history saturates"
    );
    assert_eq!(crate::voice::CAPTURE_WAVEFORM_BARS, 80);
    assert_eq!(
        crate::voice::capture_waveform_half_height(0.0),
        1.0,
        "silent baseline"
    );
    assert_eq!(
        crate::voice::capture_waveform_half_height(0.1),
        9.5,
        "RMS 0.1 is half"
    );
    assert_eq!(
        crate::voice::capture_waveform_half_height(0.2),
        18.0,
        "RMS 0.2 is full"
    );
    assert_eq!(
        crate::voice::capture_waveform_half_height(1.0),
        18.0,
        "over-range clamps"
    );
    assert_eq!(
        crate::voice::capture_waveform_half_height(-0.5),
        1.0,
        "negative clamps"
    );
    assert_eq!(
        crate::voice::capture_waveform_half_height(f32::NAN),
        1.0,
        "NaN reads as the baseline, never a full bar"
    );
}

#[test]
fn capture_waveform_samples_every_50ms_and_resets_on_start() {
    let mut app = App::default();
    let mut tx = Tx::default();
    let (stream, feeder) = rune_media::AudioInputStream::open_synthetic(
        rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
    )
    .expect("synthetic");
    feeder.push_sine(220.0, 0.4, crate::voice::SAMPLE_RATE as usize / 2);
    app.voice.stream = Some(stream);
    app.voice.capture = crate::voice::VoiceCapture {
        samples: Vec::new(),
        source_rate: crate::voice::SAMPLE_RATE,
    };
    app.voice.recording = true;
    // First tick of a capture always samples (no prior timestamp).
    app.now = 10.0;
    assert!(app.sync_capture_level());
    let newest = app.voice.capture_waveform[crate::voice::CAPTURE_WAVEFORM_BARS - 1];
    assert!(
        newest > 0.2,
        "waveform {newest} reflects the synthetic feed"
    );
    // A tick inside the 50 ms gate folds the level but does not sample.
    app.now = 10.02;
    let steady = app.sync_capture_level();
    assert!(!steady, "inside the gate a steady level reports no change");
    assert_eq!(
        app.voice.capture_waveform[crate::voice::CAPTURE_WAVEFORM_BARS - 1],
        newest,
        "history only advances on the 50 ms tick"
    );
    // Past the gate the history shifts left and the new sample lands last.
    app.now = 10.06;
    assert!(app.sync_capture_level(), "the 50 ms tick samples");
    assert_eq!(
        app.voice.capture_waveform[crate::voice::CAPTURE_WAVEFORM_BARS - 2],
        newest,
        "previous sample shifted one slot older"
    );
    // A fresh capture starts from an all-zero trace.
    app.finish_recording(&mut tx);
    assert!(!app.voice.recording);
    app.toggle_mic(&mut tx);
    assert!(app.voice.recording, "toggle from idle starts a capture");
    assert!(
        app.voice.capture_waveform.iter().all(|level| *level == 0.0),
        "capture start resets the waveform to silence"
    );
    assert_eq!(app.voice.capture_waveform_at, None);
    // History never advances while idle, whatever the folded level.
    app.voice.capture_level = 0.5;
    app.voice.recording = false;
    assert!(!app.sync_capture_level());
    assert!(
        app.voice.capture_waveform.iter().all(|level| *level == 0.0),
        "idle ticks never sample"
    );
}

#[test]
fn preview_and_capture_syncs_never_both_live() {
    // Opening the setup dialog never runs while recording in the UI
    // (modal blocks the composer), but the state invariant holds
    // regardless: each sync folds only its own stream's level.
    let mut app = App::default();
    let mut tx = Tx::default();
    let (capture, feeder) = rune_media::AudioInputStream::open_synthetic(
        rune_media::AudioInputConfig::new(crate::voice::SAMPLE_RATE, 1),
    )
    .expect("synthetic");
    feeder.push_sine(220.0, 0.4, 8000);
    app.voice.stream = Some(capture);
    app.voice.capture = crate::voice::VoiceCapture {
        samples: Vec::new(),
        source_rate: crate::voice::SAMPLE_RATE,
    };
    app.voice.recording = true;
    assert!(app.sync_capture_level());
    let capture_level = app.voice.capture_level;
    assert!(capture_level > 0.2);
    assert_eq!(
        app.voice.preview_level, 0.0,
        "preview untouched by capture sync"
    );
    // Preview sync with the dialog closed only stops a preview; it
    // must never overwrite the capture level.
    assert!(!app.sync_mic_preview(&mut tx));
    assert_eq!(app.voice.capture_level, capture_level);
    assert_eq!(app.voice.preview_level, 0.0);
}
