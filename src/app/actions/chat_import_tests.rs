use super::*;
use crate::app::{Overlay, RuntimePhase};
use serde_json::json;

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
    let app = App {
        phase: RuntimePhase::Ready,
        bridge: Some(bridge),
        ..Default::default()
    };
    (app, sent)
}

#[test]
fn parses_chat_import_limits_fixture() {
    let limits =
        parse_chat_import_limits(&json!({ "maxUploadBytes": 524288000 })).expect("limits fixture");
    assert_eq!(limits.max_upload_bytes, 524_288_000);
    assert_eq!(parse_chat_import_limits(&json!({})), None);
    assert_eq!(
        parse_chat_import_limits(&json!({ "maxUploadBytes": "big" })),
        None
    );
}

#[test]
fn chat_import_limits_shim_sends_generated_method() {
    let (mut app, sent) = app_with_recording_bridge();
    request_chat_import_limits(&mut app);
    let frames = sent.lock().expect("recording lock").clone();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].1, "deepseekChatImport/limits");
    assert_eq!(frames[0].2, json!({}));
    assert!(app.chat_import.limits_request.is_some());
}

#[test]
fn folds_chat_import_limits_response_and_ignores_strays() {
    let (mut app, _sent) = app_with_recording_bridge();
    request_chat_import_limits(&mut app);
    let id = app.chat_import.limits_request.expect("limits request id");
    let mut tx = rune::Tx::default();
    fold_chat_import_limits_response(&mut app, id, Ok(json!({ "maxUploadBytes": 1024 })), &mut tx)
        .expect("limits fold");
    assert_eq!(app.chat_import.limits.max_upload_bytes, 1024);
    assert_eq!(app.chat_import.limits_request, None);

    let stray = fold_chat_import_limits_response(
        &mut app,
        999,
        Err(crate::runtime::RpcError::local("boom")),
        &mut tx,
    );
    assert!(stray.is_err(), "stray id passes through untouched");
}

#[test]
fn stage_refuses_oversize_archive_before_read() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App::default();
    app.chat_import.limits = DeepseekChatImportLimits {
        max_upload_bytes: 4,
    };
    let dir = std::env::temp_dir().join(format!("dsh-rune-chat-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("deepseek_data-2024.zip");
    std::fs::write(&path, b"12345").expect("archive fixture");
    let mut tx = rune::Tx::default();
    stage_chat_import_path(&mut app, &path, &mut tx);
    assert_eq!(app.chat_import.path, None, "oversize archive is not staged");
    assert_eq!(app.chat_import.size, None);
    let error = app.chat_import.error.as_deref().expect("too-large error");
    assert!(error.contains("5"), "error names the size: {error}");
    assert!(error.contains("4"), "error names the limit: {error}");

    std::fs::write(&path, b"1234").expect("archive fixture");
    stage_chat_import_path(&mut app, &path, &mut tx);
    assert_eq!(app.chat_import.path.as_deref(), Some(path.as_path()));
    assert_eq!(app.chat_import.size, Some(4));
    assert!(app.chat_import.error.is_none());
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    crate::i18n::set_locale("");
}

#[test]
fn workspace_resolution_prefers_current_session_then_default() {
    let mut app = App::default();
    app.session.id = "s-current".into();
    app.workspaces = vec![
        crate::dsh_state::Workspace {
            id: "ws-other".into(),
            title: "Other".into(),
            path: "/work/other".into(),
            session_ids: vec!["s-other".into()],
            is_default: true,
        },
        crate::dsh_state::Workspace {
            id: "ws-current".into(),
            title: "Current".into(),
            path: "/work/current".into(),
            session_ids: vec!["s-current".into()],
            is_default: false,
        },
    ];
    assert_eq!(
        chat_import_workspace_id(&app).as_deref(),
        Some("ws-current")
    );
    app.session.id = "s-unknown".into();
    assert_eq!(chat_import_workspace_id(&app).as_deref(), Some("ws-other"));
    app.workspaces.clear();
    assert_eq!(chat_import_workspace_id(&app), None);
}

#[test]
fn poll_chat_import_success_notifies_and_clears_state() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App {
        overlay: Overlay::AttachChooser,
        ..Default::default()
    };
    let (tx_channel, rx) = std::sync::mpsc::channel();
    app.chat_import.rx = Some(rx);
    app.chat_import.busy = true;
    app.chat_import.path = Some(std::path::PathBuf::from("/tmp/deepseek_data.zip"));
    app.chat_import.progress = Some(ChatImportProgress::Importing { done: 2, total: 2 });
    tx_channel
        .send(Ok(json!({
            "workspaceId": "ws-1",
            "workspacePath": "/work/ws-1",
            "sessionIds": ["s1", "s2"],
            "conversationCount": 2,
            "omittedByLimit": 0,
            "skipped": [],
        })))
        .expect("outcome");
    let mut tx = rune::Tx::default();
    assert!(poll_chat_import(&mut app, &mut tx));
    assert!(!app.chat_import.busy);
    assert!(app.chat_import.rx.is_none());
    assert!(app.chat_import.progress.is_none());
    assert!(app.chat_import.path.is_none());
    assert!(matches!(app.overlay, Overlay::None));
    let toast = app.toast.as_ref().expect("done toast");
    assert!(toast.0.contains("2"), "toast names the count: {}", toast.0);
    crate::i18n::set_locale("");
}

#[test]
fn poll_chat_import_failure_shows_typed_error() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App {
        overlay: Overlay::AttachChooser,
        ..Default::default()
    };
    let (tx_channel, rx) = std::sync::mpsc::channel();
    app.chat_import.rx = Some(rx);
    app.chat_import.busy = true;
    tx_channel
        .send(Err(ChatImportFailure::Host {
            reason: "unreadable-archive".to_string(),
            message: "not a zip".to_string(),
        }))
        .expect("failure");
    let mut tx = rune::Tx::default();
    assert!(poll_chat_import(&mut app, &mut tx));
    assert!(!app.chat_import.busy);
    assert!(app.chat_import.rx.is_none());
    let error = app.chat_import.error.as_deref().expect("typed error");
    assert!(error.contains("unreadable-archive"), "{error}");
    assert!(matches!(app.overlay, Overlay::None));
    crate::i18n::set_locale("");
}
