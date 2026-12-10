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
use super::events::{DownlinkFrame, next_outcome, parse_downlink, rejected_outcome, result_outcome};
use super::mapping::{Plan, apply_shape, plan_with_context};
use super::mux::{MuxHandle, ServerFrame, cancel_frame, new_stream_id, open_frame, parse_server_frame};
use super::rpc::{UnaryError, agent, post_unary};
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

    fn stderr_tail(&self) -> String {
        String::new()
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
        if self.client_id.lock().map(|id| id.is_some()).unwrap_or(false) {
            self.emit(Event::Ready { server_name: "deepseek-harness-host".to_owned() });
            return;
        }
        if let Err(message) = self.ensure_mux() {
            self.emit(Event::StartFailed { message });
            return;
        }
        if self.events_stream_id.lock().map(|id| id.is_none()).unwrap_or(true) {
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
            if self.client_id.lock().map(|id| id.is_some()).unwrap_or(false) {
                self.emit(Event::Ready { server_name: "deepseek-harness-host".to_owned() });
                return;
            }
            let failed = self.events_error.lock().ok().and_then(|slot| slot.clone());
            if let Some(message) = failed {
                self.reset_mux();
                self.emit(Event::StartFailed { message: format!("host event stream failed: {message}") });
                return;
            }
            if Instant::now() >= deadline {
                self.reset_mux();
                self.emit(Event::StartFailed { message: "host event stream did not become ready".to_owned() });
                return;
            }
            std::thread::sleep(POLL);
        }
    }

    fn ensure_mux(self: &Arc<Self>) -> Result<(), String> {
        {
            let guard = self.mux.lock().map_err(|_| "mux state lock poisoned".to_owned())?;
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
        let mut guard = self.mux.lock().map_err(|_| "mux state lock poisoned".to_owned())?;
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
        if let Ok(mut slot) = self.events_stream_id.lock() { *slot = None; }
        if let Ok(mut slot) = self.events_error.lock() { *slot = None; }
        if let Ok(mut slot) = self.client_id.lock() { *slot = None; }
    }

    fn send_mux(&self, frame: Value) -> Result<(), String> {
        let guard = self.mux.lock().map_err(|_| "mux state lock poisoned".to_owned())?;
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
            ServerFrame::Error { stream_id, code, message, .. } => self.on_stream_error(&stream_id, format!("{code}: {message}")),
            ServerFrame::End { stream_id } => self.on_stream_end(&stream_id),
        }
    }

    fn on_item(self: &Arc<Self>, stream_id: &str, value: Value) {
        if let Ok(mut waiters) = self.watch_waiters.lock() && let Some(waiter) = waiters.remove(stream_id) {
            let _ = waiter.send(Ok(value));
            return;
        }
        let events_stream = self.events_stream_id.lock().map(|slot| slot.is_some() && slot.as_deref() == Some(stream_id)).unwrap_or(false);
        if events_stream {
            self.on_downlink(value);
            return;
        }
        let session_id = self.follows.lock().ok().and_then(|follows| follows.get(stream_id).cloned());
        if let Some(session_id) = session_id {
            self.on_follow_item(&session_id, &value);
        }
    }

    fn on_stream_error(&self, stream_id: &str, message: String) {
        if let Ok(mut waiters) = self.watch_waiters.lock() && let Some(waiter) = waiters.remove(stream_id) {
            let _ = waiter.send(Err(message));
            return;
        }
        let events_stream = self.events_stream_id.lock().map(|slot| slot.as_deref() == Some(stream_id)).unwrap_or(false);
        if events_stream {
            if let Ok(mut slot) = self.events_error.lock() {
                *slot = Some(message);
            }
            return;
        }
        let session_id = self.follows.lock().ok().and_then(|mut follows| follows.remove(stream_id));
        if let Some(session_id) = session_id {
            if let Ok(mut by_session) = self.follow_by_session.lock() { by_session.remove(&session_id); }
            if let Ok(mut errors) = self.follow_errors.lock() { errors.insert(session_id, message); }
        }
    }

    fn on_stream_end(&self, stream_id: &str) {
        if let Ok(mut waiters) = self.watch_waiters.lock() && let Some(waiter) = waiters.remove(stream_id) {
            let _ = waiter.send(Err("watch stream ended before its first item".to_owned()));
            return;
        }
        let session_id = self.follows.lock().ok().and_then(|mut follows| follows.remove(stream_id));
        if let Some(session_id) = session_id {
            if let Ok(mut by_session) = self.follow_by_session.lock() { by_session.remove(&session_id); }
            let seen = self.snapshot_seen.lock().map(|seen| seen.contains(&session_id)).unwrap_or(false);
            if !seen && let Ok(mut errors) = self.follow_errors.lock() {
                errors.insert(session_id, "follow stream ended before its snapshot".to_owned());
            }
        }
    }

    fn handle_mux_close(self: &Arc<Self>, reason: String) {
        let silent = self.silent_close.swap(false, Ordering::SeqCst);
        let handle = self.mux.lock().ok().and_then(|mut guard| guard.take());
        drop(handle);
        if let Ok(mut slot) = self.client_id.lock() { *slot = None; }
        if let Ok(mut slot) = self.events_stream_id.lock() { *slot = None; }
        if let Ok(mut follows) = self.follows.lock() { follows.clear(); }
        if let Ok(mut by_session) = self.follow_by_session.lock() { by_session.clear(); }
        if silent || self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        self.report_disconnect(reason);
    }

    fn report_disconnect(&self, message: String) {
        if self.disconnected.swap(true, Ordering::SeqCst) {
            return;
        }
        self.emit(Event::Disconnected { message, stderr_tail: String::new() });
    }

    fn on_downlink(self: &Arc<Self>, value: Value) {
        match parse_downlink(&value) {
            Ok(DownlinkFrame::Ready { client_id, .. }) => {
                if let Ok(mut slot) = self.client_id.lock() { *slot = Some(client_id); }
            }
            Ok(DownlinkFrame::Waterfall { event, event_id, agent_id, request }) => {
                self.on_waterfall(event, event_id, agent_id, request);
            }
            Ok(DownlinkFrame::Cancel { event_id }) => self.on_waterfall_cancel(&event_id),
            Ok(DownlinkFrame::Emit { .. }) => {}
            Err(error) => {
                if let Ok(mut slot) = self.events_error.lock() { *slot = Some(error); }
            }
        }
    }

    fn capabilities(&self) -> (bool, bool) {
        self.capabilities.lock().map(|caps| *caps).unwrap_or((true, true))
    }

    fn on_waterfall(self: &Arc<Self>, event: String, event_id: String, agent_id: String, request: Value) {
        let (approvals, questions) = self.capabilities();
        let session_of = |request: &Value| {
            request.get("sessionId").and_then(Value::as_str).filter(|text| !text.is_empty()).map(ToOwned::to_owned).unwrap_or_else(|| agent_id.clone())
        };
        match event.as_str() {
            "approval/request" if approvals => {
                let pending = Pending { kind: PendingKind::Approval, request_id: event_id.clone() };
                if let Ok(mut map) = self.pending.lock() { map.insert(event_id.clone(), pending); }
                self.emit(Event::ApprovalRequest {
                    id: RpcId::Str(event_id),
                    session_id: session_of(&request),
                    tool_name: request.get("toolName").and_then(Value::as_str).unwrap_or("tool").to_owned(),
                    call_id: request.get("callId").and_then(Value::as_str).map(ToOwned::to_owned),
                    reason: request.get("reason").and_then(Value::as_str).map(ToOwned::to_owned),
                });
            }
            "user-questions/request" if questions => {
                let request_id = request.get("requestId").and_then(Value::as_str).filter(|text| !text.is_empty()).map(ToOwned::to_owned).unwrap_or_else(|| event_id.clone());
                let pending = Pending { kind: PendingKind::Question, request_id: request_id.clone() };
                if let Ok(mut map) = self.pending.lock() { map.insert(event_id.clone(), pending); }
                self.emit(Event::UserQuestion {
                    id: RpcId::Str(event_id),
                    request_id,
                    session_id: session_of(&request),
                    questions: request.get("questions").and_then(Value::as_array).cloned().unwrap_or_default(),
                });
            }
            _ => self.post_event_result(event_id, next_outcome()),
        }
    }

    fn on_waterfall_cancel(&self, event_id: &str) {
        let pending = self.pending.lock().ok().and_then(|mut map| map.remove(event_id));
        match pending {
            Some(pending) if pending.kind == PendingKind::Question => {
                self.emit(Event::UserQuestionCancelled { request_id: pending.request_id });
            }
            Some(_) => self.emit(Event::ApprovalCancelled { id: RpcId::Str(event_id.to_owned()) }),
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
                let args = json!({ "clientId": client_id, "eventId": event_id, "outcome": outcome });
                let _ = post_unary(&this.agent, &this.origin, &this.cookie_pair, "$events/result", args);
            });
    }

    fn respond(self: &Arc<Self>, id: RpcId, result: Value) {
        let RpcId::Str(event_id) = id else { return };
        let pending = self.pending.lock().ok().and_then(|mut map| map.remove(&event_id));
        let Some(pending) = pending else { return };
        self.post_event_result(event_id, waterfall_outcome(pending.kind, result));
    }

    fn active_session(&self) -> Option<String> {
        self.active_session.lock().ok().and_then(|active| active.clone())
    }

    fn set_active_session(&self, session_id: &str) {
        if let Ok(mut active) = self.active_session.lock() {
            *active = Some(session_id.to_owned());
        }
    }

    fn dispatch(self: &Arc<Self>, id: u64, method: &str, params: Value) {
        let planned = plan_with_context(method, &params, &self.origin, self.active_session().as_deref());
        match &planned {
            Plan::Resume { session_id } => self.set_active_session(session_id),
            Plan::Prompt { session_id, .. } => self.set_active_session(session_id),
            Plan::Command { session_id, .. } => self.set_active_session(session_id),
            _ => {}
        }
        match planned {
            Plan::Unsupported => self.emit_response(id, Err(unsupported_error(method))),
            Plan::Unary { endpoint, args } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-unary", move || {
                    let result = post_unary(&this.agent, &this.origin, &this.cookie_pair, &endpoint, args);
                    this.emit_response(id, result.map_err(response_error));
                });
            }
            Plan::Shaped { endpoint, args, shape } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-shaped", move || {
                    let result = post_unary(&this.agent, &this.origin, &this.cookie_pair, &endpoint, args);
                    this.emit_response(id, result.map(|value| apply_shape(shape, value)).map_err(response_error));
                });
            }
            Plan::WatchFirst { endpoint, args, shape } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-watch", move || this.watch_first_thread(id, endpoint, args, shape));
            },
            Plan::Prompt { session_id, request_id, agent_preset, request } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-prompt", move || {
                    if let Some(preset) = &agent_preset && let Err(error) = this.select_preset(&session_id, preset) {
                        this.emit_response(id, Err(error));
                        return;
                    }
                    let result = post_unary(&this.agent, &this.origin, &this.cookie_pair, "session/prompt", json!({ "request": request }));
                    match result {
                        Ok(_) => this.emit_response(id, Ok(json!({ "kind": "prompt", "messageId": request_id }))),
                        Err(error) => this.emit_response(id, Err(response_error(error))),
                    }
                });
            }
            Plan::Command { session_id, agent_preset, line, attachments } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-command", move || {
                    if let Some(preset) = &agent_preset && let Err(error) = this.select_preset(&session_id, preset) {
                        this.emit_response(id, Err(error));
                        return;
                    }
                    let args = json!({ "agentId": session_id, "line": line, "submittedAttachments": attachments });
                    let result = post_unary(&this.agent, &this.origin, &this.cookie_pair, "commands/execute", args);
                    match result {
                        Ok(value) if value.is_null() => this.emit_response(id, Err(RpcError::local("the selected command is unavailable"))),
                        Ok(value) => this.emit_response(id, Ok(json!({ "kind": "command", "execution": value }))),
                        Err(error) => this.emit_response(id, Err(response_error(error))),
                    }
                });
            }
            Plan::Resume { session_id } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-resume", move || this.resume_thread(id, session_id));
            }
        }
    }

    fn watch_first_thread(self: &Arc<Self>, id: u64, endpoint: String, args: Value, shape: super::mapping::Shape) {
        if let Err(message) = self.ensure_mux() {
            self.emit_response(id, Err(RpcError::local(message)));
            return;
        }
        let stream_id = new_stream_id();
        let (tx, rx) = std::sync::mpsc::channel::<Result<Value, String>>();
        if let Ok(mut waiters) = self.watch_waiters.lock() {
            waiters.insert(stream_id.clone(), tx);
        }
        if let Err(error) = self.send_mux(open_frame(&stream_id, &endpoint, args)) {
            if let Ok(mut waiters) = self.watch_waiters.lock() { waiters.remove(&stream_id); }
            self.emit_response(id, Err(RpcError::local(error)));
            return;
        }
        match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(Ok(value)) => {
                let _ = self.send_mux(cancel_frame(&stream_id));
                self.emit_response(id, Ok(apply_shape(shape, value)));
            }
            Ok(Err(message)) => self.emit_response(id, Err(RpcError::local(message))),
            Err(_) => {
                if let Ok(mut waiters) = self.watch_waiters.lock() { waiters.remove(&stream_id); }
                let _ = self.send_mux(cancel_frame(&stream_id));
                self.emit_response(id, Err(RpcError::local("watch stream produced no first item")));
            }
        }
    }

    fn select_preset(&self, session_id: &str, preset: &str) -> Result<Value, RpcError> {
        let args = json!({ "agentId": session_id, "agentPreset": preset });
        post_unary(&self.agent, &self.origin, &self.cookie_pair.clone(), "agentPresets/select", args).map_err(response_error)
    }

    fn resume_thread(self: &Arc<Self>, id: u64, session_id: String) {
        if let Err(message) = self.ensure_mux() {
            self.emit_response(id, Err(RpcError::local(message)));
            return;
        }
        let stream_id = new_stream_id();
        let previous_stream = self.follow_by_session.lock().ok().and_then(|mut by_session| by_session.insert(session_id.clone(), stream_id.clone()));
        if let Ok(mut follows) = self.follows.lock() {
            follows.retain(|_stream, session| session != &session_id);
            follows.insert(stream_id.clone(), session_id.clone());
        }
        if let Some(previous_stream) = previous_stream && previous_stream != stream_id {
            let _ = self.send_mux(cancel_frame(&previous_stream));
        }
        if let Ok(mut seen) = self.snapshot_seen.lock() { seen.remove(&session_id); }
        if let Ok(mut errors) = self.follow_errors.lock() { errors.remove(&session_id); }
        let args = json!({ "request": { "address": { "kind": "session", "sessionId": session_id }, "activate": true, "assistantStream": true } });
        if let Err(error) = self.send_mux(open_frame(&stream_id, "session/follow", args)) {
            self.emit_response(id, Err(RpcError::local(error)));
            return;
        }
        let deadline = Instant::now() + SNAPSHOT_TIMEOUT;
        loop {
            if self.shutting_down.load(Ordering::SeqCst) { return; }
            let failed = self.follow_errors.lock().ok().and_then(|errors| errors.get(&session_id).cloned());
            if let Some(message) = failed {
                self.emit_response(id, Err(follow_response_error(&session_id, &message)));
                return;
            }
            let seen = self.snapshot_seen.lock().map(|seen| seen.contains(&session_id)).unwrap_or(false);
            if seen {
                let cursor = self.follow_cursors.lock().ok().and_then(|cursors| cursors.get(&session_id).copied()).unwrap_or(0);
                self.emit_response(id, Ok(json!({ "sessionId": session_id, "cursor": cursor })));
                return;
            }
            if Instant::now() >= deadline {
                let _ = self.send_mux(cancel_frame(&stream_id));
                self.emit_response(id, Err(RpcError::local("follow snapshot timed out")));
                return;
            }
            std::thread::sleep(POLL);
        }
    }

    fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.silent_close.store(true, Ordering::SeqCst);
        let handle = self.mux.lock().ok().and_then(|mut guard| guard.take());
        drop(handle);
        if let Ok(mut slot) = self.client_id.lock() { *slot = None; }
        if let Ok(mut map) = self.pending.lock() { map.clear(); }
    }
}

fn spawn_worker(name: &str, job: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.to_owned()).spawn(job);
}

/// Translate the UI's stdio answer shape into a gateway waterfall outcome.
///
/// Approvals: the stdio answer is {outcome:<string>}; the gateway listener
/// returns the bare outcome string. Questions: {answers:[...]} passes
/// through; {cancelled:true} becomes a rejection, because the host asker
/// has no cancelled value in its answer type.
pub(super) fn waterfall_outcome(kind: PendingKind, result: Value) -> Value {
    match kind {
        PendingKind::Approval => {
            let outcome = result
                .get("outcome")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .or_else(|| result.as_str().map(ToOwned::to_owned))
                .unwrap_or_else(|| "cancelled".to_owned());
            result_outcome(json!(outcome))
        }
        PendingKind::Question => {
            if result.get("cancelled").and_then(Value::as_bool) == Some(true) {
                rejected_outcome("Error", "user question cancelled", None, None)
            } else {
                result_outcome(result)
            }
        }
    }
}

/// Map a follow-stream failure (stored as "<code>: <message>") onto a
/// Response error, preserving writer-held as structured data.
pub(super) fn follow_response_error(session_id: &str, message: &str) -> RpcError {
    let code = message.split_once(": ").map(|(code, _)| code).filter(|code| code.contains('/'));
    match code {
        Some(code) => RpcError {
            code: None,
            message: message.to_owned(),
            data: Some(json!({ "remoteCode": code, "sessionId": session_id })),
        },
        None => RpcError::local(message.to_owned()),
    }
}

/// Map a unary failure onto the Response error the UI already renders and
/// (for writer-held) branches on through data.remoteCode.
pub(super) fn response_error(error: UnaryError) -> RpcError {
    match error {
        UnaryError::Remote { code, message, details } => {
            let mut data = json!({ "remoteCode": code });
            if let (Some(target), Some(source)) = (data.as_object_mut(), details.as_object()) {
                for (key, value) in source {
                    target.entry(key.clone()).or_insert_with(|| value.clone());
                }
            }
            RpcError { code: None, message: format!("{code}: {message}"), data: Some(data) }
        }
        UnaryError::HttpStatus(401) => RpcError {
            code: None,
            message: "gateway rejected the session cookie (HTTP 401); re-pair the profile".to_owned(),
            data: Some(json!({ "remoteCode": "gateway/http-401" })),
        },
        UnaryError::HttpStatus(status) => RpcError {
            code: None,
            message: format!("gateway HTTP status {status}"),
            data: Some(json!({ "remoteCode": format!("gateway/http-{status}") })),
        },
        UnaryError::Protocol(message) => RpcError::local(message),
        UnaryError::Transport(message) => RpcError::local(message),
    }
}

/// Typed-unsupported answer for methods with no gateway equivalent: the UI
/// shows the failure, and nothing silently falls back to a local runtime.
pub(super) fn unsupported_error(method: &str) -> RpcError {
    RpcError {
        code: Some(-32601),
        message: format!("{method} is not available over a gateway connection"),
        data: Some(json!({ "remoteUnsupported": method })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_held_maps_to_remote_code_data() {
        let error = response_error(UnaryError::Remote {
            code: "session/writer-held".to_owned(),
            message: "held by another host".to_owned(),
            details: json!({ "sessionId": "s1" }),
        });
        assert_eq!(error.data, Some(json!({ "remoteCode": "session/writer-held", "sessionId": "s1" })));
        assert!(error.message.contains("session/writer-held"));
    }

    #[test]
    fn unsupported_names_the_method() {
        let error = unsupported_error("session/working-directory/set");
        assert_eq!(error.data, Some(json!({ "remoteUnsupported": "session/working-directory/set" })));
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
            waterfall_outcome(PendingKind::Question, json!({ "answers": [{ "id": "q1", "selected": ["Yes"] }] })),
            json!({ "kind": "result", "value": { "answers": [{ "id": "q1", "selected": ["Yes"] }] } })
        );
    }

    #[test]
    fn follow_writer_held_keeps_remote_code() {
        let error = follow_response_error("s1", "session/writer-held: held elsewhere");
        assert_eq!(error.data, Some(json!({ "remoteCode": "session/writer-held", "sessionId": "s1" })));
    }

    #[test]
    fn http_401_points_at_repairing() {
        let error = response_error(UnaryError::HttpStatus(401));
        assert!(error.message.contains("re-pair"), "{error}");
    }
}
