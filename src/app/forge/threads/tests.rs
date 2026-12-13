use super::*;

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
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge =
        crate::runtime::Bridge::from_backend(Box::new(RecordingBackend { sent: sent.clone() }), rx);
    let mut app = App {
        bridge: Some(bridge),
        phase: super::super::super::types::RuntimePhase::Ready,
        ..Default::default()
    };
    app.pull_requests = Some(vec![crate::review::PullRequest {
        number: 7,
        title: "Fix it".into(),
        author: "octo".into(),
        head_ref: "feat/x".into(),
        draft: false,
        review: None,
        url: "https://github.com/o/r/pull/7".into(),
        head_sha: "abc123".into(),
    }]);
    app.seed_forge_thread_heads();
    (app, sent)
}

fn panel_fixture() -> Value {
    serde_json::json!({
        "changeRequests": [
            { "url": "https://github.com/o/r/pull/7", "snapshot": { "headSha": "def456" } },
            { "url": "https://github.com/o/r/pull/99", "snapshot": { "headSha": "zzz999" } },
        ],
    })
}

fn app_with_follow_bridge() -> (App, SentFrames) {
    let (mut app, sent) = app_with_recording_bridge();
    app.session.id = "s1".to_string();
    (app, sent)
}

fn sent_methods(sent: &SentFrames) -> Vec<String> {
    sent.lock()
        .expect("recording lock")
        .iter()
        .map(|(_, method, _)| method.clone())
        .collect()
}

fn threads_fixture() -> Value {
    serde_json::json!({
        "headSha": "abc123",
        "viewer": "octo",
        "truncated": false,
        "pendingReview": null,
        "viewerCanReview": true,
        "reviewEvents": ["comment", "approve"],
        "threads": [{
            "id": "thread-1", "path": "src/a.ts", "side": "R", "subject": "line",
            "current": { "commit": "abc123", "startLine": 3, "endLine": 5 },
            "original": { "commit": "abc123", "startLine": 3, "endLine": 5 },
            "diffHunk": null, "resolved": false,
            "viewerCanReply": true, "viewerCanResolve": true,
            "comments": [{
                "id": "c1", "author": { "login": "octo", "avatarUrl": null, "bot": false },
                "body": "please fix", "createdAt": "2026-01-01T00:00:00Z",
                "pending": false, "url": null, "viewerCanEdit": true, "viewerCanDelete": true,
            }],
        }],
    })
}

#[test]
fn first_threads_request_opens_follow_and_panel_seeds_the_fence() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, false, &mut tx);
    // Lazy follow first, then the track binding, then the
    // session-scoped read (never the review-page twin first).
    assert_eq!(
        sent_methods(&sent),
        [
            "forgePanel/follow",
            "forgePanel/track",
            "forgePanel/changeRequestReview"
        ]
    );
    assert_eq!(
        sent.lock().expect("recording lock")[1].2,
        serde_json::json!({
            "sessionId": "s1",
            "url": "https://github.com/o/r/pull/7",
        })
    );
    assert_eq!(
        sent.lock().expect("recording lock")[2].2,
        serde_json::json!({
            "sessionId": "s1",
            "url": "https://github.com/o/r/pull/7",
            "headSha": "abc123",
            "fresh": false,
        })
    );
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({ "sessionId": "s1" })
    );
    let (_, follow_id) = app.forge_follow_request.clone().expect("follow open");
    // A panel item reseeds the fence by URL join; the unlisted
    // binding (pull/99) seeds nothing.
    app.fold_forge_follow_response(follow_id, Ok(panel_fixture()), &mut tx)
        .expect("follow folded");
    assert_eq!(app.forge_threads.get(7).expect("entry").head_sha, "def456");
    assert_eq!(app.forge_threads.get(99), None);
    // Successive items keep folding under the same id; a second
    // open never redispatches the stream.
    app.open_forge_follow(&mut tx);
    assert_eq!(sent_methods(&sent).len(), 3);
    app.fold_forge_follow_response(
        follow_id,
        Ok(serde_json::json!({
            "changeRequests": [
                { "url": "https://github.com/o/r/pull/7", "snapshot": null },
            ],
        })),
        &mut tx,
    )
    .expect("null snapshot folded");
    assert_eq!(
        app.forge_threads.get(7).expect("entry").head_sha,
        "def456",
        "a null snapshot never clears a known fence"
    );
}

#[test]
fn follow_error_marks_unavailable_and_never_reopens() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.open_forge_follow(&mut tx);
    let (_, follow_id) = app.forge_follow_request.clone().expect("follow open");
    let error = crate::runtime::RpcError::local("forgePanel/follow: unknown namespace");
    app.fold_forge_follow_response(follow_id, Err(error), &mut tx)
        .expect("error folded");
    assert!(app.forge_follow_unavailable);
    assert_eq!(app.forge_follow_request, None);
    let before = sent_methods(&sent).len();
    app.open_forge_follow(&mut tx);
    app.load_forge_threads(7, false, &mut tx);
    assert_eq!(
        sent_methods(&sent).len(),
        before + 2,
        "track + the session-scoped read dispatch; the follow never reopens"
    );
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("forgePanel/changeRequestReview")
    );
}

#[test]
fn follow_open_gates_on_session_bridge_and_phase() {
    let mut tx = Tx::default();
    // No bridge: nothing dispatches.
    let mut bare = App::default();
    bare.session.id = "s1".to_string();
    bare.phase = super::super::super::types::RuntimePhase::Ready;
    bare.open_forge_follow(&mut tx);
    assert_eq!(bare.forge_follow_request, None);
    // No session id: nothing dispatches.
    let (mut app, sent) = app_with_recording_bridge();
    app.open_forge_follow(&mut tx);
    assert!(sent.lock().expect("recording lock").is_empty());
    // Not ready: nothing dispatches.
    app.session.id = "s1".to_string();
    app.phase = super::super::super::types::RuntimePhase::Idle;
    app.open_forge_follow(&mut tx);
    assert!(sent.lock().expect("recording lock").is_empty());
    assert_eq!(app.forge_follow_request, None);
}

#[test]
fn follow_close_cancels_and_resets_activation() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.open_forge_follow(&mut tx);
    let (_, follow_id) = app.forge_follow_request.clone().expect("follow open");
    app.close_forge_follow(&mut tx);
    assert_eq!(app.forge_follow_request, None);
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
        serde_json::json!({ "id": follow_id })
    );
    // The cancel ack folds silently; foreign ids pass through.
    let cancel_id = app.forge_follow_cancel_request.expect("cancel pending");
    app.fold_forge_follow_response(cancel_id, Ok(serde_json::json!({})), &mut tx)
        .expect("cancel ack folded");
    assert_eq!(app.forge_follow_cancel_request, None);
    let foreign = app.fold_forge_follow_response(999, Ok(panel_fixture()), &mut tx);
    assert!(foreign.is_err(), "unknown ids stay for later handlers");
    // A fresh activation may open again (error state was reset).
    app.open_forge_follow(&mut tx);
    assert!(app.forge_follow_request.is_some());
}

#[test]
fn follow_stream_end_clears_watch_keeps_seeds() {
    let (mut app, _sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.open_forge_follow(&mut tx);
    let (_, follow_id) = app.forge_follow_request.clone().expect("follow open");
    app.fold_forge_follow_response(follow_id, Ok(panel_fixture()), &mut tx)
        .expect("panel folded");
    app.fold_forge_follow_response(
        follow_id,
        Ok(serde_json::json!({ "streamEnded": true })),
        &mut tx,
    )
    .expect("end folded");
    assert_eq!(app.forge_follow_request, None);
    assert!(!app.forge_follow_unavailable);
    assert_eq!(app.forge_threads.get(7).expect("entry").head_sha, "def456");
}

#[test]
fn list_dispatch_folds_into_the_per_request_cache() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, false, &mut tx);
    assert_eq!(sent_methods(&sent), ["forgePanel/reviewThreads"]);
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({
            "url": "https://github.com/o/r/pull/7", "headSha": "abc123", "fresh": false,
        })
    );
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    assert!(app.forge_threads.get(7).expect("entry").loading);
    app.fold_forge_thread_response(request, Ok(threads_fixture()), &mut tx)
        .expect("folded");
    let entry = app.forge_threads.get(7).expect("cached");
    assert!(!entry.loading);
    assert!(!entry.unavailable);
    let data = entry.data.as_ref().expect("threads cached");
    assert_eq!(data.threads.len(), 1);
    assert_eq!(data.threads[0].anchor_label(), "R3–5");
    // A foreign response id passes through untouched.
    app.forge_thread_request = Some((
        99,
        ForgeThreadOp::List {
            number: 7,
            fresh: false,
            fell_back: false,
        },
    ));
    let foreign = app.fold_forge_thread_response(100, Ok(threads_fixture()), &mut tx);
    assert!(foreign.is_err());
    assert_eq!(
        app.forge_thread_request,
        Some((
            99,
            ForgeThreadOp::List {
                number: 7,
                fresh: false,
                fell_back: false,
            }
        ))
    );
}

#[test]
fn unavailable_marks_without_touching_the_cli_path() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    // Unknown request number / missing fence: dispatch nothing.
    app.load_forge_threads(999, false, &mut tx);
    assert!(sent.lock().expect("recording lock").is_empty());
    // Host refusal folds to the typed unavailable state.
    app.load_forge_threads(7, false, &mut tx);
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    let error = crate::runtime::RpcError::local("forgePanel/review-failed: cold snapshot");
    app.fold_forge_thread_response(request, Err(error), &mut tx)
        .expect("folded");
    let entry = app.forge_threads.get(7).expect("entry");
    assert!(entry.unavailable);
    assert!(!entry.loading);
    assert_eq!(entry.data, None);
    // The CLI comment path still runs afterwards (bridge-free).
    let comment = crate::forge::comment_command(crate::forge::ForgeKind::GitHub, 7, "still works");
    assert_eq!(comment.program, "gh");
}

#[test]
fn reply_dispatches_the_reply_write_and_refreshes() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, false, &mut tx);
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    app.fold_forge_thread_response(request, Ok(threads_fixture()), &mut tx)
        .expect("folded");
    app.forge_thread_reply(7, "thread-1", "on it".into(), &mut tx);
    assert_eq!(
        sent_methods(&sent),
        ["forgePanel/reviewThreads", "forgePanel/reviewThreadWrite"]
    );
    assert_eq!(
        sent.lock().expect("recording lock")[1].2,
        serde_json::json!({
            "url": "https://github.com/o/r/pull/7",
            "write": { "headSha": "abc123", "kind": "reply", "thread": "thread-1", "body": "on it", "pending": false },
        })
    );
    let (request, _) = app.forge_thread_request.clone().expect("write dispatched");
    app.fold_forge_thread_response(request, Ok(serde_json::json!({ "ok": true })), &mut tx)
        .expect("folded");
    // A successful write refreshes the list (fresh read).
    assert_eq!(
        sent_methods(&sent),
        [
            "forgePanel/reviewThreads",
            "forgePanel/reviewThreadWrite",
            "forgePanel/reviewThreads"
        ]
    );
    assert_eq!(
        sent.lock().expect("recording lock")[2].2["fresh"],
        serde_json::json!(true)
    );
}

#[test]
fn submit_requires_changes_body_and_dispatches_the_review() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, false, &mut tx);
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    app.fold_forge_thread_response(request, Ok(threads_fixture()), &mut tx)
        .expect("folded");
    // request-changes without a body refuses without dispatching.
    app.forge_submit_review(7, "request-changes", String::new(), &mut tx);
    assert_eq!(sent_methods(&sent), ["forgePanel/reviewThreads"]);
    app.forge_submit_review(7, "approve", String::new(), &mut tx);
    assert_eq!(
        sent_methods(&sent),
        ["forgePanel/reviewThreads", "forgePanel/reviewSubmit"]
    );
    assert_eq!(
        sent.lock().expect("recording lock")[1].2,
        serde_json::json!({
            "url": "https://github.com/o/r/pull/7",
            "request": { "headSha": "abc123", "kind": "review", "event": "approve", "body": "", "comments": [] },
        })
    );
}

fn unavailable_error(code: &str) -> crate::runtime::RpcError {
    crate::runtime::RpcError {
        code: None,
        message: format!("{code}: cold snapshot"),
        data: Some(serde_json::json!({ "remoteCode": code })),
    }
}

#[test]
fn session_scoped_first_and_track_dispatches_once_per_pair() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, false, &mut tx);
    assert_eq!(
        sent_methods(&sent),
        [
            "forgePanel/follow",
            "forgePanel/track",
            "forgePanel/changeRequestReview"
        ]
    );
    // track-once: a second read for the same pair never rebinds.
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    app.fold_forge_thread_response(request, Ok(threads_fixture()), &mut tx)
        .expect("folded");
    app.load_forge_threads(7, false, &mut tx);
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("forgePanel/changeRequestReview")
    );
    assert_eq!(
        sent_methods(&sent)
            .iter()
            .filter(|method| method.as_str() == "forgePanel/track")
            .count(),
        1
    );
    let (request, _) = app.forge_thread_request.clone().expect("second read");
    app.fold_forge_thread_response(request, Ok(threads_fixture()), &mut tx)
        .expect("second read folded");
    // A session switch clears the binding set (follow reset): the new
    // session rebinds its pair before the next session-scoped read.
    app.close_forge_follow(&mut tx);
    app.session.id = "s2".to_string();
    app.load_forge_threads(7, false, &mut tx);
    let frames = sent.lock().expect("recording lock").clone();
    let tracks: Vec<&Value> = frames
        .iter()
        .filter(|(_, method, _)| method == "forgePanel/track")
        .map(|(_, _, params)| params)
        .collect();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[1]["sessionId"], serde_json::json!("s2"));
}

#[test]
fn unavailable_on_session_twin_falls_back_once_to_review_page() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, true, &mut tx);
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    app.fold_forge_thread_response(
        request,
        Err(unavailable_error("forgePanel/review-failed")),
        &mut tx,
    )
    .expect("folded");
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("forgePanel/reviewThreads")
    );
    let last = sent
        .lock()
        .expect("recording lock")
        .last()
        .expect("fallback frame")
        .clone();
    assert_eq!(
        last.2,
        serde_json::json!({
            "url": "https://github.com/o/r/pull/7", "headSha": "abc123", "fresh": true,
        })
    );
    assert!(!app.forge_threads.get(7).expect("entry").unavailable);
    assert!(app.forge_threads.get(7).expect("entry").loading);
    // The fallback answer folds into the same cache.
    let (fallback, _) = app
        .forge_thread_request
        .clone()
        .expect("fallback dispatched");
    app.fold_forge_thread_response(fallback, Ok(threads_fixture()), &mut tx)
        .expect("fallback folded");
    assert!(app.forge_threads.get(7).expect("cached").data.is_some());
    // A second unavailable (now on the review-page twin) marks the entry
    // unavailable instead of falling back again: the unavailable class
    // is keyed read-side (review-failed/stale on the twin's own errors).
    app.load_forge_threads(7, false, &mut tx);
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    app.fold_forge_thread_response(
        request,
        Err(crate::runtime::RpcError::local(
            "forgePanel/changeRequestReview: stale head",
        )),
        &mut tx,
    )
    .expect("folded");
    let (fallback, _) = app.forge_thread_request.clone().unwrap_or((
        0,
        ForgeThreadOp::List {
            number: 7,
            fresh: false,
            fell_back: false,
        },
    ));
    assert_ne!(fallback, 0, "the session twin fell back once");
    let before = sent_methods(&sent).len();
    app.fold_forge_thread_response(
        fallback,
        Err(unavailable_error("forgePanel/review-failed")),
        &mut tx,
    )
    .expect("folded");
    assert_eq!(sent_methods(&sent).len(), before);
    assert!(app.forge_threads.get(7).expect("entry").unavailable);
}

#[test]
fn concrete_write_refusal_does_not_fall_back() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_follow_bridge();
    let mut tx = Tx::default();
    app.load_forge_threads(7, false, &mut tx);
    let (request, _) = app.forge_thread_request.clone().expect("dispatched");
    app.fold_forge_thread_response(request, Ok(threads_fixture()), &mut tx)
        .expect("folded");
    app.forge_thread_reply(7, "thread-1", "on it".into(), &mut tx);
    assert_eq!(
        sent_methods(&sent).last().map(String::as_str),
        Some("forgePanel/changeRequestReviewWrite")
    );
    let last = sent
        .lock()
        .expect("recording lock")
        .last()
        .expect("write frame")
        .clone();
    assert_eq!(last.2["sessionId"], serde_json::json!("s1"));
    let (request, _) = app.forge_thread_request.clone().expect("write dispatched");
    let before = sent_methods(&sent).len();
    app.fold_forge_thread_response(
        request,
        Err(crate::runtime::RpcError {
            code: None,
            message: "forgePanel/changeRequestReviewWrite: denied".to_string(),
            data: Some(serde_json::json!({
                "remoteCode": "forgePanel/changeRequestReviewWrite",
            })),
        }),
        &mut tx,
    )
    .expect("folded");
    assert_eq!(
        sent_methods(&sent).len(),
        before,
        "a concrete refusal never dispatches the review-page twin"
    );
    assert!(app.forge_threads.get(7).expect("entry").unavailable);
}
