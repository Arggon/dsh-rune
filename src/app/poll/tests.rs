use super::*;
use std::sync::mpsc;

fn preview_app(selected: &str) -> (App, mpsc::Sender<InspectorEvent>) {
    let mut app = App::default();
    let (tx, rx) = mpsc::channel();
    app.inspector_tx = Some(tx.clone());
    app.inspector_rx = Some(rx);
    app.selected_file = Some(selected.to_string());
    let mut poll_tx = Tx::default();
    app.poll(0.0, &mut poll_tx);
    (app, tx)
}

fn preview_event(relative: &str, text: &str) -> InspectorEvent {
    InspectorEvent::Preview {
        relative: relative.to_string(),
        result: Ok((
            crate::workspace_files::Preview {
                text: text.to_string(),
                bytes: text.len() as u64,
                truncated: false,
            },
            None,
        )),
    }
}

fn preview_error_event(relative: &str, message: &str) -> InspectorEvent {
    InspectorEvent::Preview {
        relative: relative.to_string(),
        result: Err(message.to_string()),
    }
}

#[test]
fn preview_completion_marks_view_changed_and_lands_preview() {
    let (mut app, tx) = preview_app("notes.txt");
    tx.send(preview_event("notes.txt", "hello preview"))
        .expect("send preview");
    let mut tx = Tx::default();
    assert!(
        app.poll(0.1, &mut tx),
        "preview arrival must report a view change"
    );
    let preview = app.file_preview.expect("preview landed");
    assert_eq!(preview.relative, "notes.txt");
    assert_eq!(preview.text, "hello preview");
}

#[test]
fn stale_preview_is_dropped_without_resurrecting_the_previous_file() {
    let (mut app, tx) = preview_app("newer.txt");
    tx.send(preview_event("older.txt", "stale text"))
        .expect("send preview");
    let mut tx = Tx::default();
    assert!(
        app.poll(0.1, &mut tx),
        "dropping a stale preview still repaints"
    );
    assert!(app.file_preview.is_none(), "stale preview must not land");
    assert_eq!(app.selected_file.as_deref(), Some("newer.txt"));
}

fn image_event(relative: &str, bytes: Vec<u8>) -> InspectorEvent {
    InspectorEvent::Preview {
        relative: relative.to_string(),
        result: Ok((
            crate::workspace_files::Preview {
                text: String::new(),
                bytes: bytes.len() as u64,
                truncated: false,
            },
            Some(std::sync::Arc::from(bytes.into_boxed_slice())),
        )),
    }
}

fn image_cache() -> std::sync::Arc<rune::ImageCache> {
    std::sync::Arc::new(rune::ImageCache::new(std::sync::Arc::new(|| {})))
}

#[test]
fn image_preview_completion_marks_view_changed_and_lands_image_bytes() {
    let (mut app, tx) = preview_app("docs/action-card.png");
    app.image_cache = Some(image_cache());
    let bytes = std::fs::read("docs/action-card.png").expect("fixture png");
    let expected = bytes.clone();
    tx.send(image_event("docs/action-card.png", bytes))
        .expect("send image preview");
    let mut poll_tx = Tx::default();
    assert!(
        app.poll(0.1, &mut poll_tx),
        "image preview arrival must report a view change"
    );
    assert_eq!(app.file_image.as_deref(), Some(expected.as_slice()));
    assert!(app.file_preview.is_some(), "preview record landed");
    let handle = app
        .file_image_handle
        .clone()
        .expect("decode handle kept in state");
    let reported_at_landing = app.file_image_ready_seen;
    assert!(handle.wait().is_ok(), "fixture png decodes");
    if !reported_at_landing {
        let mut poll_tx = Tx::default();
        assert!(
            app.poll(0.2, &mut poll_tx),
            "decode completion must report a view change without a new preview event"
        );
    }
    assert!(app.file_image_ready_seen);
    let mut poll_tx = Tx::default();
    assert!(
        !app.poll(0.3, &mut poll_tx),
        "ready transition is reported once, not on every poll"
    );
}

#[test]
fn stale_image_preview_is_dropped_without_resurrecting_the_previous_file() {
    let (mut app, tx) = preview_app("newer.png");
    app.image_cache = Some(image_cache());
    let bytes = std::fs::read("docs/action-card.png").expect("fixture png");
    tx.send(image_event("older.png", bytes))
        .expect("send stale image preview");
    let mut poll_tx = Tx::default();
    assert!(
        app.poll(0.1, &mut poll_tx),
        "dropping a stale image preview still repaints"
    );
    assert!(app.file_image.is_none(), "stale image bytes must not land");
    assert!(
        app.file_image_handle.is_none(),
        "stale decode handle must not be kept"
    );
    assert!(app.file_preview.is_none());
    assert_eq!(app.selected_file.as_deref(), Some("newer.png"));
}

#[test]
fn corrupt_image_preview_lands_bytes_and_reports_decode_failure() {
    let (mut app, tx) = preview_app("broken.png");
    app.image_cache = Some(image_cache());
    tx.send(image_event("broken.png", b"not a png".to_vec()))
        .expect("send corrupt image preview");
    let mut poll_tx = Tx::default();
    assert!(
        app.poll(0.1, &mut poll_tx),
        "corrupt image arrival must report a view change"
    );
    assert_eq!(app.file_image.as_deref(), Some(b"not a png".as_slice()));
    let handle = app
        .file_image_handle
        .clone()
        .expect("decode handle kept in state");
    let reported_at_landing = app.file_image_ready_seen;
    assert!(handle.wait().is_err(), "corrupt bytes fail to decode");
    assert!(handle.error().is_some());
    if !reported_at_landing {
        let mut poll_tx = Tx::default();
        assert!(
            app.poll(0.2, &mut poll_tx),
            "decode failure must report a view change"
        );
    }
    assert!(app.file_image_ready_seen);
}

#[test]
fn preview_failure_marks_view_changed() {
    let (mut app, tx) = preview_app("broken.txt");
    tx.send(preview_error_event("broken.txt", "binary file"))
        .expect("send failure");
    let mut tx = Tx::default();
    assert!(
        app.poll(0.1, &mut tx),
        "preview failure must report a view change"
    );
    assert!(app.file_preview.is_none());
    assert_eq!(
        app.toast.as_ref().map(|(message, _)| message.as_str()),
        Some("binary file"),
        "failure still surfaces as a toast"
    );
    let error = app
        .file_preview_error
        .expect("failure lands as a persistent preview error");
    assert_eq!(error.relative, "broken.txt");
    assert_eq!(error.message, "binary file");
}

#[test]
fn stale_preview_error_is_dropped_without_setting_persistent_error() {
    let (mut app, tx) = preview_app("newer.txt");
    tx.send(preview_error_event("older.txt", "binary file"))
        .expect("send stale failure");
    let mut tx = Tx::default();
    assert!(
        app.poll(0.1, &mut tx),
        "dropping a stale failure still repaints via the toast"
    );
    assert!(
        app.file_preview_error.is_none(),
        "stale failure must not land as the selected file's error"
    );
    assert!(app.file_preview.is_none());
    assert_eq!(app.selected_file.as_deref(), Some("newer.txt"));
}

fn stop_watchdog_app() -> App {
    let mut app = App::default();
    app.session.id = "session-stop-watchdog".to_string();
    app.session.status = RunStatus::Running;
    app.session.turns.push(crate::model::session::Turn {
        index: 1,
        status: crate::model::session::TurnStatus::Running,
        ..Default::default()
    });
    app.awaiting_turn = true;
    app.prompt_request = Some(7);
    app.stop_request = Some(9);
    app.stop_since = 100.0;
    app.stop_until = Some(110.0);
    app
}

#[test]
fn stop_watchdog_settles_locally_after_the_deadline() {
    let mut app = stop_watchdog_app();
    let mut tx = Tx::default();
    assert!(
        !app.poll(109.0, &mut tx),
        "before the deadline the cancel still owns settlement"
    );
    assert_eq!(app.session.status, RunStatus::Running);
    assert!(app.stop_request.is_some());
    let mut tx = Tx::default();
    assert!(
        app.poll(111.0, &mut tx),
        "past the deadline the pending cancel settles locally"
    );
    assert_eq!(app.session.status, RunStatus::Idle);
    assert!(app.stop_request.is_none());
    assert!(!app.awaiting_turn);
    assert!(app.prompt_request.is_none());
    assert!(!app.session.turns[0].is_running());
}

#[test]
fn stop_watchdog_rearms_its_wake_while_the_cancel_is_pending() {
    let mut app = stop_watchdog_app();
    let mut tx = Tx::at(105.0);
    app.poll(105.0, &mut tx);
    assert_eq!(
        tx.requested().next_wake(),
        Some(std::time::Duration::from_secs_f64(
            super::super::prompt::STOP_WATCHDOG_SECS - 5.0
        )),
        "a poll before the deadline re-arms a wake at it, so a resting window still runs the watchdog"
    );
}

#[test]
fn stop_ack_without_turn_end_still_settles_at_the_watchdog_deadline() {
    let mut app = stop_watchdog_app();
    let mut tx = Tx::default();
    assert!(app.handle_session_response(9, Ok(serde_json::json!({"accepted": true})), &mut tx));
    assert_eq!(app.session.status, RunStatus::Running, "ack alone does not settle the turn");
    let mut tx = Tx::default();
    assert!(
        app.poll(111.0, &mut tx),
        "past the deadline the acked cancel settles locally"
    );
    assert_eq!(app.session.status, RunStatus::Idle);
    assert!(!app.awaiting_turn);
    assert!(!app.session.turns[0].is_running());
}

#[test]
fn stop_ack_then_turn_end_settles_once_and_clears_the_deadline() {
    let mut app = stop_watchdog_app();
    let mut tx = Tx::default();
    assert!(app.handle_session_response(9, Ok(serde_json::json!({"accepted": true})), &mut tx));
    assert!(app.handle_bridge(
        crate::runtime::Event::Session {
            session_id: "session-stop-watchdog".into(),
            event: serde_json::json!({"type": "turn/end", "seq": 2, "time": 105_000,
                "data": {"turn": 1, "reason": {"kind": "aborted", "reason": {"kind": "user"}}}}),
        },
        &mut tx,
    ));
    assert_eq!(app.session.status, RunStatus::Idle);
    let mut tx = Tx::default();
    assert!(
        !app.poll(111.0, &mut tx),
        "no second settle after turn/end already landed"
    );
    assert_eq!(app.session.status, RunStatus::Idle);
}

#[test]
fn connector_auth_syncs_phase_and_url_from_live_row() {
    let mut app = App {
        connector_auth: Some(ConnectorAuth {
            server: "oauth-stub".to_string(),
            attempt: "attempt-1".to_string(),
            phase: "starting".to_string(),
            url: None,
            error: None,
        }),
        sdk_connectors: None,
        ..Default::default()
    };
    app.sdk_connectors = Some(vec![crate::host_state::SdkConnector {
        name: "oauth-stub".to_string(),
        configured: true,
        state: "waiting-authorization".to_string(),
        detail: None,
        authorization: Some("waiting-browser".to_string()),
        url: Some("http://127.0.0.1:18765/authorize?state=x".to_string()),
    }]);
    assert!(app.sync_connector_auth_from_live());
    let auth = app.connector_auth.as_ref().expect("dialog state kept");
    assert_eq!(auth.phase, "waiting-browser");
    assert_eq!(
        auth.url.as_deref(),
        Some("http://127.0.0.1:18765/authorize?state=x")
    );
    assert!(
        !app.sync_connector_auth_from_live(),
        "unchanged live row does not repaint again"
    );
}

#[test]
fn successful_preview_clears_a_seeded_error_for_the_same_file() {
    let (mut app, tx) = preview_app("notes.txt");
    app.file_preview_error = Some(FilePreviewError {
        relative: "notes.txt".to_string(),
        message: "binary file".to_string(),
    });
    tx.send(preview_event("notes.txt", "hello preview"))
        .expect("send preview");
    let mut tx = Tx::default();
    assert!(
        app.poll(0.1, &mut tx),
        "preview arrival must report a view change"
    );
    assert!(
        app.file_preview_error.is_none(),
        "successful preview clears the seeded error"
    );
    assert!(app.file_preview.is_some(), "preview landed");
}
