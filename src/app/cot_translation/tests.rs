use super::*;

type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

fn limits_fixture() -> Value {
    serde_json::json!({
        "maxTextChars": 4000,
        "preferences": { "provider": "bing", "targetLanguage": "auto" },
        "availableProviders": ["bing", "google"],
    })
}

#[test]
fn parse_limits_and_translation_fixtures() {
    let limits = parse_cot_limits(&limits_fixture()).expect("limits");
    assert_eq!(limits.provider, "bing");
    assert_eq!(limits.target_language, "auto");
    assert_eq!(limits.max_text_chars, 4000);
    assert_eq!(limits.available_providers, ["bing", "google"]);
    assert!(parse_cot_limits(&serde_json::json!({})).is_none());
    assert!(
        parse_cot_limits(&serde_json::json!({
            "maxTextChars": 4000,
            "preferences": { "targetLanguage": "auto" },
            "availableProviders": [],
        }))
        .is_none()
    );
    assert_eq!(
        parse_cot_translation(&serde_json::json!("你好")),
        Some("你好".to_string())
    );
    assert_eq!(parse_cot_translation(&serde_json::json!({})), None);
    assert_eq!(parse_cot_translation(&serde_json::json!(3)), None);
}

#[test]
fn cache_hit_after_success_and_miss_on_new_text() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    app.cot.shown.insert(App::cot_view_key("s1", 1, "hello"));
    let key = CotKey::new("s1", 1, "hello");
    app.cot
        .cache
        .insert(key.clone(), CotState::Ready("你好".into()));
    // Toggle off then on again: cache hit, no new dispatch.
    app.toggle_cot_translation("s1", 1, "hello", false, &mut tx);
    assert!(!app.cot.shown.contains(&App::cot_view_key("s1", 1, "hello")));
    app.toggle_cot_translation("s1", 1, "hello", false, &mut tx);
    assert!(app.cot.pending.is_empty(), "cache hit dispatches nothing");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("你好".to_string()))
    );
    // Different text misses and waits on a limits refetch.
    app.cot.limits = CotLimits::default();
    app.cot.limits_request = Some(9);
    app.toggle_cot_translation("s1", 1, "changed", false, &mut tx);
    let miss = CotKey::new("s1", 1, "changed");
    assert_eq!(app.cot.cache.get(&miss), Some(&CotState::Loading));
}

#[test]
fn toggle_without_limits_waits_then_dispatches_once() {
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
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.session.id = "s1".into();
    app.session.turns.push(crate::model::Turn {
        index: 1,
        status: crate::model::TurnStatus::Completed,
        items: vec![crate::model::Item::Assistant {
            id: "m1".into(),
            text: "answer".into(),
            reasoning: Some("think hard".into()),
            at_ms: 1,
            interrupted: false,
        }],
        ..Default::default()
    });
    let mut tx = Tx::default();
    app.toggle_cot_translation("s1", 1, "think hard", false, &mut tx);
    let key = CotKey::new("s1", 1, "think hard");
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Loading));
    let limits_id = app.cot.limits_request.expect("limits id");
    assert_eq!(
        sent.lock().expect("recording lock")[0].1,
        "cotTranslation/limits"
    );
    app.fold_cot_translation_response(limits_id, Ok(limits_fixture()), &mut tx)
        .expect("handled");
    let frames = sent.lock().expect("recording lock");
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].1, "cotTranslation/translate");
    assert_eq!(frames[1].2["request"]["text"], "think hard");
    assert_eq!(frames[1].2["request"]["provider"], "bing");
    assert_eq!(frames[1].2["request"]["sessionId"], "s1");
    assert!(
        !frames[1].2["request"]["targetLanguage"]
            .as_str()
            .unwrap()
            .is_empty()
    );
    drop(frames);
    let translate_id = *app.cot.latest.get(&key).expect("latest");
    app.draft = rune::TextEdit::new("keep me");
    app.fold_cot_translation_response(translate_id, Ok(serde_json::json!("想想")), &mut tx)
        .expect("handled");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("想想".to_string()))
    );
    assert_eq!(app.draft.text, "keep me");
    // A second toggle cycle still shows the cached translation.
    app.toggle_cot_translation("s1", 1, "think hard", false, &mut tx);
    app.toggle_cot_translation("s1", 1, "think hard", false, &mut tx);
    assert_eq!(sent.lock().expect("recording lock").len(), 2);
}

#[test]
fn error_path_marks_failed_and_leaves_draft_untouched() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App {
        draft: rune::TextEdit::new("untouched draft"),
        ..Default::default()
    };
    let mut tx = Tx::default();
    // No bridge: toggling on with empty limits fails typed, draft safe.
    app.toggle_cot_translation("s1", 1, "reasoning", false, &mut tx);
    let key = CotKey::new("s1", 1, "reasoning");
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Failed));
    assert_eq!(app.draft.text, "untouched draft");
    // Unknown ids pass through untouched (chain contract).
    let stray = Ok(serde_json::json!({ "x": 1 }));
    assert!(
        app.fold_cot_translation_response(999, stray, &mut tx)
            .is_err()
    );
    // Retry without limits still fails typed and never touches draft.
    app.retry_cot_translation("s1", 1, "reasoning", false, &mut tx);
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Failed));
    assert_eq!(app.draft.text, "untouched draft");
    crate::i18n::set_locale("");
}

#[test]
fn limits_error_marks_waiting_blocks_failed() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.cot.limits_request = Some(42);
    app.toggle_cot_translation("s1", 1, "reasoning", false, &mut tx);
    let key = CotKey::new("s1", 1, "reasoning");
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Loading));
    app.cot.limits_request = Some(42);
    app.fold_cot_translation_response(
        42,
        Err(crate::runtime::RpcError::local("host secret failure")),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Failed));
    assert!(app.cot.limits_request.is_none());
}

fn app_with_recorder() -> (App, SentFrames) {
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
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    (
        App {
            bridge: Some(bridge),
            ..Default::default()
        },
        sent,
    )
}

fn translate_frames(sent: &SentFrames) -> Vec<(u64, String)> {
    sent.lock()
        .expect("recording lock")
        .iter()
        .filter(|(_, method, _)| method == "cotTranslation/translate")
        .map(|(id, _method, params)| {
            (
                *id,
                params["request"]["text"].as_str().unwrap_or("").to_string(),
            )
        })
        .collect()
}

#[test]
fn sequential_dispatch_in_order_with_progressive_ready() {
    let (mut app, sent) = app_with_recorder();
    app.session.id = "s1".into();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    let mut tx = Tx::default();
    app.toggle_cot_translation("s1", 1, "one\n\ntwo\n\nthree", false, &mut tx);
    let key = CotKey::new("s1", 1, "one\n\ntwo\n\nthree");
    // Exactly one fragment in flight; nothing cached yet, so the
    // block still shows Loading (no progressive text to publish).
    assert_eq!(translate_frames(&sent).len(), 1);
    assert_eq!(translate_frames(&sent)[0].1, "one");
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Loading));
    let first = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(first, Ok(serde_json::json!("1")), &mut tx)
        .expect("handled");
    // Progress published; next fragment dispatched.
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("1\n\ntwo\n\nthree".to_string()))
    );
    assert_eq!(translate_frames(&sent).len(), 2);
    assert_eq!(translate_frames(&sent)[1].1, "two");
    let second = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(second, Ok(serde_json::json!("2")), &mut tx)
        .expect("handled");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("1\n\n2\n\nthree".to_string()))
    );
    assert_eq!(translate_frames(&sent).len(), 3);
    let third = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(third, Ok(serde_json::json!("3")), &mut tx)
        .expect("handled");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("1\n\n2\n\n3".to_string()))
    );
    assert_eq!(translate_frames(&sent).len(), 3, "loop settled");
    assert!(!app.cot.blocks[&key].pending);
}

#[test]
fn fragment_cache_shared_across_blocks_skips_wire() {
    let (mut app, sent) = app_with_recorder();
    app.session.id = "s1".into();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    app.cot.fragment_cache.insert("shared".into(), "共".into());
    let mut tx = Tx::default();
    // Block whose only complete fragment is already cached resolves
    // without any wire dispatch.
    app.toggle_cot_translation("s1", 2, "shared", false, &mut tx);
    let key = CotKey::new("s1", 2, "shared");
    assert!(translate_frames(&sent).is_empty());
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("共".to_string()))
    );
    // Mixed block: cached fragment substituted, uncached one sent.
    app.toggle_cot_translation("s1", 3, "shared\n\nfresh", false, &mut tx);
    let key3 = CotKey::new("s1", 3, "shared\n\nfresh");
    assert_eq!(translate_frames(&sent).len(), 1);
    assert_eq!(translate_frames(&sent)[0].1, "fresh");
    let id = *app.cot.latest.get(&key3).expect("latest");
    app.fold_cot_translation_response(id, Ok(serde_json::json!("新")), &mut tx)
        .expect("handled");
    assert_eq!(
        app.cot.cache.get(&key3),
        Some(&CotState::Ready("共\n\n新".to_string()))
    );
}

#[test]
fn failure_stops_loop_and_retry_resumes_from_first_uncached() {
    let (mut app, sent) = app_with_recorder();
    app.session.id = "s1".into();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    let mut tx = Tx::default();
    app.toggle_cot_translation("s1", 1, "one\n\ntwo", false, &mut tx);
    let key = CotKey::new("s1", 1, "one\n\ntwo");
    let first = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(first, Err(crate::runtime::RpcError::local("boom")), &mut tx)
        .expect("handled");
    assert_eq!(app.cot.cache.get(&key), Some(&CotState::Failed));
    assert_eq!(translate_frames(&sent).len(), 1, "loop stopped");
    // Retry resumes at the same first fragment.
    app.retry_cot_translation("s1", 1, "one\n\ntwo", false, &mut tx);
    assert_eq!(translate_frames(&sent).len(), 2);
    assert_eq!(translate_frames(&sent)[1].1, "one");
    let retry_id = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(retry_id, Ok(serde_json::json!("1")), &mut tx)
        .expect("handled");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("1\n\ntwo".to_string()))
    );
    assert_eq!(translate_frames(&sent).len(), 3);
    assert_eq!(translate_frames(&sent)[2].1, "two");
}

#[test]
fn stale_fragment_id_is_dropped_without_caching() {
    let (mut app, sent) = app_with_recorder();
    app.session.id = "s1".into();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    let mut tx = Tx::default();
    app.toggle_cot_translation("s1", 1, "one", false, &mut tx);
    let key = CotKey::new("s1", 1, "one");
    let real = *app.cot.latest.get(&key).expect("latest");
    // A superseded id arrives first: dropped, nothing cached.
    app.cot.latest.insert(key.clone(), real + 100);
    app.fold_cot_translation_response(real, Ok(serde_json::json!("stale")), &mut tx)
        .expect("handled");
    assert!(!app.cot.fragment_cache.contains_key("one"));
    assert_eq!(translate_frames(&sent).len(), 1, "no new dispatch");
    assert!(
        !app.cot.blocks[&key].pending,
        "stale response releases the block's in-flight flag"
    );
}

#[test]
fn running_toggle_translates_only_completed_paragraphs() {
    let (mut app, sent) = app_with_recorder();
    app.session.id = "s1".into();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    let mut tx = Tx::default();
    // Running: tail paragraph incomplete (never sent), completed
    // paragraphs still translate in order.
    app.toggle_cot_translation("s1", 1, "done\n\ntail growing", true, &mut tx);
    let key = CotKey::new("s1", 1, "done\n\ntail growing");
    assert_eq!(translate_frames(&sent).len(), 1);
    assert_eq!(translate_frames(&sent)[0].1, "done");
    let id = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(id, Ok(serde_json::json!("完")), &mut tx)
        .expect("handled");
    assert_eq!(translate_frames(&sent).len(), 1, "running tail never sent");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("完\n\ntail growing".to_string()))
    );
    // Whitespace-only fragments are never sent either.
    app.toggle_cot_translation("s1", 2, "   \n\nok", false, &mut tx);
    let key2 = CotKey::new("s1", 2, "   \n\nok");
    assert_eq!(translate_frames(&sent).len(), 2);
    assert_eq!(translate_frames(&sent)[1].1, "ok");
    let id2 = *app.cot.latest.get(&key2).expect("latest");
    app.fold_cot_translation_response(id2, Ok(serde_json::json!("好")), &mut tx)
        .expect("handled");
    assert_eq!(
        app.cot.cache.get(&key2),
        Some(&CotState::Ready("   \n\n好".to_string()))
    );
}
