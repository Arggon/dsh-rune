//! Remote forge review-thread actions and response fold.
//!
//! Dispatches the review-page twins (`forgePanel/reviewThreads`,
//! `forgePanel/reviewThreadWrite`, `forgePanel/reviewSubmit`) through
//! the Bridge and folds each response back into the per-request
//! thread cache (`App::forge_threads`) and keeps the head-sha fences
//! warm through the `forgePanel/follow` panel-state stream.
//!
//! The head-sha fence comes from the CLI listing seed, the last
//! successful host read, or a follow item — never fabricated. The
//! review-page reads require a warm host snapshot, and no unary call
//! warms one, so the first thread request for the active session
//! lazily opens `forgePanel/follow` (flat `{sessionId}` args per the
//! generated remote-client table): opening it registers the host's
//! `forge.watch(ref, …, {maxAgeMs})` per bound change request, and
//! each panel item's `changeRequests[].snapshot.headSha` reseeds the
//! matching fence ([`seed_follow_fences`]). A cold or absent host
//! still answers a typed failure, which marks the entry unavailable
//! and leaves the CLI comment path as the fallback. Local sessions
//! without the namespace fail the same way: the gateway answers
//! typed-unsupported/unknown-namespace, never a hang.
//!
//! Stream precedent is the mods band (`claudeCodeMods/watchBand`):
//! items fold as successive `Event::Response`s under the Bridge id,
//! cancellation rides the generic `readAloud/cancel` intercept, a
//! stream error marks the surface unavailable for this session
//! activation (never reopened — one open per activation), and foreign
//! ids pass through untouched to later handlers.

use rune::{TextEdit, Tx};
use serde_json::Value;

use crate::forge::threads::{
    ThreadEntry, parse_panel_state, parse_review_data, parse_submit_outcome, parse_write_outcome,
    reply_write, resolve_write, submit_review_request,
};

use super::super::App;

/// What one in-flight forge thread request was for, so its response
/// folds into the right cache entry and refreshes after mutations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ForgeThreadOp {
    /// Thread list read for `number`.
    List { number: u64 },
    /// Thread write (reply/resolve) for `number`; refresh after success.
    Write { number: u64 },
    /// Review submission for `number`; refresh after success.
    Submit { number: u64 },
}

impl App {
    /// Seed thread fences from the freshly loaded pull-request list
    /// (`headRefOid`/`sha` per row), so the threads section can read
    /// without fabricating a head commit.
    pub(crate) fn seed_forge_thread_heads(&mut self) {
        let Some(prs) = self.pull_requests.clone() else {
            return;
        };
        for pr in &prs {
            self.forge_threads.seed_head(pr.number, &pr.head_sha);
        }
    }

    /// Cached thread entry for one request, including its fence.
    pub(crate) fn forge_thread_entry(&self, number: u64) -> Option<&ThreadEntry> {
        self.forge_threads.get(number)
    }

    /// Open the forge follow stream for the active session, unless one
    /// is already open or already errored for this activation.
    /// Refuses locally without a ready runtime, a bridge, or a session
    /// id — a local session never spams opens, and the typed
    /// unsupported/unknown-namespace answer marks it unavailable for
    /// good (one open per session activation, no retry loop).
    pub(crate) fn open_forge_follow(&mut self, tx: &mut Tx) {
        if self.forge_follow_request.is_some() || self.forge_follow_unavailable {
            return;
        }
        if !self.phase.is_ready() {
            return;
        }
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        let request = bridge.forge_panel_follow(&session_id);
        self.forge_follow_request = Some((session_id, request));
        tx.instant();
    }

    /// Cancel the open follow stream and reset its activation state
    /// (session switch/new session, mirroring the mods band). The
    /// cancel rides the generic stream-cancel shim; the pending cancel
    /// id is kept so its own ack folds silently instead of surfacing.
    pub(crate) fn close_forge_follow(&mut self, tx: &mut Tx) {
        if let Some((_, id)) = self.forge_follow_request.take()
            && let Some(bridge) = &self.bridge
        {
            self.forge_follow_cancel_request = Some(bridge.read_aloud_cancel(id));
        }
        self.forge_follow_unavailable = false;
        tx.instant();
    }

    /// Reseed thread fences from one follow panel item. Bindings join
    /// CLI listing rows by URL string equality (no normalization: the
    /// host records the binding URL as first recorded and `gh`/`glab`
    /// spell the same page URL, so an exact match is the honest join;
    /// a missed join simply leaves the CLI-seeded fence). Panels for
    /// a non-active session drop.
    fn seed_follow_fences(&mut self, panel: &Value) {
        if self
            .forge_follow_request
            .as_ref()
            .is_none_or(|(bound, _)| *bound != self.session.id)
        {
            return;
        }
        for (url, head_sha) in parse_panel_state(panel) {
            if let Some(pr) = self
                .pull_requests
                .as_ref()
                .and_then(|prs| prs.iter().find(|pr| pr.url == url))
            {
                let number = pr.number;
                self.forge_threads.seed_head(number, &head_sha);
            }
        }
    }

    /// Fold one follow-stream / follow-cancel response. Panel items
    /// seed fences; `{streamEnded: true}` (host half-close) clears the
    /// watch id only, keeping those seeds; any stream error marks the
    /// follow unavailable for this activation (no reopen). Foreign ids
    /// pass through untouched.
    pub(crate) fn fold_forge_follow_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.forge_follow_cancel_request {
            self.forge_follow_cancel_request = None;
            tx.instant();
            return Ok(());
        }
        if self
            .forge_follow_request
            .as_ref()
            .is_none_or(|(_, request)| *request != id)
        {
            return Err(result);
        }
        match result {
            Ok(value) => {
                if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                    self.forge_follow_request = None;
                } else {
                    self.seed_follow_fences(&value);
                }
            }
            Err(_) => {
                self.forge_follow_request = None;
                self.forge_follow_unavailable = true;
            }
        }
        tx.instant();
        Ok(())
    }

    /// URL of one listed request, from the CLI listing.
    fn forge_request_url(&self, number: u64) -> Option<String> {
        self.pull_requests
            .as_ref()?
            .iter()
            .find(|pr| pr.number == number)
            .map(|pr| pr.url.clone())
            .filter(|url| !url.is_empty())
    }

    /// Whether a Remote thread action can dispatch for one request:
    /// runtime ready, a bridge present, a URL and a head-sha fence
    /// known. Anything else leaves the CLI path untouched.
    fn forge_thread_dispatchable(&self, number: u64) -> bool {
        self.phase.is_ready()
            && self.bridge.is_some()
            && self.forge_request_url(number).is_some()
            && self
                .forge_threads
                .get(number)
                .is_some_and(|entry| !entry.head_sha.is_empty())
    }

    /// Load (or reload, with `fresh`) the Remote review threads of one
    /// pull/merge request. Refusals (cold host, absent namespace, one
    /// already in flight) dispatch nothing and leave the CLI fallback
    /// untouched; a typed unavailable state is marked by the fold.
    pub fn load_forge_threads(&mut self, number: u64, fresh: bool, tx: &mut Tx) {
        self.seed_forge_thread_heads();
        // First threads use for this session opens the follow stream so
        // its polls warm the host snapshot ahead of the fence-gated read
        // below (and keep later fences current); the read itself still
        // needs a known fence, so a cold first click stays on the CLI
        // path until a panel item or the listing seeds one.
        self.open_forge_follow(tx);
        if !self.forge_thread_dispatchable(number) {
            return;
        }
        if self
            .forge_threads
            .get(number)
            .is_some_and(|entry| entry.loading)
        {
            return;
        }
        let (Some(url), Some(head_sha)) = (
            self.forge_request_url(number),
            self.forge_threads
                .get(number)
                .map(|entry| entry.head_sha.clone()),
        ) else {
            return;
        };
        let Some(bridge) = &self.bridge else {
            return;
        };
        let request = bridge.forge_review_threads(&url, &head_sha, fresh);
        self.forge_threads.entry(number).loading = true;
        self.forge_thread_request = Some((request, ForgeThreadOp::List { number }));
        tx.instant();
    }

    /// Reply to one thread through the wire. `pending` joins the
    /// signed-in user's pending review when one exists; otherwise the
    /// reply publishes at once. Refusals dispatch nothing.
    pub fn forge_thread_reply(&mut self, number: u64, thread_id: &str, body: String, tx: &mut Tx) {
        if body.trim().is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let Some((url, head_sha, pending)) = self.forge_write_context(number) else {
            return;
        };
        let Some(bridge) = &self.bridge else {
            return;
        };
        let write = reply_write(&head_sha, thread_id, &body, pending);
        let request = bridge.forge_review_thread_write(&url, &write);
        self.forge_thread_request = Some((request, ForgeThreadOp::Write { number }));
        tx.instant();
    }

    /// Resolve or unresolve one thread through the wire.
    pub fn forge_thread_resolve(
        &mut self,
        number: u64,
        thread_id: &str,
        resolved: bool,
        tx: &mut Tx,
    ) {
        let Some((url, head_sha, _)) = self.forge_write_context(number) else {
            return;
        };
        let Some(bridge) = &self.bridge else {
            return;
        };
        let write = resolve_write(&head_sha, thread_id, resolved);
        let request = bridge.forge_review_thread_write(&url, &write);
        self.forge_thread_request = Some((request, ForgeThreadOp::Write { number }));
        tx.instant();
    }

    /// Submit one completed review (comment/approve/request-changes
    /// with a summary body, no inline line comments) through the wire.
    /// The caller two-step arms first; this runs only after the second
    /// tap. Refusals dispatch nothing.
    pub fn forge_submit_review(&mut self, number: u64, event: &str, body: String, tx: &mut Tx) {
        if event == "request-changes" && body.trim().is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let Some((url, head_sha, _)) = self.forge_write_context(number) else {
            return;
        };
        let Some(bridge) = &self.bridge else {
            return;
        };
        let request = submit_review_request(&head_sha, event, &body);
        let id = bridge.forge_review_submit(&url, &request);
        self.forge_thread_request = Some((id, ForgeThreadOp::Submit { number }));
        tx.instant();
    }

    /// (url, head-sha fence, has-pending-review) for a thread write.
    fn forge_write_context(&self, number: u64) -> Option<(String, String, bool)> {
        if !self.phase.is_ready() || self.bridge.is_none() {
            return None;
        }
        let entry = self.forge_threads.get(number)?;
        if entry.head_sha.is_empty() {
            return None;
        }
        let pending = entry
            .data
            .as_ref()
            .is_some_and(|data| data.pending_review.is_some());
        Some((
            self.forge_request_url(number)?,
            entry.head_sha.clone(),
            pending,
        ))
    }

    /// Fold one forge thread response. Returns `Err(result)` untouched
    /// when the id belongs to another request, mirroring
    /// [`App::fold_sidechat_response`]. A failed list marks the entry
    /// unavailable (typed degradation; the CLI path is unaffected); a
    /// successful write/submit refreshes the thread list.
    pub(crate) fn fold_forge_thread_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        let Some((request, ref op)) = self.forge_thread_request else {
            return Err(result);
        };
        if request != id {
            return Err(result);
        }
        let op = op.clone();
        self.forge_thread_request.take();
        match op {
            ForgeThreadOp::List { number } => match result {
                Ok(value) => match parse_review_data(&value) {
                    Some(data) => self.forge_threads.store(number, data),
                    None => self.forge_threads.mark_unavailable(number),
                },
                Err(_) => self.forge_threads.mark_unavailable(number),
            },
            ForgeThreadOp::Write { number } => match result {
                Ok(value) => match parse_write_outcome(&value) {
                    Ok(()) => {
                        self.notify(crate::t!("notify.forge_thread_done"), tx);
                        self.load_forge_threads(number, true, tx);
                    }
                    Err(message) => {
                        self.forge_threads.mark_unavailable(number);
                        self.notify(crate::t!("notify.error.forge_thread", error = message), tx);
                    }
                },
                Err(error) => {
                    self.forge_threads.mark_unavailable(number);
                    self.notify(crate::t!("notify.error.forge_thread", error = error), tx);
                }
            },
            ForgeThreadOp::Submit { number } => match result {
                Ok(value) => match parse_submit_outcome(&value) {
                    Ok(_) => {
                        self.pr_review_body = TextEdit::new("");
                        self.notify(crate::t!("notify.pr_review_submitted"), tx);
                        self.load_forge_threads(number, true, tx);
                        self.load_pull_requests();
                    }
                    Err(message) => {
                        self.forge_threads.mark_unavailable(number);
                        self.notify(crate::t!("notify.error.forge_thread", error = message), tx);
                    }
                },
                Err(error) => {
                    self.forge_threads.mark_unavailable(number);
                    self.notify(crate::t!("notify.error.forge_thread", error = error), tx);
                }
            },
        }
        tx.instant();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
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
        let bridge = crate::runtime::Bridge::from_backend(
            Box::new(RecordingBackend { sent: sent.clone() }),
            rx,
        );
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
        // The lazy follow opens ahead of the fence-gated read.
        assert_eq!(
            sent_methods(&sent),
            ["forgePanel/follow", "forgePanel/reviewThreads"]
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
        assert_eq!(sent_methods(&sent).len(), 2);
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
            before + 1,
            "only the thread read dispatches; the follow never reopens"
        );
        assert_eq!(
            sent_methods(&sent).last().map(String::as_str),
            Some("forgePanel/reviewThreads")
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
        app.forge_thread_request = Some((99, ForgeThreadOp::List { number: 7 }));
        let foreign = app.fold_forge_thread_response(100, Ok(threads_fixture()), &mut tx);
        assert!(foreign.is_err());
        assert_eq!(
            app.forge_thread_request,
            Some((99, ForgeThreadOp::List { number: 7 }))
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
        let comment =
            crate::forge::comment_command(crate::forge::ForgeKind::GitHub, 7, "still works");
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
}
