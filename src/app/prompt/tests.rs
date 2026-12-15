use super::*;

#[test]
fn preset_draft_with_no_owner_is_adopted_not_overwritten() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-a".into(), "persisted a".into());
    app.session_state
        .drafts
        .insert("session-b".into(), "persisted b".into());
    app.draft = TextEdit::new("/co");
    assert!(!app.sync_draft());
    assert_eq!(app.draft.text, "/co");
    assert_eq!(app.draft_owner, "session-a");
    assert_eq!(app.draft_seen, "/co");
    app.session.id = "session-b".into();
    app.sync_draft();
    assert_eq!(app.draft.text, "persisted b");
    app.session.id = "session-a".into();
    app.sync_draft();
    assert_eq!(
        app.draft.text, "/co",
        "adopted draft survives navigation away and back"
    );
}

#[test]
fn send_completes_the_first_reference_match_instead_of_sending_the_fragment() {
    let mut app = App {
        files: vec![crate::workspace_files::FileEntry {
            name: "events.log".into(),
            relative: "events.log".into(),
            dir: false,
            depth: 0,
            bytes: 12,
        }],
        draft: TextEdit::new("@eve"),
        ..Default::default()
    };
    let mut tx = Tx::default();
    app.send(&mut tx);
    assert_eq!(app.draft.text, "@events.log ");
    assert_eq!(
        app.draft.pills().map(|(_, id)| id).collect::<Vec<_>>(),
        ["events.log"]
    );
}

#[test]
fn send_completes_the_first_command_match_instead_of_sending_the_fragment() {
    let mut app = App {
        commands: vec![crate::host_state::CommandInfo {
            name: "goal".into(),
            description: String::new(),
            hint: None,
        }],
        draft: TextEdit::new("/go"),
        ..Default::default()
    };
    let mut tx = Tx::default();
    app.send(&mut tx);
    assert_eq!(app.draft.text, "/goal ");
    assert_eq!(
        app.commands.len(),
        1,
        "completion keeps the inventory for the next slash draft"
    );
    app.draft = TextEdit::new("/pla");
    app.commands.push(crate::host_state::CommandInfo {
        name: "plan".into(),
        description: String::new(),
        hint: None,
    });
    assert_eq!(
        app.matching_commands()
            .iter()
            .map(|command| command.name.as_str())
            .collect::<Vec<_>>(),
        ["plan"]
    );
    app.draft = TextEdit::new("/goal ");
    assert!(
        app.matching_commands().is_empty(),
        "completed command with trailing space shows no menu"
    );
}

#[test]
fn quote_turn_inserts_the_turn_prompt_as_blockquote_into_the_current_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-b".into(), "other session draft".into());
    app.draft = TextEdit::new("before ");
    app.session.turns.push(crate::model::Turn {
        index: 1,
        status: crate::model::TurnStatus::Completed,
        prompt: Some("first line\nsecond line".into()),
        ..Default::default()
    });
    let mut tx = Tx::default();
    app.quote_turn_at(0, &mut tx);
    assert_eq!(app.draft.text, "before > first line\n> second line");
    assert_eq!(
        app.session_state
            .drafts
            .get("session-b")
            .map(String::as_str),
        Some("other session draft"),
        "another session's persisted draft is untouched"
    );
    assert!(
        !app.session_state.drafts.contains_key("session-a"),
        "the quote lands in the live draft, persisted by the next sync"
    );
}

#[test]
fn quote_turn_without_a_prompt_toasts_and_keeps_the_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.draft = TextEdit::new("keep me");
    let mut tx = Tx::default();
    app.quote_turn_at(0, &mut tx);
    assert_eq!(app.draft.text, "keep me");
    assert!(app.toast.is_some());
}

#[test]
fn empty_preset_restores_the_persisted_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-a".into(), "persisted".into());
    assert!(app.sync_draft());
    assert_eq!(app.draft.text, "persisted");
    assert_eq!(app.draft_seen, "persisted");
}

fn quoted_app(draft_before: &str, prompt: &str) -> App {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.draft = TextEdit::new(draft_before);
    app.session.turns.push(crate::model::Turn {
        index: 1,
        status: crate::model::TurnStatus::Completed,
        prompt: Some(prompt.into()),
        ..Default::default()
    });
    let mut tx = Tx::default();
    app.quote_turn_at(0, &mut tx);
    app
}

#[test]
fn quote_turn_registers_a_utf16_span_at_the_caret() {
    let app = quoted_app("before ", "first line\nsecond line");
    assert_eq!(app.draft.text, "before > first line\n> second line");
    assert_eq!(
        app.draft_quotes,
        vec![crate::model::DraftQuote {
            offset: 7,
            length: 26,
            text: "first line\nsecond line".into(),
            summary: None,
        }]
    );
    let app = quoted_app("😀 ", "hi");
    assert_eq!(app.draft.text, "😀 > hi");
    assert_eq!(
        app.draft_quotes[0].offset, 3,
        "astral char counts as 2 units"
    );
    assert_eq!(app.draft_quotes[0].length, 4);
    assert!(app.draft_quotes[0].matches(&app.draft.text));
}

#[test]
fn quote_removal_deletes_the_whole_span_and_shifts_later_spans() {
    let mut app = quoted_app("x ", "one");
    let mut tx = Tx::default();
    app.quote_turn_at(0, &mut tx);
    assert_eq!(app.draft.text, "x > one> one");
    assert_eq!(
        app.draft_quotes
            .iter()
            .map(|q| q.offset)
            .collect::<Vec<_>>(),
        [2, 7]
    );
    app.remove_draft_quote(0, &mut tx);
    assert_eq!(app.draft.text, "x > one", "whole first span deleted");
    assert_eq!(app.draft_quotes.len(), 1);
    assert_eq!(
        app.draft_quotes[0].offset, 2,
        "later span shifted by 5 units"
    );
    assert!(app.draft_quotes[0].matches(&app.draft.text));
    assert_eq!(app.live_draft_quotes().len(), 1);
}

#[test]
fn quote_span_survives_edits_before_it_and_drops_when_edited() {
    let mut app = quoted_app("> a", "b");
    app.draft.set_caret(0);
    app.draft.insert("zz");
    app.sync_draft();
    assert_eq!(app.draft.text, "zz> a> b");
    assert_eq!(app.draft_quotes.len(), 1);
    assert_eq!(app.draft_quotes[0].offset, 5, "span shifted by the insert");
    assert!(app.draft_quotes[0].matches(&app.draft.text));
    app.draft.set_caret(7);
    app.draft.insert("X");
    app.sync_draft();
    assert_eq!(app.draft.text, "zz> a> Xb");
    assert!(app.draft_quotes.is_empty(), "edited span dropped silently");
    assert!(app.live_draft_quotes().is_empty());
    app.session_state.drafts.remove("session-a");
    app.session_state.draft_quotes.remove("session-a");
    app.session_state.save();
}

fn element_card_app(draft: &str, short: &str, summary: Option<&str>) -> App {
    let mut app = App::default();
    app.draft = TextEdit::new(draft);
    app.draft_quotes = vec![crate::model::DraftQuote {
        offset: 0,
        length: crate::model::utf16_len(&crate::model::format_quote_text(short)),
        text: short.into(),
        summary: summary.map(str::to_string),
    }];
    app
}

#[test]
fn wire_text_expands_an_element_card_with_its_comment() {
    let app = element_card_app(
        "> Send message",
        "Send message",
        Some("[element kit-root/composer/send#send role=button] Send message — make it bigger"),
    );
    assert_eq!(
        app.wire_text_with_notes(),
        "> [element kit-root/composer/send#send role=button] Send message — make it bigger"
    );
}

#[test]
fn wire_text_expands_an_element_card_without_a_comment() {
    let app = element_card_app(
        "> Settings",
        "Settings",
        Some("[element app-root/header/settings#open-settings role=button] Settings"),
    );
    assert_eq!(
        app.wire_text_with_notes(),
        "> [element app-root/header/settings#open-settings role=button] Settings"
    );
}

#[test]
fn wire_text_leaves_a_plain_turn_quote_unchanged() {
    let app = element_card_app(
        "> first line\n> second line",
        "first line\nsecond line",
        None,
    );
    assert_eq!(app.wire_text_with_notes(), "> first line\n> second line");
}

#[test]
fn wire_text_leaves_a_stale_span_unchanged() {
    let app = element_card_app(
        "> edited words",
        "Send message",
        Some("[element kit-root/composer/send#send role=button] Send message"),
    );
    assert_eq!(app.wire_text_with_notes(), "> edited words");
}

#[test]
fn wire_text_of_an_empty_draft_is_empty() {
    let app = App::default();
    assert_eq!(app.wire_text_with_notes(), "");
}

#[test]
fn quote_spans_persist_with_the_draft_and_restore_on_navigation() {
    let mut app = quoted_app("n ", "one\ntwo");
    app.sync_draft();
    let persisted = app
        .session_state
        .draft_quotes
        .get("session-a")
        .cloned()
        .unwrap_or_default();
    assert_eq!(persisted.len(), 1, "span persisted beside the draft text");
    assert_eq!(persisted[0].offset, 2);
    app.session.id = "session-b".into();
    app.sync_draft();
    assert_eq!(app.draft.text.trim(), "");
    assert!(app.draft_quotes.is_empty());
    app.session.id = "session-a".into();
    app.sync_draft();
    assert_eq!(app.draft.text, "n > one\n> two");
    assert_eq!(app.draft_quotes, persisted);
    app.session_state.drafts.remove("session-a");
    app.session_state.drafts.remove("session-b");
    app.session_state.draft_quotes.remove("session-a");
    app.session_state.draft_quotes.remove("session-b");
    app.session_state.save();
}

fn resume_app() -> (App, std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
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
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(
        Box::new(RecordingBackend { sent: sent.clone() }),
        rx,
    );
    let mut app = App {
        bridge: Some(bridge),
        draft: TextEdit::new("resume me"),
        ..Default::default()
    };
    app.phase = RuntimePhase::Ready;
    app.session.id = "session-a".into();
    app.needs_resume = true;
    (app, sent)
}

fn sent_methods(sent: &std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>) -> Vec<String> {
    sent.lock()
        .expect("recording lock")
        .iter()
        .map(|(_, method, _)| method.clone())
        .collect()
}

#[test]
fn send_after_loaded_session_fires_resume_once_and_dispatches_prompt_once_on_ready() {
    let (mut app, sent) = resume_app();
    let resume_id = app.bridge.as_ref().expect("bridge").resume(&app.session.id.clone());
    let _ = resume_id;
    // A resume is already in flight from session open. send must not fire #2.
    app.resume_request = Some(41);
    let mut tx = Tx::default();
    app.send(&mut tx);
    let methods = sent_methods(&sent);
    assert_eq!(
        methods.iter().filter(|m| m.as_str() == "session/resume").count(),
        1,
        "send must not fire a second resume while one is in flight"
    );
    assert_eq!(app.pending_prompt.as_deref(), Some("resume me"));
    // The in-flight resume lands: the queued prompt is dispatched exactly once.
    // Id 41 is not a real bridge id, so drive the handler directly.
    app.resume_request = Some(41);
    let before = sent_methods(&sent).len();
    let mut tx = Tx::default();
    assert!(app.handle_session_response(41, Ok(Value::Null), &mut tx));
    let methods = sent_methods(&sent);
    assert_eq!(
        methods.iter().filter(|m| m.as_str() == "session/query").count(),
        1,
        "prompt dispatched exactly once after resume"
    );
    assert!(
        methods.len() >= before + 1,
        "resume landing dispatches at least the prompt"
    );
    assert!(app.pending_prompt.is_none());
    assert!(!app.needs_resume);
}

#[test]
fn send_with_resume_pending_on_ready_only_enqueues_the_prompt() {
    let (mut app, sent) = resume_app();
    app.resume_on_ready = Some("session-a".into());
    let mut tx = Tx::default();
    app.send(&mut tx);
    let methods = sent_methods(&sent);
    assert!(
        methods.iter().all(|m| m != "session/resume"),
        "resume is owned by the Ready path while pending; send only enqueues"
    );
    assert_eq!(app.pending_prompt.as_deref(), Some("resume me"));
    assert_eq!(app.session.queued.as_deref(), Some("resume me"));
    assert_eq!(app.session.status, crate::model::RunStatus::Running);
    assert!(app.awaiting_turn);
    assert_eq!(app.draft.text, "");
}

fn permission_app(remote: bool) -> (App, std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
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
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(
        Box::new(RecordingBackend { sent: sent.clone() }),
        rx,
    );
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.phase = RuntimePhase::Ready;
    app.session.id = "session-a".into();
    app.session.permission = Some("workspace-write".into());
    app.draft = TextEdit::new("keep this draft");
    if remote {
        app.remote_origin = Some("http://127.0.0.1:8787".into());
        app.remote_doc.profiles.push(crate::remote_profile::RemoteProfile {
            id: "p1".into(),
            name: "host".into(),
            origin: "http://127.0.0.1:8787".into(),
            cookie_pair: "a=b".into(),
        });
        app.remote_doc.active_id = Some("p1".into());
    }
    (app, sent)
}

#[test]
fn permission_tap_dispatches_local_slash_command_without_starting_a_turn() {
    let (mut app, sent) = permission_app(false);
    app.overlay = Overlay::PermissionMenu;
    let mut tx = Tx::default();
    app.select_current_permission_preset("read-only", &mut tx);
    let frames = sent.lock().expect("recording lock");
    assert_eq!(frames.len(), 1, "exactly one direct dispatch");
    assert_eq!(frames[0].1, "session/query");
    assert_eq!(
        frames[0].2["contentBlocks"][0]["text"],
        Value::String("/permission read-only".into())
    );
    drop(frames);
    assert!(matches!(app.overlay, Overlay::None), "menu closes");
    assert_eq!(app.draft.text, "keep this draft", "draft untouched");
    assert_eq!(app.session.status, crate::model::RunStatus::Idle);
    assert!(!app.awaiting_turn);
    assert!(app.session.queued.is_none());
    assert!(
        app.permission_preset_request.is_some(),
        "ack tracked separately from the prompt request"
    );
    assert!(app.prompt_request.is_none());
    assert_eq!(
        app.session.permission.as_deref(),
        Some("workspace-write"),
        "local state waits for the permission/preset event"
    );
}

#[test]
fn permission_tap_on_remote_backend_uses_the_unary_preset_setter() {
    let (mut app, sent) = permission_app(true);
    let mut tx = Tx::default();
    app.select_current_permission_preset("read-only", &mut tx);
    let frames = sent.lock().expect("recording lock");
    assert_eq!(frames.len(), 1, "exactly one direct dispatch");
    assert_eq!(frames[0].1, "permission/preset-set");
    assert_eq!(frames[0].2["sessionId"], Value::String("session-a".into()));
    assert_eq!(frames[0].2["preset"], Value::String("read-only".into()));
    drop(frames);
    assert_eq!(app.draft.text, "keep this draft", "draft untouched");
    assert_eq!(app.session.status, crate::model::RunStatus::Idle);
    assert!(!app.awaiting_turn);
    assert!(app.permission_preset_request.is_some());
    assert!(app.prompt_request.is_none());
}

#[test]
fn permission_preset_ack_applies_current_value_and_error_toasts_without_mutation() {
    let (mut app, _sent) = permission_app(true);
    app.permission_preset_request = Some(7);
    let mut tx = Tx::default();
    assert!(app.handle_session_response(
        7,
        Ok(json!({ "currentValue": "read-only" })),
        &mut tx
    ));
    assert_eq!(app.session.permission.as_deref(), Some("read-only"));
    assert!(app.permission_preset_request.is_none());
    app.permission_preset_request = Some(8);
    assert!(app.handle_session_response(
        8,
        Err(crate::runtime::RpcError::local("unknown preset")),
        &mut tx
    ));
    assert_eq!(
        app.session.permission.as_deref(),
        Some("read-only"),
        "error ack leaves local state untouched"
    );
    assert!(app.toast.is_some(), "error ack toasts");
    assert_eq!(app.session.status, crate::model::RunStatus::Idle);
    assert!(!app.awaiting_turn);
}

#[test]
fn permission_tap_mid_turn_dispatches_now_without_touching_the_turn() {
    let (mut app, sent) = permission_app(false);
    app.session.status = crate::model::RunStatus::Running;
    app.awaiting_turn = true;
    app.session.queued = Some("next prompt".into());
    let mut tx = Tx::default();
    app.select_current_permission_preset("read-only", &mut tx);
    let frames = sent.lock().expect("recording lock");
    assert_eq!(frames.len(), 1, "preset applies immediately, mid-turn");
    assert_eq!(frames[0].1, "session/query");
    drop(frames);
    assert_eq!(app.session.status, crate::model::RunStatus::Running);
    assert!(app.awaiting_turn);
    assert_eq!(app.session.queued.as_deref(), Some("next prompt"));
    assert_eq!(app.draft.text, "keep this draft");
    assert!(app.permission_preset_request.is_some());
}

#[test]
fn mismatched_persisted_span_is_dropped_on_restore() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-a".into(), "> a".into());
    app.session_state.draft_quotes.insert(
        "session-a".into(),
        vec![crate::model::DraftQuote {
            offset: 0,
            length: 3,
            text: "stale".into(),
            summary: None,
        }],
    );
    app.sync_draft();
    assert_eq!(app.draft.text, "> a", "draft text is never rewritten");
    assert!(app.draft_quotes.is_empty(), "stale span dropped on restore");
    app.session_state.drafts.remove("session-a");
    app.session_state.draft_quotes.remove("session-a");
    app.session_state.save();
}
