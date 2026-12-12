//! Side-conversation action: fork the source session through the
//! `sidechat/fork` wire and open the returned child as a normal session
//! tab. The Host selects the cut point at the source's latest stored
//! event; this module only dispatches, folds the response, and opens
//! the child through the existing pending-session path.

use rune::Tx;
use serde_json::Value;

use super::App;

/// Parse the child session id out of a `sidechat/fork` result value
/// (`{sessionId}`). Returns `None` for a missing or empty id.
pub(crate) fn parse_sidechat_fork(value: &Value) -> Option<String> {
    value
        .get("sessionId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}

/// Extract a structured remote code (`data.remoteCode`) from a fork
/// failure, when the remote backend attached one.
fn remote_code(error: &crate::runtime::RpcError) -> Option<&str> {
    error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .and_then(Value::as_str)
}

impl App {
    /// Whether the Side conversation menu action is enabled for one
    /// session row: the session must exist, the runtime must be ready,
    /// and the session must not be writer-held on a remote host.
    pub(crate) fn sidechat_fork_enabled(&self, id: &str) -> bool {
        !id.is_empty()
            && self.phase.is_ready()
            && !self.session_held(id)
            && (id == self.session.id
                || self.saved.iter().any(|session| session.id == id)
                || self.history.iter().any(|summary| summary.id == id))
    }

    /// Fork one session into a side conversation and prepare to open
    /// the child. Refusals (empty id, not ready, held, unknown session,
    /// no bridge, or a fork already in flight) dispatch nothing and
    /// leave the draft and session untouched.
    pub fn sidechat_fork_by_id(&mut self, id: &str, tx: &mut Tx) {
        if id.is_empty() {
            self.notify(crate::t!("notify.sidechat.no_session"), tx);
            return;
        }
        if !self.phase.is_ready() {
            self.notify(crate::t!("notify.sidechat.unavailable"), tx);
            return;
        }
        if self.block_if_held(id, tx) {
            return;
        }
        if !self.sidechat_fork_enabled(id) {
            self.notify(crate::t!("notify.sidechat.unavailable"), tx);
            return;
        }
        if self.sidechat_fork_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.sidechat.unavailable"), tx);
            return;
        };
        self.sidechat_fork_request = Some((bridge.sidechat_fork(id), id.to_string()));
        self.notify(crate::t!("notify.sidechat.forking"), tx);
        tx.instant();
    }

    /// Fold one `sidechat/fork` response. Returns `Err(result)`
    /// untouched when the id belongs to another request, mirroring
    /// [`App::fold_speech_response`]. On success the child opens through
    /// the pending-session path (history scan or saved tab); a
    /// workspace-attach failure still opens the published child, like
    /// the Web client. Other failures notify and touch nothing.
    pub(super) fn fold_sidechat_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        let Some((request, ref _source)) = self.sidechat_fork_request else {
            return Err(result);
        };
        if request != id {
            return Err(result);
        }
        self.sidechat_fork_request.take();
        match result {
            Ok(value) => match parse_sidechat_fork(&value) {
                Some(child) => {
                    self.pending_session = Some(child);
                    self.start_history();
                    self.try_open_pending_session();
                    self.notify(crate::t!("notify.sidechat.created"), tx);
                }
                None => self.notify(crate::t!("notify.sidechat.no_session"), tx),
            },
            Err(error) => match remote_code(&error) {
                Some("session/fork-unavailable") => {
                    self.notify(crate::t!("notify.sidechat.no_turn"), tx)
                }
                Some("session/workspace-attach-failed") => {
                    if let Some(child) = error
                        .data
                        .as_ref()
                        .and_then(|data| data.get("sessionId"))
                        .and_then(Value::as_str)
                    {
                        self.pending_session = Some(child.to_string());
                        self.start_history();
                        self.try_open_pending_session();
                    }
                    self.notify(crate::t!("notify.sidechat.created"), tx);
                }
                _ => self.notify(crate::t!("notify.error.sidechat_fork", error = error), tx),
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
        let backend = RecordingBackend { sent: sent.clone() };
        let (_tx, rx) = std::sync::mpsc::channel();
        let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
        let app = App {
            bridge: Some(bridge),
            phase: super::super::types::RuntimePhase::Ready,
            ..Default::default()
        };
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
    fn parses_fork_result_fixture() {
        assert_eq!(
            parse_sidechat_fork(&serde_json::json!({ "sessionId": "session-child-1" })).as_deref(),
            Some("session-child-1")
        );
        assert_eq!(parse_sidechat_fork(&serde_json::json!({})), None);
        assert_eq!(
            parse_sidechat_fork(&serde_json::json!({ "sessionId": "" })),
            None
        );
        assert_eq!(
            parse_sidechat_fork(&serde_json::json!({ "sessionId": 7 })),
            None
        );
    }

    #[test]
    fn fork_without_bridge_or_session_dispatches_nothing() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        // No bridge: the ready, known session still refuses silently of dispatch.
        let mut app = App {
            phase: super::super::types::RuntimePhase::Ready,
            ..Default::default()
        };
        app.session.id = "s1".into();
        let mut tx = Tx::default();
        app.sidechat_fork_by_id("s1", &mut tx);
        assert_eq!(app.sidechat_fork_request, None);
        assert!(app.toast.is_some());

        // Bridge present but unknown session, empty id, not-ready phase,
        // and held session all dispatch nothing.
        let (mut app, sent) = app_with_recording_bridge();
        app.session.id = "s1".into();
        app.sidechat_fork_by_id("missing", &mut tx);
        app.sidechat_fork_by_id("", &mut tx);
        assert!(sent.lock().expect("recording lock").is_empty());
        assert_eq!(app.sidechat_fork_request, None);

        app.phase = super::super::types::RuntimePhase::Idle;
        app.sidechat_fork_by_id("s1", &mut tx);
        assert!(sent.lock().expect("recording lock").is_empty());

        app.phase = super::super::types::RuntimePhase::Ready;
        app.held_sessions = vec!["s1".to_string()];
        app.sidechat_fork_by_id("s1", &mut tx);
        assert!(sent.lock().expect("recording lock").is_empty());
        assert_eq!(app.sidechat_fork_request, None);
    }

    #[test]
    fn fork_dispatches_and_fold_opens_child_pending() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        app.session.id = "s1".into();
        app.draft = rune::TextEdit::new("keep me");
        let mut tx = Tx::default();
        app.sidechat_fork_by_id("s1", &mut tx);
        let (request, source) = app.sidechat_fork_request.clone().expect("fork dispatched");
        assert_eq!(source, "s1");
        assert_eq!(sent_methods(&sent), ["sidechat/fork"]);
        assert_eq!(
            sent.lock().expect("recording lock")[0].2,
            serde_json::json!({ "sessionId": "s1" })
        );
        // A second fork while one is in flight dispatches nothing.
        app.sidechat_fork_by_id("s1", &mut tx);
        assert_eq!(sent_methods(&sent), ["sidechat/fork"]);

        app.handle_session_response(
            request,
            Ok(serde_json::json!({ "sessionId": "child-1" })),
            &mut tx,
        );
        assert_eq!(app.sidechat_fork_request, None);
        assert_eq!(app.pending_session.as_deref(), Some("child-1"));
        assert_eq!(
            app.session.id, "s1",
            "source stays current until the child opens"
        );
        assert_eq!(app.draft.text, "keep me");
    }

    #[test]
    fn fork_error_paths_notify_without_opening() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, _sent) = app_with_recording_bridge();
        app.session.id = "s1".into();
        let mut tx = Tx::default();

        // fork-unavailable: typed no-turn notice, nothing opens.
        app.sidechat_fork_by_id("s1", &mut tx);
        let (request, _) = app.sidechat_fork_request.clone().expect("dispatched");
        let mut error = crate::runtime::RpcError::local("session/fork-unavailable: no turn");
        error.data = Some(serde_json::json!({ "remoteCode": "session/fork-unavailable" }));
        app.handle_session_response(request, Err(error), &mut tx);
        assert_eq!(app.sidechat_fork_request, None);
        assert_eq!(app.pending_session, None);
        assert_eq!(app.session.id, "s1");
        assert!(app.toast.is_some());

        // workspace-attach-failed: the published child still opens.
        app.sidechat_fork_by_id("s1", &mut tx);
        let (request, _) = app.sidechat_fork_request.clone().expect("dispatched");
        let mut error =
            crate::runtime::RpcError::local("session/workspace-attach-failed: no attach");
        error.data = Some(serde_json::json!({
            "remoteCode": "session/workspace-attach-failed",
            "sessionId": "child-attach",
        }));
        app.handle_session_response(request, Err(error), &mut tx);
        assert_eq!(app.sidechat_fork_request, None);
        assert_eq!(app.pending_session.as_deref(), Some("child-attach"));

        // A foreign response id passes through untouched.
        app.sidechat_fork_request = Some((99, "s1".to_string()));
        let foreign = app.fold_sidechat_response(
            100,
            Ok(serde_json::json!({ "sessionId": "child-x" })),
            &mut tx,
        );
        assert!(foreign.is_err());
        assert_eq!(app.sidechat_fork_request, Some((99, "s1".to_string())));
    }
}
