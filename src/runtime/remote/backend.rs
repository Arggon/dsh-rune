//! RemoteBackend: the Backend that speaks the Host gateway protocol.
//!
//! initialize opens the mux socket and the $events stream and synthesizes
//! Ready from its ready frame. dispatch translates Bridge methods through
//! mapping::plan: unary calls run on a thread each (dispatch never blocks
//! the UI), prompts compose preset selection when asked, resume opens a
//! session/follow stream and answers after its snapshot lands. respond
//! posts $events/result for pending waterfalls. shutdown only disconnects;
//! it never asks the host to shut down.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::super::backend::{Backend, Route};
use super::events::{DownlinkFrame, next_outcome, parse_downlink};
use super::mux::{MuxHandle, ServerFrame, new_stream_id, open_frame, parse_server_frame};
use super::read_aloud_stream::StreamOutcome;
#[cfg(test)]
use super::rpc::UnaryError;
use super::rpc::{agent, post_unary};
use crate::runtime::protocol::RpcError;
use crate::runtime::{Event, RpcId};

/// How long initialize waits for the $events ready frame.
const READY_TIMEOUT: Duration = Duration::from_secs(10);
/// How long resume waits for the follow opening snapshot.
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(15);
/// Poll interval for ready/snapshot waits.
const POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PendingKind {
    Approval,
    Question,
}

#[derive(Debug, Clone)]
struct Pending {
    kind: PendingKind,
    request_id: String,
}

/// Shared state behind the trait object; cloned into every worker thread.
pub(super) struct RemoteInner {
    pub(super) origin: String,
    pub(super) cookie_pair: String,
    agent: ureq::Agent,
    agent_long_timeout: ureq::Agent,
    #[allow(dead_code)]
    route: Route,
    events: Sender<Event>,
    wake: Arc<dyn Fn() + Send + Sync>,
    mux: Mutex<Option<MuxHandle>>,
    client_id: Mutex<Option<String>>,
    events_stream_id: Mutex<Option<String>>,
    events_error: Mutex<Option<String>>,
    capabilities: Mutex<(bool, bool)>,
    pending: Mutex<HashMap<String, Pending>>,
    follows: Mutex<HashMap<String, String>>,
    watch_waiters: Mutex<HashMap<String, std::sync::mpsc::Sender<Result<Value, String>>>>,
    follow_by_session: Mutex<HashMap<String, String>>,
    active_session: Mutex<Option<String>>,
    pub(super) snapshot_seen: Mutex<HashSet<String>>,
    follow_errors: Mutex<HashMap<String, String>>,
    pub(super) follow_cursors: Mutex<HashMap<String, i64>>,
    pub(super) read_aloud_streams: Mutex<HashMap<String, std::sync::mpsc::Sender<StreamOutcome>>>,
    /// Open streams by Bridge request id, for `readAloud/cancel`.
    pub(super) stream_cancels: Mutex<HashMap<u64, String>>,
    shutting_down: AtomicBool,
    silent_close: AtomicBool,
    disconnected: AtomicBool,
}

/// The gateway backend. Construct with start, then hand to Bridge.
pub(crate) struct RemoteBackend {
    inner: Arc<RemoteInner>,
}

impl RemoteBackend {
    /// Create the backend and its event receiver. Connecting is deferred to
    /// initialize, mirroring the stdio spawn/initialize split.
    pub(crate) fn start(
        origin: String,
        cookie_pair: String,
        route: Route,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> (Self, Receiver<Event>) {
        let (tx, rx) = channel::<Event>();
        let inner = Arc::new(RemoteInner {
            origin,
            cookie_pair,
            agent: agent(Duration::from_secs(30)),
            agent_long_timeout: agent(Duration::from_secs(600)),
            route,
            events: tx,
            wake,
            mux: Mutex::new(None),
            client_id: Mutex::new(None),
            events_stream_id: Mutex::new(None),
            events_error: Mutex::new(None),
            capabilities: Mutex::new((true, true)),
            pending: Mutex::new(HashMap::new()),
            follows: Mutex::new(HashMap::new()),
            watch_waiters: Mutex::new(HashMap::new()),
            follow_by_session: Mutex::new(HashMap::new()),
            active_session: Mutex::new(None),
            snapshot_seen: Mutex::new(HashSet::new()),
            follow_errors: Mutex::new(HashMap::new()),
            follow_cursors: Mutex::new(HashMap::new()),
            read_aloud_streams: Mutex::new(HashMap::new()),
            stream_cancels: Mutex::new(HashMap::new()),
            shutting_down: AtomicBool::new(false),
            silent_close: AtomicBool::new(false),
            disconnected: AtomicBool::new(false),
        });
        (Self { inner }, rx)
    }
}

impl Backend for RemoteBackend {
    fn dispatch(&self, id: u64, method: &str, params: Value) {
        self.inner.dispatch(id, method, params);
    }

    fn respond(&self, id: RpcId, result: Value) {
        self.inner.respond(id, result);
    }

    fn initialize(&self, id: u64, approval_requests: bool, user_questions: bool) {
        self.inner.initialize(id, approval_requests, user_questions);
    }

    fn shutdown(&self, _id: u64) {
        self.inner.shutdown();
    }
}

impl RemoteInner {
    pub(super) fn emit(&self, event: Event) {
        if self.events.send(event).is_ok() {
            (self.wake)();
        }
    }

    fn emit_response(&self, id: u64, result: Result<Value, RpcError>) {
        self.emit(Event::Response { id, result });
    }

    fn initialize(self: &Arc<Self>, _id: u64, approval_requests: bool, user_questions: bool) {
        if let Ok(mut caps) = self.capabilities.lock() {
            *caps = (approval_requests, user_questions);
        }
        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name("dsh-rune-remote-init".to_owned())
            .spawn(move || this.initialize_thread())
            .ok();
    }

    fn initialize_thread(self: &Arc<Self>) {
        if self
            .client_id
            .lock()
            .map(|id| id.is_some())
            .unwrap_or(false)
        {
            self.emit(Event::Ready {
                server_name: "deepseek-harness-host".to_owned(),
            });
            return;
        }
        if let Err(message) = self.ensure_mux() {
            self.emit(Event::StartFailed { message });
            return;
        }
        if self
            .events_stream_id
            .lock()
            .map(|id| id.is_none())
            .unwrap_or(true)
        {
            let stream_id = new_stream_id();
            if let Ok(mut slot) = self.events_stream_id.lock() {
                *slot = Some(stream_id.clone());
            }
            if let Err(error) = self.send_mux(open_frame(&stream_id, "$events", json!({}))) {
                self.emit(Event::StartFailed { message: error });
                return;
            }
        }
        let deadline = Instant::now() + READY_TIMEOUT;
        loop {
            if self.shutting_down.load(Ordering::SeqCst) {
                return;
            }
            if self
                .client_id
                .lock()
                .map(|id| id.is_some())
                .unwrap_or(false)
            {
                self.emit(Event::Ready {
                    server_name: "deepseek-harness-host".to_owned(),
                });
                return;
            }
            let failed = self.events_error.lock().ok().and_then(|slot| slot.clone());
            if let Some(message) = failed {
                self.reset_mux();
                self.emit(Event::StartFailed {
                    message: format!("host event stream failed: {message}"),
                });
                return;
            }
            if Instant::now() >= deadline {
                self.reset_mux();
                self.emit(Event::StartFailed {
                    message: "host event stream did not become ready".to_owned(),
                });
                return;
            }
            std::thread::sleep(POLL);
        }
    }

    fn ensure_mux(self: &Arc<Self>) -> Result<(), String> {
        {
            let guard = self
                .mux
                .lock()
                .map_err(|_| "mux state lock poisoned".to_owned())?;
            if guard.is_some() {
                return Ok(());
            }
        }
        let on_inner = Arc::clone(self);
        let on_close_inner = Arc::clone(self);
        let handle = MuxHandle::start(
            &self.origin,
            &self.cookie_pair,
            move |text| on_inner.handle_mux_text(text),
            move |reason| on_close_inner.handle_mux_close(reason),
        )
        .map_err(|error| error.to_string())?;
        let mut guard = self
            .mux
            .lock()
            .map_err(|_| "mux state lock poisoned".to_owned())?;
        if guard.is_some() {
            drop(handle);
            return Ok(());
        }
        *guard = Some(handle);
        Ok(())
    }

    fn reset_mux(&self) {
        self.silent_close.store(true, Ordering::SeqCst);
        let handle = self.mux.lock().ok().and_then(|mut guard| guard.take());
        drop(handle);
        if let Ok(mut slot) = self.events_stream_id.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.events_error.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.client_id.lock() {
            *slot = None;
        }
    }

    pub(super) fn send_mux(&self, frame: Value) -> Result<(), String> {
        let guard = self
            .mux
            .lock()
            .map_err(|_| "mux state lock poisoned".to_owned())?;
        let Some(handle) = guard.as_ref() else {
            return Err("gateway mux is not connected".to_owned());
        };
        handle.send(frame)
    }

    fn handle_mux_text(self: &Arc<Self>, text: String) {
        let frame = match parse_server_frame(&text) {
            Ok(frame) => frame,
            Err(error) => {
                self.report_disconnect(format!("protocol violation, {error}"));
                return;
            }
        };
        match frame {
            ServerFrame::Item { stream_id, value } => self.on_item(&stream_id, value),
            ServerFrame::Error {
                stream_id,
                code,
                message,
                details,
            } => self.on_stream_error_details(&stream_id, code, message, details),
            ServerFrame::End { stream_id } => self.on_stream_end(&stream_id),
        }
    }

    fn on_item(self: &Arc<Self>, stream_id: &str, value: Value) {
        if let Ok(mut waiters) = self.watch_waiters.lock()
            && let Some(waiter) = waiters.remove(stream_id)
        {
            let _ = waiter.send(Ok(value));
            return;
        }
        if let Some(sink) = self.read_aloud_sink(stream_id) {
            let _ = sink.send(StreamOutcome::Item(value));
            return;
        }
        let events_stream = self
            .events_stream_id
            .lock()
            .map(|slot| slot.is_some() && slot.as_deref() == Some(stream_id))
            .unwrap_or(false);
        if events_stream {
            self.on_downlink(value);
            return;
        }
        let session_id = self
            .follows
            .lock()
            .ok()
            .and_then(|follows| follows.get(stream_id).cloned());
        if let Some(session_id) = session_id {
            self.on_follow_item(&session_id, &value);
        }
    }

    fn on_stream_error_details(
        &self,
        stream_id: &str,
        code: String,
        message: String,
        details: Value,
    ) {
        if let Some(sink) = self.read_aloud_sink(stream_id) {
            self.remove_read_aloud_sink(stream_id);
            let _ = sink.send(StreamOutcome::Error {
                code,
                message,
                details,
            });
            return;
        }
        self.on_stream_error(stream_id, format!("{code}: {message}"));
    }

    fn on_stream_error(&self, stream_id: &str, message: String) {
        if let Ok(mut waiters) = self.watch_waiters.lock()
            && let Some(waiter) = waiters.remove(stream_id)
        {
            let _ = waiter.send(Err(message));
            return;
        }
        let events_stream = self
            .events_stream_id
            .lock()
            .map(|slot| slot.as_deref() == Some(stream_id))
            .unwrap_or(false);
        if events_stream {
            if let Ok(mut slot) = self.events_error.lock() {
                *slot = Some(message);
            }
            return;
        }
        let session_id = self
            .follows
            .lock()
            .ok()
            .and_then(|mut follows| follows.remove(stream_id));
        if let Some(session_id) = session_id {
            if let Ok(mut by_session) = self.follow_by_session.lock() {
                by_session.remove(&session_id);
            }
            if let Ok(mut errors) = self.follow_errors.lock() {
                errors.insert(session_id, message);
            }
        }
    }

    fn on_stream_end(&self, stream_id: &str) {
        if let Ok(mut waiters) = self.watch_waiters.lock()
            && let Some(waiter) = waiters.remove(stream_id)
        {
            let _ = waiter.send(Err("watch stream ended before its first item".to_owned()));
            return;
        }
        if let Some(sink) = self.read_aloud_sink(stream_id) {
            self.remove_read_aloud_sink(stream_id);
            let _ = sink.send(StreamOutcome::End);
            return;
        }
        let session_id = self
            .follows
            .lock()
            .ok()
            .and_then(|mut follows| follows.remove(stream_id));
        if let Some(session_id) = session_id {
            if let Ok(mut by_session) = self.follow_by_session.lock() {
                by_session.remove(&session_id);
            }
            let seen = self
                .snapshot_seen
                .lock()
                .map(|seen| seen.contains(&session_id))
                .unwrap_or(false);
            if !seen && let Ok(mut errors) = self.follow_errors.lock() {
                errors.insert(
                    session_id,
                    "follow stream ended before its snapshot".to_owned(),
                );
            }
        }
    }

    fn handle_mux_close(self: &Arc<Self>, reason: String) {
        let silent = self.silent_close.swap(false, Ordering::SeqCst);
        let handle = self.mux.lock().ok().and_then(|mut guard| guard.take());
        drop(handle);
        if let Ok(mut slot) = self.client_id.lock() {
            *slot = None;
        }
        if let Ok(mut slot) = self.events_stream_id.lock() {
            *slot = None;
        }
        if let Ok(mut follows) = self.follows.lock() {
            follows.clear();
        }
        if let Ok(mut by_session) = self.follow_by_session.lock() {
            by_session.clear();
        }
        if silent || self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        self.report_disconnect(reason);
    }

    fn report_disconnect(&self, message: String) {
        if self.disconnected.swap(true, Ordering::SeqCst) {
            return;
        }
        self.emit(Event::Disconnected {
            message,
            stderr_tail: String::new(),
        });
    }

    fn on_downlink(self: &Arc<Self>, value: Value) {
        match parse_downlink(&value) {
            Ok(DownlinkFrame::Ready { client_id, .. }) => {
                if let Ok(mut slot) = self.client_id.lock() {
                    *slot = Some(client_id);
                }
            }
            Ok(DownlinkFrame::Waterfall {
                event,
                event_id,
                agent_id,
                request,
            }) => {
                self.on_waterfall(event, event_id, agent_id, request);
            }
            Ok(DownlinkFrame::Cancel { event_id }) => self.on_waterfall_cancel(&event_id),
            Ok(DownlinkFrame::Emit { event, args }) => {
                self.emit(Event::HostEmit { name: event, args });
            }
            Err(error) => {
                if let Ok(mut slot) = self.events_error.lock() {
                    *slot = Some(error);
                }
            }
        }
    }

    fn capabilities(&self) -> (bool, bool) {
        self.capabilities
            .lock()
            .map(|caps| *caps)
            .unwrap_or((true, true))
    }

    fn on_waterfall(
        self: &Arc<Self>,
        event: String,
        event_id: String,
        agent_id: String,
        request: Value,
    ) {
        let (approvals, questions) = self.capabilities();
        let session_of = |request: &Value| {
            request
                .get("sessionId")
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| agent_id.clone())
        };
        match event.as_str() {
            "approval/request" if approvals => {
                let pending = Pending {
                    kind: PendingKind::Approval,
                    request_id: event_id.clone(),
                };
                if let Ok(mut map) = self.pending.lock() {
                    map.insert(event_id.clone(), pending);
                }
                self.emit(Event::ApprovalRequest {
                    id: RpcId::Str(event_id),
                    session_id: session_of(&request),
                    tool_name: request
                        .get("toolName")
                        .and_then(Value::as_str)
                        .unwrap_or("tool")
                        .to_owned(),
                    call_id: request
                        .get("callId")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned),
                    reason: request
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned),
                });
            }
            "user-questions/request" if questions => {
                let request_id = request
                    .get("requestId")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| event_id.clone());
                let pending = Pending {
                    kind: PendingKind::Question,
                    request_id: request_id.clone(),
                };
                if let Ok(mut map) = self.pending.lock() {
                    map.insert(event_id.clone(), pending);
                }
                self.emit(Event::UserQuestion {
                    id: RpcId::Str(event_id),
                    request_id,
                    session_id: session_of(&request),
                    questions: request
                        .get("questions")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default(),
                });
            }
            _ => self.post_event_result(event_id, next_outcome()),
        }
    }

    fn on_waterfall_cancel(&self, event_id: &str) {
        let pending = self
            .pending
            .lock()
            .ok()
            .and_then(|mut map| map.remove(event_id));
        match pending {
            Some(pending) if pending.kind == PendingKind::Question => {
                self.emit(Event::UserQuestionCancelled {
                    request_id: pending.request_id,
                });
            }
            Some(_) => self.emit(Event::ApprovalCancelled {
                id: RpcId::Str(event_id.to_owned()),
            }),
            None => {}
        }
    }

    fn post_event_result(self: &Arc<Self>, event_id: String, outcome: Value) {
        let client_id = self.client_id.lock().ok().and_then(|slot| slot.clone());
        let Some(client_id) = client_id else { return };
        let this = Arc::clone(self);
        let _ = std::thread::Builder::new()
            .name("dsh-rune-remote-answer".to_owned())
            .spawn(move || {
                let args =
                    json!({ "clientId": client_id, "eventId": event_id, "outcome": outcome });
                let _ = post_unary(
                    &this.agent,
                    &this.origin,
                    &this.cookie_pair,
                    "$events/result",
                    args,
                );
            });
    }

    fn respond(self: &Arc<Self>, id: RpcId, result: Value) {
        let RpcId::Str(event_id) = id else { return };
        let pending = self
            .pending
            .lock()
            .ok()
            .and_then(|mut map| map.remove(&event_id));
        let Some(pending) = pending else { return };
        self.post_event_result(event_id, waterfall_outcome(pending.kind, result));
    }

    fn active_session(&self) -> Option<String> {
        self.active_session
            .lock()
            .ok()
            .and_then(|active| active.clone())
    }

    fn set_active_session(&self, session_id: &str) {
        if let Ok(mut active) = self.active_session.lock() {
            *active = Some(session_id.to_owned());
        }
    }
}

mod dispatch;
mod helpers;

use self::helpers::waterfall_outcome;

#[cfg(test)]
mod tests {
    use super::helpers::{follow_response_error, response_error, unsupported_error};
    use super::*;

    #[test]
    fn writer_held_maps_to_remote_code_data() {
        let error = response_error(UnaryError::Remote {
            code: "session/writer-held".to_owned(),
            message: "held by another host".to_owned(),
            details: json!({ "sessionId": "s1" }),
        });
        assert_eq!(
            error.data,
            Some(json!({ "remoteCode": "session/writer-held", "sessionId": "s1" }))
        );
        assert!(error.message.contains("session/writer-held"));
    }

    #[test]
    fn unsupported_names_the_method() {
        let error = unsupported_error("session/working-directory/set");
        assert_eq!(
            error.data,
            Some(json!({ "remoteUnsupported": "session/working-directory/set" }))
        );
        assert_eq!(error.code, Some(-32601));
    }

    #[test]
    fn approval_answer_unwraps_outcome_string() {
        assert_eq!(
            waterfall_outcome(PendingKind::Approval, json!({ "outcome": "allowed-once" })),
            json!({ "kind": "result", "value": "allowed-once" })
        );
    }

    #[test]
    fn question_cancel_becomes_rejection_and_answers_pass_through() {
        let cancelled = waterfall_outcome(PendingKind::Question, json!({ "cancelled": true }));
        assert_eq!(cancelled["kind"], "rejected");
        assert_eq!(
            waterfall_outcome(
                PendingKind::Question,
                json!({ "answers": [{ "id": "q1", "selected": ["Yes"] }] })
            ),
            json!({ "kind": "result", "value": { "answers": [{ "id": "q1", "selected": ["Yes"] }] } })
        );
    }

    #[test]
    fn follow_writer_held_keeps_remote_code() {
        let error = follow_response_error("s1", "session/writer-held: held elsewhere");
        assert_eq!(
            error.data,
            Some(json!({ "remoteCode": "session/writer-held", "sessionId": "s1" }))
        );
    }

    #[test]
    fn http_401_points_at_repairing() {
        let error = response_error(UnaryError::HttpStatus(401));
        assert!(error.message.contains("re-pair"), "{error}");
    }

    #[test]
    fn downlink_emit_becomes_host_emit_event() {
        let (backend, rx) = RemoteBackend::start(
            "http://127.0.0.1:9".into(),
            "cookie".into(),
            crate::runtime::backend::Route {
                cwd: "/work".into(),
                provider: "p".into(),
                model: "m".into(),
                effort: None,
            },
            std::sync::Arc::new(|| {}),
        );
        let inner = Arc::clone(&backend.inner);
        inner.on_downlink(
            json!({ "type": "emit", "event": "settings/document-updated", "args": [{ "a": 1 }] }),
        );
        match rx.try_recv() {
            Ok(Event::HostEmit { name, args }) => {
                assert_eq!(name, "settings/document-updated");
                assert_eq!(args, json!([{ "a": 1 }]));
            }
            other => panic!("expected HostEmit, got {other:?}"),
        }
    }
}
