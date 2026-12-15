use super::*;
use serde_json::json;

fn error(message: &str, data: Option<Value>) -> crate::runtime::RpcError {
    crate::runtime::RpcError {
        code: None,
        message: message.to_owned(),
        data,
    }
}

#[test]
fn detects_writer_held_from_remote_code_data() {
    let held = error(
        "session/writer-held: held",
        Some(json!({ "remoteCode": "session/writer-held", "sessionId": "s9" })),
    );
    assert_eq!(writer_held_session(&held, "current"), Some("s9".to_owned()));
}

#[test]
fn detects_writer_held_from_message_prefix_and_falls_back_to_current() {
    let held = error("session/writer-held: held elsewhere", None);
    assert_eq!(writer_held_session(&held, "cur"), Some("cur".to_owned()));
    assert_eq!(writer_held_session(&held, ""), None);
}

#[test]
fn schedule_delivery_text_extracts_only_schedule_user_messages() {
    let delivery = json!({"type": "user/message", "data": {"source": {"kind": "schedule"}, "content": [{"type": "text", "text": "Check the inbox"}]}});
    assert_eq!(
        schedule_delivery_text(&delivery).as_deref(),
        Some("Check the inbox")
    );
    let human = json!({"type": "user/message", "data": {"source": {"kind": "user"}, "content": [{"type": "text", "text": "hi"}]}});
    assert_eq!(schedule_delivery_text(&human), None);
    let other = json!({"type": "assistant/message", "data": {"source": {"kind": "schedule"}}});
    assert_eq!(schedule_delivery_text(&other), None);
    let blank = json!({"type": "user/message", "data": {"source": {"kind": "schedule"}, "content": [{"type": "text", "text": "  "}]}});
    assert_eq!(schedule_delivery_text(&blank), None);
}

fn rename_pending_app(field_title: &str) -> App {
    let mut session = crate::model::Session::new("session-a", "/work");
    session.title = "Old title".into();
    App {
        session,
        rename_field: rune::TextEdit::new(field_title),
        rename_target: Some("session-a".into()),
        rename_request: Some(7),
        overlay: Overlay::RenameSession {
            id: "session-a".into(),
        },
        ..App::default()
    }
}

#[test]
fn session_title_event_clears_pending_rename_overlay_on_match() {
    let mut app = rename_pending_app("New title");
    let mut tx = rune::Tx::default();
    let changed = app.handle_bridge(
        Event::Session {
            session_id: "session-a".into(),
            event: json!({"type": "session/title", "data": {"title": "New title"}, "seq": 1, "time": 1}),
        },
        &mut tx,
    );
    assert!(changed);
    assert_eq!(app.session.title, "New title");
    assert!(matches!(app.overlay, Overlay::None));
}

#[test]
fn session_title_event_keeps_rename_overlay_when_field_edited_after_submit() {
    let mut app = rename_pending_app("Edited after submit");
    let mut tx = rune::Tx::default();
    app.handle_bridge(
        Event::Session {
            session_id: "session-a".into(),
            event: json!({"type": "session/title", "data": {"title": "New title"}, "seq": 1, "time": 1}),
        },
        &mut tx,
    );
    assert_eq!(app.session.title, "New title");
    assert!(matches!(app.overlay, Overlay::RenameSession { .. }));
}

#[test]
fn rename_success_response_applies_title_and_clears_overlay() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = rename_pending_app("New title");
    app.remote_origin = Some("http://127.0.0.1:1".into());
    app.phase = RuntimePhase::Idle;
    let mut tx = rune::Tx::default();
    assert!(app.handle_session_response(7, Ok(json!({"title": "New title"})), &mut tx));
    assert_eq!(app.session.title, "New title");
    assert!(matches!(app.overlay, Overlay::None));
    assert_eq!(app.rename_request, None);
    assert_eq!(app.rename_target, None);
    crate::i18n::set_locale("");
}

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

fn host_emit_app() -> (App, SentFrames) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.phase = RuntimePhase::Ready;
    app.session.id = "s1".into();
    (app, sent)
}

fn sent_methods(sent: &SentFrames) -> Vec<String> {
    sent.lock()
        .expect("recording lock")
        .iter()
        .map(|(_, method, _)| method.clone())
        .collect()
}

#[test]
fn host_emit_mapping_covers_groups_and_noops() {
    use HostEmitInvalidation::*;
    assert_eq!(
        host_emit_invalidation("settings/document-updated"),
        Settings
    );
    for name in [
        "llm/adapters-updated",
        "llm/models-updated",
        "credentials/record-updated",
        "credentials/reference-updated",
        "deepseek-account/session-expired",
        "deepseek-account/model-sign-in-required",
        "permission-presets/catalog-changed",
    ] {
        assert_eq!(host_emit_invalidation(name), SettingsAndHost, "{name}");
    }
    for name in [
        "plugin-manager/changed",
        "plugin-market/changed",
        "cordis/dynamic-package",
        "cordis/dynamic-retract",
    ] {
        assert_eq!(host_emit_invalidation(name), Host, "{name}");
    }
    assert_eq!(host_emit_invalidation("schedule/changed"), Schedule);
    for name in [
        "approval/request",
        "user-questions/request",
        "schedule.changed",
        "jobs.changed",
        "plugins.install-state",
        "plugin-manager/install-state",
        "plugin-manager/install-log",
        "plugin-manager/update-state",
        "agent-preset/selected",
        "commands/change",
        "goal/activation-changed",
        "web/providers-changed",
        "api-session/ready",
        "cordis/inspect-query/run",
        "cordis/request-run/submit",
        "totally/unknown",
    ] {
        assert_eq!(host_emit_invalidation(name), NoOp, "{name}");
    }
}

#[test]
fn host_emit_cot_event_clears_limits_and_refetches_once_when_shown() {
    let (mut app, sent) = host_emit_app();
    app.cot.limits = crate::app::cot_translation::CotLimits {
        provider: "bing".into(),
        target_language: "auto".into(),
        max_text_chars: 4000,
        available_providers: vec!["bing".into()],
    };
    app.cot
        .shown
        .insert(App::cot_view_key("s1", 1, "think hard"));
    let mut tx = rune::Tx::default();
    let changed = app.handle_bridge(
        Event::HostEmit {
            name: "llm/adapters-updated".into(),
            args: json!([]),
        },
        &mut tx,
    );
    assert!(changed);
    assert_eq!(
        app.cot.limits,
        crate::app::cot_translation::CotLimits::default()
    );
    assert!(app.cot.limits_request.is_some());
    let methods = sent_methods(&sent);
    assert_eq!(
        methods
            .iter()
            .filter(|method| method.as_str() == "cotTranslation/limits")
            .count(),
        1
    );
}

#[test]
fn host_emit_cot_event_no_dispatch_without_shown_or_pending() {
    let (mut app, sent) = host_emit_app();
    app.cot.limits = crate::app::cot_translation::CotLimits {
        provider: "bing".into(),
        target_language: "auto".into(),
        max_text_chars: 4000,
        available_providers: vec!["bing".into()],
    };
    let mut tx = rune::Tx::default();
    let changed = app.handle_bridge(
        Event::HostEmit {
            name: "credentials/record-updated".into(),
            args: json!([]),
        },
        &mut tx,
    );
    assert_eq!(
        app.cot.limits,
        crate::app::cot_translation::CotLimits::default()
    );
    assert!(app.cot.limits_request.is_none());
    let _ = changed;
    assert!(
        !sent_methods(&sent)
            .iter()
            .any(|method| method == "cotTranslation/limits")
    );
}

#[test]
fn host_emit_settings_event_requests_settings_only_when_gated_surface_visible() {
    let (mut app, sent) = host_emit_app();
    app.settings_tab = SettingsTab::General;
    let mut tx = rune::Tx::default();
    assert!(app.handle_bridge(
        Event::HostEmit {
            name: "settings/document-updated".into(),
            args: json!({}),
        },
        &mut tx,
    ));
    assert!(
        sent_methods(&sent)
            .iter()
            .any(|method| method == "settings/describe")
    );

    let (mut hidden, sent2) = host_emit_app();
    hidden.settings_tab = SettingsTab::Runtime;
    hidden.view = View::Session;
    let mut tx2 = rune::Tx::default();
    let changed = hidden.handle_bridge(
        Event::HostEmit {
            name: "settings/document-updated".into(),
            args: json!({}),
        },
        &mut tx2,
    );
    assert!(!changed);
    assert!(
        !sent_methods(&sent2)
            .iter()
            .any(|method| method == "settings/describe")
    );
}

#[test]
fn host_emit_unknown_is_silent_noop() {
    let (mut app, sent) = host_emit_app();
    let mut tx = rune::Tx::default();
    let changed = app.handle_bridge(
        Event::HostEmit {
            name: "mystery/event".into(),
            args: json!([]),
        },
        &mut tx,
    );
    assert!(!changed);
    assert!(sent.lock().expect("recording lock").is_empty());
}

#[test]
fn already_open_resume_error_dispatches_the_pending_prompt() {
    let (mut app, sent) = host_emit_app();
    app.needs_resume = true;
    app.pending_prompt = Some("still here".into());
    app.session.queued = Some("still here".into());
    app.session.status = crate::model::RunStatus::Running;
    app.awaiting_turn = true;
    app.resume_request = Some(73);
    let mut tx = rune::Tx::default();
    let err = error("SDK session is already open or opening", None);
    assert!(app.handle_session_response(73, Err(err), &mut tx));
    assert!(!app.needs_resume, "already-open is a successful resume");
    assert!(app.pending_prompt.is_none(), "pending prompt consumed by dispatch");
    assert_eq!(app.session.status, crate::model::RunStatus::Running);
    assert!(app.awaiting_turn);
    assert_eq!(
        sent_methods(&sent)
            .iter()
            .filter(|m| m.as_str() == "session/query")
            .count(),
        1,
        "the user prompt is dispatched, not dropped"
    );
}

#[test]
fn other_resume_errors_keep_the_fatal_path() {
    let (mut app, _sent) = host_emit_app();
    app.needs_resume = true;
    app.pending_prompt = Some("lost".into());
    app.session.queued = Some("lost".into());
    app.session.status = crate::model::RunStatus::Running;
    app.awaiting_turn = true;
    app.resume_request = Some(74);
    let mut tx = rune::Tx::default();
    assert!(app.handle_session_response(
        74,
        Err(error("session not found", None)),
        &mut tx
    ));
    assert!(app.pending_prompt.is_none());
    assert_eq!(app.session.queued, None);
    assert_eq!(app.session.status, crate::model::RunStatus::Idle);
    assert!(!app.awaiting_turn);
    assert!(app.toast.is_some());
}

#[test]
fn ignores_other_errors() {
    assert_eq!(writer_held_session(&error("boom", None), "s1"), None);
    assert_eq!(
        writer_held_session(
            &error("nope", Some(json!({ "remoteCode": "gateway/http-401" }))),
            "s1"
        ),
        None
    );
}
