use super::*;

/// Recording backend seam (mirrors voice tests): captures dispatch
/// frames and answers the plan unary, then folds synthesize frames.
struct RecordingBackend {
    sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>,
}

impl crate::runtime::backend::Backend for RecordingBackend {
    fn dispatch(&self, id: u64, method: &str, params: Value) {
        self.sent
            .lock()
            .expect("recording lock")
            .push((id, method.to_string(), params));
    }

    fn respond(&self, _id: crate::runtime::RpcId, _result: Value) {}

    fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}

    fn shutdown(&self, _id: u64) {}
}

type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

fn app_with_recording_bridge() -> (App, SentFrames) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.session.id = "s1".to_string();
    (app, sent)
}

fn plan_fixture() -> Value {
    serde_json::json!({
        "seq": 42,
        "segments": [{ "start": 0, "end": 120 }, { "start": 120, "end": 300 }],
        "dispatchBelowMs": 15000,
        "sampleRate": 24000,
        "voice": "stella",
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
fn toggle_without_bridge_notifies_typed_and_touches_nothing() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App::default();
    app.session.id = "s1".to_string();
    app.draft = rune::TextEdit::new("keep me");
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    assert!(app.read_aloud.reading.is_none());
    assert_eq!(app.draft.text, "keep me");
    assert!(app.toast.is_some(), "typed unavailable notice shown");
}

#[test]
fn toggle_dispatches_plan_and_folds_to_first_segment() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    assert_eq!(sent_methods(&sent), ["readAloud/plan"]);
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({ "sessionId": "s1", "messageId": "m1" })
    );
    let plan_id = app.read_aloud_plan_request.expect("plan id");
    app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
        .expect("handled");
    assert_eq!(app.read_aloud_plan_request, None);
    assert!(app.reading_message("m1"));
    assert_eq!(app.read_aloud.next_segment, 0);
    let segment_id = app.read_aloud_segment_request.expect("segment dispatched");
    assert_eq!(
        sent_methods(&sent),
        ["readAloud/plan", "readAloud/synthesize"]
    );
    assert_eq!(
        sent.lock().expect("recording lock")[1].2,
        serde_json::json!({
            "sessionId": "s1", "messageId": "m1", "seq": 42, "voice": "stella",
            "start": 0, "end": 120,
        })
    );
    // One audio frame folds into the player queue without advancing.
    app.handle_response_host(
        segment_id,
        Ok(serde_json::json!({ "pcm": "AQD+/ywB" })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.read_aloud.next_segment, 0);
    assert!(app.read_aloud.audible);
    // Stream end advances and dispatches segment 1 (paced: queue drained
    // below the generous fixture threshold).
    app.handle_response_host(
        segment_id,
        Ok(serde_json::json!({ "streamEnded": true })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.read_aloud.next_segment, 1);
    let second_id = app.read_aloud_segment_request.expect("second segment");
    assert_ne!(second_id, segment_id);
    assert_eq!(
        sent.lock().expect("recording lock")[2].2,
        serde_json::json!({
            "sessionId": "s1", "messageId": "m1", "seq": 42, "voice": "stella",
            "start": 120, "end": 300,
        })
    );
}

#[test]
fn second_toggle_stops_and_cancels() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    let plan_id = app.read_aloud_plan_request.expect("plan id");
    app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
        .expect("handled");
    let segment_id = app.read_aloud_segment_request.expect("segment id");
    app.toggle_read_aloud("s1", "m1", &mut tx);
    assert!(!app.reading_message("m1"));
    assert_eq!(app.read_aloud_segment_request, None);
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("readAloud/cancel")
    );
    assert_eq!(
        sent.lock()
            .expect("recording lock")
            .last()
            .expect("cancel frame")
            .2,
        serde_json::json!({ "id": segment_id })
    );
}

#[test]
fn empty_plan_and_not_found_notify_without_playing() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, _sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    let plan_id = app.read_aloud_plan_request.expect("plan id");
    app.handle_response_host(
        plan_id,
        Ok(serde_json::json!({
            "seq": 1, "segments": [], "dispatchBelowMs": 15000,
            "sampleRate": 24000, "voice": "stella",
        })),
        &mut tx,
    )
    .expect("handled");
    assert!(app.read_aloud.reading.is_none());
    assert!(app.toast.is_some());
    // A fresh toggle refused by the host folds the typed notice.
    app.toggle_read_aloud("s1", "missing", &mut tx);
    let plan_id = app.read_aloud_plan_request.expect("second plan id");
    let error = crate::runtime::RpcError {
        code: None,
        message: "readAloud/message-not-found: no such message".to_string(),
        data: Some(
            serde_json::json!({ "remoteCode": "readAloud/message-not-found", "reason": "message-not-found" }),
        ),
    };
    app.handle_response_host(plan_id, Err(error), &mut tx)
        .expect("handled");
    assert!(app.read_aloud.reading.is_none());
    assert!(app.toast.is_some());
}

#[test]
fn passing_synthesis_failure_keeps_plan_for_resume() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, _sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    let plan_id = app.read_aloud_plan_request.expect("plan id");
    app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
        .expect("handled");
    let segment_id = app.read_aloud_segment_request.expect("segment id");
    let error = crate::runtime::RpcError {
        code: None,
        message: "readAloud/synthesis-failed: rate limited".to_string(),
        data: Some(serde_json::json!({
            "remoteCode": "readAloud/synthesis-failed",
            "reason": "rate limited",
            "code": "rate-limited",
        })),
    };
    app.handle_response_host(segment_id, Err(error), &mut tx)
        .expect("handled");
    assert!(app.read_aloud.reading.is_none());
    let kept = app
        .read_aloud
        .kept
        .as_ref()
        .expect("passing failure keeps the plan");
    assert_eq!(kept.0, "s1");
    assert_eq!(kept.1, "m1");
    assert_eq!(kept.3, 0, "resume restarts at the failed segment");
    // Toggling Listen again resumes without a new plan request.
    app.toggle_read_aloud("s1", "m1", &mut tx);
    assert!(app.reading_message("m1"));
    assert!(app.read_aloud_segment_request.is_some());
}

#[test]
fn segment_sign_in_required_shows_typed_toast() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, _sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    let plan_id = app.read_aloud_plan_request.expect("plan id");
    app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx).expect("handled");
    let segment_id = app.read_aloud_segment_request.expect("segment id");
    app.toast = None;
    let error = crate::runtime::RpcError {
        code: None,
        message: "readAloud/synthesis-failed: Cloud synthesis requires a DeepSeek account sign-in or a DeepSeek API key".to_string(),
        data: Some(serde_json::json!({
            "remoteCode": "readAloud/synthesis-failed",
            "reason": "Cloud synthesis requires a DeepSeek account sign-in or a DeepSeek API key",
            "code": "sign-in-required",
        })),
    };
    app.handle_response_host(segment_id, Err(error), &mut tx).expect("handled");
    let expected = crate::t!("notify.read_aloud.sign_in_required").to_string();
    assert_eq!(
        app.toast.as_ref().map(|(text, _)| text.as_str()),
        Some(expected.as_str())
    );
}

#[test]
fn foreign_response_ids_pass_through_untouched() {
    let mut app = App::default();
    let mut tx = Tx::default();
    let outcome =
        app.fold_read_aloud_response(999, Ok(serde_json::json!({ "pcm": "AQD+/ywB" })), &mut tx);
    assert!(outcome.is_err(), "unknown ids stay for later handlers");
}

fn seed_ready_status(app: &mut App) {
    app.read_aloud.fold_status(&serde_json::json!({
        "state": "ready",
        "synthesis": { "voices": ["stella", "tide"], "voice": "stella", "sampleRate": 24000 },
    }));
}

#[test]
fn configure_dispatches_and_applies_on_ok_fold() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    seed_ready_status(&mut app);
    let mut tx = Tx::default();
    // The saved voice is a no-op.
    app.configure_read_aloud_voice("stella", &mut tx);
    assert!(sent.lock().expect("recording lock").is_empty());
    app.configure_read_aloud_voice("tide", &mut tx);
    assert_eq!(sent_methods(&sent), ["readAloud/configure"]);
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({ "voice": "tide" })
    );
    let id = app.read_aloud.configure_request.expect("configure id");
    app.handle_response_host(id, Ok(serde_json::json!({})), &mut tx)
        .expect("handled");
    assert_eq!(app.read_aloud.current_voice(), "tide");
    assert!(!app.read_aloud.configure_failed);
    assert_eq!(app.read_aloud.configure_request, None);
}

#[test]
fn configure_refusal_keeps_voice_and_raises_unsaved_line() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, _sent) = app_with_recording_bridge();
    seed_ready_status(&mut app);
    let mut tx = Tx::default();
    app.configure_read_aloud_voice("tide", &mut tx);
    let id = app.read_aloud.configure_request.expect("configure id");
    let error = crate::runtime::RpcError {
        code: None,
        message: "readAloud/configure refused".to_string(),
        data: None,
    };
    app.handle_response_host(id, Err(error), &mut tx)
        .expect("handled");
    assert_eq!(app.read_aloud.current_voice(), "stella");
    assert!(app.read_aloud.configure_failed);
}

#[test]
fn sample_toggle_dispatches_folds_frames_and_stops_on_repress() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    seed_ready_status(&mut app);
    let mut tx = Tx::default();
    app.toggle_read_aloud_sample(&mut tx);
    assert_eq!(sent_methods(&sent), ["readAloud/sample"]);
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({ "voice": "stella", "language": "en" })
    );
    let sample_id = app.read_aloud.sample_request.expect("sample id");
    assert_eq!(app.read_aloud.sample, Some(("stella".to_string(), false)));
    app.handle_response_host(
        sample_id,
        Ok(serde_json::json!({ "pcm": "AQD+/ywB" })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.read_aloud.sample, Some(("stella".to_string(), true)));
    app.handle_response_host(
        sample_id,
        Ok(serde_json::json!({ "streamEnded": true })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.read_aloud.sample_request, None);
    assert!(app.read_aloud.sample_closing);
    // Re-press stops the audition; nothing is left to cancel.
    app.toggle_read_aloud_sample(&mut tx);
    assert_eq!(app.read_aloud.sample, None);
    assert!(!app.read_aloud.sample_closing);
}

#[test]
fn sample_replaces_reading_and_stop_cancels_the_stream() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    seed_ready_status(&mut app);
    let mut tx = Tx::default();
    app.toggle_read_aloud("s1", "m1", &mut tx);
    let plan_id = app.read_aloud_plan_request.expect("plan id");
    app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
        .expect("handled");
    assert!(app.reading_message("m1"));
    app.toggle_read_aloud_sample(&mut tx);
    assert!(!app.reading_message("m1"));
    assert_eq!(app.read_aloud.sample, Some(("stella".to_string(), false)));
    let sample_id = app.read_aloud.sample_request.expect("sample id");
    app.toggle_read_aloud_sample(&mut tx);
    assert_eq!(app.read_aloud.sample, None);
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("readAloud/cancel")
    );
    assert_eq!(
        sent.lock()
            .expect("recording lock")
            .last()
            .expect("cancel frame")
            .2,
        serde_json::json!({ "id": sample_id })
    );
}

#[test]
fn sample_failures_notify_credential_or_unavailable() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, _sent) = app_with_recording_bridge();
    seed_ready_status(&mut app);
    let mut tx = Tx::default();
    for (code, key) in [
        ("quota-exceeded", "notify.read_aloud.sample_credential"),
        ("rate-limited", "notify.read_aloud.sample_unavailable"),
    ] {
        app.toggle_read_aloud_sample(&mut tx);
        let sample_id = app.read_aloud.sample_request.expect("sample id");
        app.toast = None;
        let error = crate::runtime::RpcError {
            code: None,
            message: format!("readAloud/synthesis-failed: {code}"),
            data: Some(serde_json::json!({
                "remoteCode": "readAloud/synthesis-failed",
                "code": code,
            })),
        };
        app.handle_response_host(sample_id, Err(error), &mut tx)
            .expect("handled");
        assert_eq!(app.read_aloud.sample, None);
        assert_eq!(
            app.toast.as_ref().map(|(text, _)| text.as_str()),
            Some(crate::i18n::I18N.text(crate::i18n::Key::named(crate::i18n::KEYS, key))),
            "{code} maps to {key}"
        );
    }
}

#[test]
fn sample_gated_off_without_ready_status() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    seed_ready_status(&mut app);
    app.read_aloud
        .fold_status(&serde_json::json!({ "state": "sign-in-required" }));
    let mut tx = Tx::default();
    app.toggle_read_aloud_sample(&mut tx);
    assert_eq!(app.read_aloud.sample, None);
    assert!(
        sent.lock().expect("recording lock").is_empty(),
        "no sample dispatch while gated"
    );
    assert_eq!(
        app.toast.as_ref().map(|(text, _)| text.as_str()),
        Some(crate::t!("notify.read_aloud.sign_in_required"))
    );
}
