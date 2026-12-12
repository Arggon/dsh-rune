//! Side-conversation action: fork the source session through the
//! `sidechat/fork` wire and open the returned child as a normal session
//! tab. The Host selects the cut point at the source's latest stored
//! event; this module only dispatches, folds the response, and opens
//! the child through the existing pending-session path.
//!
//! On a successful fork the child is also registered on the source
//! session's in-memory side-children list (the same list the
//! `plugin:client-ui-sidechat/forked` record fold maintains), so the
//! inspector section shows it before the next log reload, and the
//! child is renamed with the next fork number, mirroring the Web
//! client's `control.ts`.

use std::collections::HashSet;

use rune::Tx;
use serde_json::Value;

use super::App;
use crate::model::session::SideChild;

/// Parse the child session id out of a `sidechat/fork` result value
/// (`{sessionId}`). Returns `None` for a missing or empty id.
pub(crate) fn parse_sidechat_fork(value: &Value) -> Option<String> {
    value
        .get("sessionId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}

/// Current Unix time in milliseconds (the local `childCreatedAt`).
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// Increment a trailing fork number while preserving half-width or
/// full-width parentheses; an unnumbered title starts at ` (1)`.
/// Mirrors Web `control.ts` `incrementedTitle`, including its
/// arbitrary-precision increment (string carry, no overflow).
fn incremented_title(title: &str) -> String {
    fn split_numbered(title: &str, open: char, close: char) -> Option<(&str, &str)> {
        let inner = title.strip_suffix(close)?;
        let pos = inner.rfind(open)?;
        let digits = &inner[pos + open.len_utf8()..];
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .then_some((&inner[..pos], digits))
    }
    fn increment_digits(digits: &str) -> String {
        let mut bytes: Vec<u8> = digits.bytes().collect();
        let mut index = bytes.len();
        loop {
            if index == 0 {
                bytes.insert(0, b'1');
                break;
            }
            index -= 1;
            if bytes[index] == b'9' {
                bytes[index] = b'0';
            } else {
                bytes[index] += 1;
                break;
            }
        }
        String::from_utf8(bytes).expect("digit bytes are ASCII")
    }
    if let Some((prefix, digits)) = split_numbered(title, '(', ')') {
        return format!("{prefix}({})", increment_digits(digits));
    }
    if let Some((prefix, digits)) = split_numbered(title, '（', '）') {
        return format!("{prefix}（{}）", increment_digits(digits));
    }
    format!("{title} (1)")
}

/// Increment the fork number until the candidate is not taken, as the
/// ordinary fork numbers its child (Web `control.ts`).
pub(crate) fn increased_fork_title(title: &str, taken: &HashSet<&str>) -> String {
    let mut next = incremented_title(title);
    while taken.contains(next.as_str()) {
        next = incremented_title(&next);
    }
    next
}

/// Push `entry` onto `children` unless the child is already listed
/// (first record wins, as in the Host fold).
fn register_side_child(children: &mut Vec<SideChild>, entry: SideChild) {
    if !children.iter().any(|child| child.id == entry.id) {
        children.push(entry);
    }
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
    /// Side conversations forked from the current session, in
    /// creation order: the `plugin:client-ui-sidechat/forked` record
    /// fold plus children registered locally by [`Self::register_forked_child`]
    /// during this run (the same list). Empty hides the section.
    pub(crate) fn sidechat_children(&self) -> &[SideChild] {
        &self.session.side_children
    }

    /// Open one side conversation of the current session as a normal
    /// session tab, through the existing pending-session path (the
    /// same one the fork fold uses).
    pub(crate) fn open_sidechat_child(&mut self, id: &str) {
        self.pending_session = Some(id.to_string());
        self.start_history();
        self.try_open_pending_session();
        self.view = super::View::Session;
    }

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

    /// Best known title for a session id: the current session, a saved
    /// tab, or the latest history summary.
    fn sidechat_session_title(&self, id: &str) -> Option<String> {
        if self.session.id == id && !self.session.title.is_empty() {
            return Some(self.session.title.clone());
        }
        if let Some(saved) = self.saved.iter().find(|session| session.id == id)
            && !saved.title.is_empty()
        {
            return Some(saved.title.clone());
        }
        self.history
            .iter()
            .find(|summary| summary.id == id)
            .map(|summary| summary.title.clone())
            .filter(|title| !title.is_empty())
    }

    /// Register a just-forked child on its source session's in-memory
    /// side-children list, so the inspector section shows it before
    /// the next log reload (the Host record fold maintains the same
    /// list). A source held only in history has no in-memory session
    /// to update; the fold picks the record up on its next open.
    fn register_forked_child(&mut self, source: &str, child: &str) {
        let entry = SideChild {
            id: child.to_string(),
            created_at: now_ms(),
        };
        if self.session.id == source {
            register_side_child(&mut self.session.side_children, entry);
        } else if let Some(saved) = self.saved.iter_mut().find(|session| session.id == source) {
            register_side_child(&mut saved.side_children, entry);
        }
    }

    /// Number the child's title after the source's, skipping numbers
    /// the known titles already use, and dispatch the rename (Web
    /// `control.ts`). The response is not tracked: Rune's response
    /// fallthrough ignores it, and a refused rename leaves the child
    /// with its inherited title — the child still opens either way.
    fn rename_forked_child(&self, source: &str, child: &str) {
        let Some(source_title) = self.sidechat_session_title(source) else {
            return;
        };
        let taken: HashSet<&str> = std::iter::once(self.session.title.as_str())
            .chain(self.saved.iter().map(|session| session.title.as_str()))
            .chain(self.history.iter().map(|summary| summary.title.as_str()))
            .filter(|title| !title.is_empty())
            .collect();
        let title = increased_fork_title(&source_title, &taken);
        if let Some(bridge) = &self.bridge {
            bridge.rename_session(child, &title);
        }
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
        let Some((request, ref source)) = self.sidechat_fork_request else {
            return Err(result);
        };
        if request != id {
            return Err(result);
        }
        let source = source.clone();
        self.sidechat_fork_request.take();
        match result {
            Ok(value) => match parse_sidechat_fork(&value) {
                Some(child) => {
                    self.register_forked_child(&source, &child);
                    self.rename_forked_child(&source, &child);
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
                        let child = child.to_string();
                        self.register_forked_child(&source, &child);
                        self.rename_forked_child(&source, &child);
                        self.pending_session = Some(child);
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

    #[test]
    fn fork_numbering_mirrors_web_control() {
        let none: HashSet<&str> = HashSet::new();
        assert_eq!(increased_fork_title("Chat", &none), "Chat (1)");
        assert_eq!(increased_fork_title("Chat (1)", &none), "Chat (2)");
        assert_eq!(increased_fork_title("Chat (9)", &none), "Chat (10)");
        assert_eq!(increased_fork_title("Chat（2）", &none), "Chat（3）");
        assert_eq!(
            increased_fork_title("Chat (99999999999999999999999)", &none),
            "Chat (100000000000000000000000)",
            "arbitrary-precision increment, no overflow"
        );
        assert_eq!(
            increased_fork_title("Chat (x)", &none),
            "Chat (x) (1)",
            "a non-numeric suffix is not a fork number"
        );
        let taken: HashSet<&str> = ["Chat (1)", "Chat (2)"].into_iter().collect();
        assert_eq!(increased_fork_title("Chat", &taken), "Chat (3)");
    }

    #[test]
    fn fork_fold_registers_child_and_renames_it() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        app.session.id = "s1".into();
        app.session.title = "Chat".into();
        let mut tx = Tx::default();
        app.sidechat_fork_by_id("s1", &mut tx);
        let (request, _) = app.sidechat_fork_request.clone().expect("dispatched");
        app.handle_session_response(
            request,
            Ok(serde_json::json!({ "sessionId": "child-1" })),
            &mut tx,
        );
        // Local registration: the source session lists the child at once.
        assert_eq!(app.sidechat_children().len(), 1);
        assert_eq!(app.sidechat_children()[0].id, "child-1");
        assert!(app.sidechat_children()[0].created_at > 0);
        // Numbered rename dispatched after the source title.
        assert_eq!(sent_methods(&sent), ["sidechat/fork", "session/rename"]);
        assert_eq!(
            sent.lock().expect("recording lock")[1].2,
            serde_json::json!({ "sessionId": "child-1", "title": "Chat (1)" })
        );
        // A second fork of the same child registers only once.
        app.register_forked_child("s1", "child-1");
        assert_eq!(app.sidechat_children().len(), 1);
    }

    #[test]
    fn registration_targets_the_saved_source_session() {
        let mut app = App::default();
        app.session.id = "current".into();
        let mut saved = crate::model::Session::new("s1", "/work");
        saved.id = "s1".into();
        app.saved = vec![saved];
        // Current-session source.
        app.register_forked_child("current", "child-c");
        assert_eq!(
            app.session
                .side_children
                .iter()
                .map(|child| child.id.as_str())
                .collect::<Vec<_>>(),
            ["child-c"]
        );
        // Saved-session source.
        app.register_forked_child("s1", "child-s");
        assert_eq!(app.saved[0].side_children.len(), 1);
        assert_eq!(app.saved[0].side_children[0].id, "child-s");
        // History-only source: nothing in memory to update; the record
        // fold covers it on next open.
        app.register_forked_child("history-only", "child-h");
        assert_eq!(app.session.side_children.len(), 1);
        assert_eq!(app.saved[0].side_children.len(), 1);
    }
}
