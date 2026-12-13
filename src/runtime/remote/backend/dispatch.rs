//! Bridge dispatch, preset selection, resume, and shutdown for RemoteInner.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::super::mapping::{Plan, apply_shape, plan_with_context};
use super::super::mux::{cancel_frame, new_stream_id, open_frame};
use super::super::read_aloud_stream::StreamOutcome;
use super::super::rpc::{
    ImportOutcome, ImportTransport, post_import_archive, post_unary,
};
use super::helpers::{follow_response_error, response_error, spawn_worker, unsupported_error};
use super::{POLL, RemoteInner, SNAPSHOT_TIMEOUT};
use crate::runtime::protocol::RpcError;

impl RemoteInner {
    pub(super) fn dispatch(self: &Arc<Self>, id: u64, method: &str, params: Value) {
        // readAloud/cancel carries the *target* stream id in its params; it
        // cancels that stream's sink and answers this request `Ok`. It must
        // not become a unary gateway call (no such endpoint exists).
        if method == "readAloud/cancel" {
            let target = params.get("id").and_then(Value::as_u64).unwrap_or(0);
            self.cancel_stream_by_id(target);
            self.emit_response(id, Ok(json!({})));
            return;
        }
        // Chat import upload: raw archive POST to the import route
        // (no gateway unary endpoint exists for it). The file read is
        // bounded by the caller's pre-checked size; progress frames
        // ride successive Responses under this request id.
        if method == "deepseekChatImport/upload" {
            let workspace_id = params
                .get("workspaceId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let path = params
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let this = Arc::clone(self);
            spawn_worker("dsh-rune-chat-import", move || {
                let outcome = run_chat_import_upload(&this, id, &workspace_id, &path);
                this.emit_response(id, outcome);
            });
            return;
        }
        let planned = plan_with_context(
            method,
            &params,
            &self.origin,
            self.active_session().as_deref(),
        );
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
                    let result = post_unary(
                        &this.agent,
                        &this.origin,
                        &this.cookie_pair,
                        &endpoint,
                        args,
                    );
                    this.emit_response(id, result.map_err(response_error));
                });
            }
            Plan::Shaped {
                endpoint,
                args,
                shape,
            } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-shaped", move || {
                    let result = post_unary(
                        &this.agent,
                        &this.origin,
                        &this.cookie_pair,
                        &endpoint,
                        args,
                    );
                    this.emit_response(
                        id,
                        result
                            .map(|value| apply_shape(shape, value))
                            .map_err(response_error),
                    );
                });
            }
            Plan::WatchFirst {
                endpoint,
                args,
                shape,
            } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-watch", move || {
                    this.watch_first_thread(id, endpoint, args, shape)
                });
            }
            Plan::Prompt {
                session_id,
                request_id,
                agent_preset,
                request,
            } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-prompt", move || {
                    if let Some(preset) = &agent_preset
                        && let Err(error) = this.select_preset(&session_id, preset)
                    {
                        this.emit_response(id, Err(error));
                        return;
                    }
                    let result = post_unary(
                        &this.agent,
                        &this.origin,
                        &this.cookie_pair,
                        "session/prompt",
                        json!({ "request": request }),
                    );
                    match result {
                        Ok(_) => this.emit_response(
                            id,
                            Ok(json!({ "kind": "prompt", "messageId": request_id })),
                        ),
                        Err(error) => this.emit_response(id, Err(response_error(error))),
                    }
                });
            }
            Plan::Command {
                session_id,
                agent_preset,
                line,
                attachments,
            } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-command", move || {
                    if let Some(preset) = &agent_preset
                        && let Err(error) = this.select_preset(&session_id, preset)
                    {
                        this.emit_response(id, Err(error));
                        return;
                    }
                    let args = json!({ "agentId": session_id, "line": line, "submittedAttachments": attachments });
                    let result = post_unary(
                        &this.agent,
                        &this.origin,
                        &this.cookie_pair,
                        "commands/execute",
                        args,
                    );
                    match result {
                        Ok(value) if value.is_null() => this.emit_response(
                            id,
                            Err(RpcError::local("the selected command is unavailable")),
                        ),
                        Ok(value) => this.emit_response(
                            id,
                            Ok(json!({ "kind": "command", "execution": value })),
                        ),
                        Err(error) => this.emit_response(id, Err(response_error(error))),
                    }
                });
            }
            Plan::Resume { session_id } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-resume", move || {
                    this.resume_thread(id, session_id)
                });
            }
            Plan::Stream {
                endpoint,
                args,
                session_id,
            } => {
                let this = Arc::clone(self);
                spawn_worker("dsh-rune-remote-stream", move || {
                    this.stream_thread(id, endpoint, args, session_id)
                });
            }
        }
    }

    /// Open one gateway stream (readAloud/synthesize or readAloud/sample)
    /// and forward its outcomes as successive `Event::Response`s under the
    /// Bridge request id: each item passes through untouched, `End` becomes
    /// the terminal `{streamEnded: true}` marker, `Error` becomes the
    /// terminal typed error. A `readAloud/cancel` dispatch for this id
    /// (handled in `dispatch` via `stream_cancels`) drops the sink and
    /// sends the mux cancel frame; the worker then sees the channel close
    /// and stays silent. More than 800 segments share one id only until
    /// their stream ends, because the app opens one stream per segment.
    fn stream_thread(
        self: &Arc<Self>,
        id: u64,
        endpoint: String,
        args: Value,
        _session_id: Option<String>,
    ) {
        if let Err(message) = self.ensure_mux() {
            self.emit_response(id, Err(RpcError::local(message)));
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel::<StreamOutcome>();
        let stream_id = match self.open_read_aloud_stream(&endpoint, args, tx) {
            Ok(stream_id) => stream_id,
            Err(error) => {
                self.emit_response(id, Err(RpcError::local(error)));
                return;
            }
        };
        if let Ok(mut cancels) = self.stream_cancels.lock() {
            cancels.insert(id, stream_id.clone());
        }
        // The cancel path may have landed before registration: honour it.
        let cancelled = self
            .stream_cancels
            .lock()
            .map(|cancels| cancels.contains_key(&id))
            .unwrap_or(false);
        if cancelled {
            self.cancel_read_aloud_stream(&stream_id);
            if let Ok(mut cancels) = self.stream_cancels.lock() {
                cancels.remove(&id);
            }
            return;
        }
        for outcome in rx {
            match outcome {
                StreamOutcome::Item(value) => self.emit_response(id, Ok(value)),
                StreamOutcome::End => {
                    self.emit_response(id, Ok(json!({ "streamEnded": true })));
                    break;
                }
                StreamOutcome::Error {
                    code,
                    message,
                    details,
                } => {
                    let mut data = json!({ "remoteCode": code });
                    if let (Some(target), Some(source)) =
                        (data.as_object_mut(), details.as_object())
                    {
                        for (key, value) in source {
                            target.entry(key.clone()).or_insert_with(|| value.clone());
                        }
                    }
                    self.emit_response(
                        id,
                        Err(RpcError {
                            code: None,
                            message: format!("{code}: {message}"),
                            data: Some(data),
                        }),
                    );
                    break;
                }
            }
        }
        if let Ok(mut cancels) = self.stream_cancels.lock() {
            cancels.remove(&id);
        }
        self.remove_read_aloud_sink(&stream_id);
    }

    /// Cancel the stream behind Bridge request `id`, if one is open: drop
    /// its sink and send the mux cancel frame. Used by the `readAloud/cancel`
    /// shim, whose own unary response is the app's stop acknowledgement.
    pub(super) fn cancel_stream_by_id(&self, id: u64) {
        let stream_id = self
            .stream_cancels
            .lock()
            .ok()
            .and_then(|mut cancels| cancels.remove(&id));
        if let Some(stream_id) = stream_id {
            self.cancel_read_aloud_stream(&stream_id);
        }
    }

    fn watch_first_thread(
        self: &Arc<Self>,
        id: u64,
        endpoint: String,
        args: Value,
        shape: crate::runtime::remote::mapping::Shape,
    ) {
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
            if let Ok(mut waiters) = self.watch_waiters.lock() {
                waiters.remove(&stream_id);
            }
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
                if let Ok(mut waiters) = self.watch_waiters.lock() {
                    waiters.remove(&stream_id);
                }
                let _ = self.send_mux(cancel_frame(&stream_id));
                self.emit_response(
                    id,
                    Err(RpcError::local("watch stream produced no first item")),
                );
            }
        }
    }

    fn select_preset(&self, session_id: &str, preset: &str) -> Result<Value, RpcError> {
        let args = json!({ "agentId": session_id, "agentPreset": preset });
        post_unary(
            &self.agent,
            &self.origin,
            &self.cookie_pair.clone(),
            "agentPresets/select",
            args,
        )
        .map_err(response_error)
    }

    fn resume_thread(self: &Arc<Self>, id: u64, session_id: String) {
        if let Err(message) = self.ensure_mux() {
            self.emit_response(id, Err(RpcError::local(message)));
            return;
        }
        let stream_id = new_stream_id();
        let previous_stream = self
            .follow_by_session
            .lock()
            .ok()
            .and_then(|mut by_session| by_session.insert(session_id.clone(), stream_id.clone()));
        if let Ok(mut follows) = self.follows.lock() {
            follows.retain(|_stream, session| session != &session_id);
            follows.insert(stream_id.clone(), session_id.clone());
        }
        if let Some(previous_stream) = previous_stream
            && previous_stream != stream_id
        {
            let _ = self.send_mux(cancel_frame(&previous_stream));
        }
        if let Ok(mut seen) = self.snapshot_seen.lock() {
            seen.remove(&session_id);
        }
        if let Ok(mut errors) = self.follow_errors.lock() {
            errors.remove(&session_id);
        }
        let args = json!({ "request": { "address": { "kind": "session", "sessionId": session_id }, "activate": true, "assistantStream": true } });
        if let Err(error) = self.send_mux(open_frame(&stream_id, "session/follow", args)) {
            self.emit_response(id, Err(RpcError::local(error)));
            return;
        }
        let deadline = Instant::now() + SNAPSHOT_TIMEOUT;
        loop {
            if self.shutting_down.load(Ordering::SeqCst) {
                return;
            }
            let failed = self
                .follow_errors
                .lock()
                .ok()
                .and_then(|errors| errors.get(&session_id).cloned());
            if let Some(message) = failed {
                self.emit_response(id, Err(follow_response_error(&session_id, &message)));
                return;
            }
            let seen = self
                .snapshot_seen
                .lock()
                .map(|seen| seen.contains(&session_id))
                .unwrap_or(false);
            if seen {
                let cursor = self
                    .follow_cursors
                    .lock()
                    .ok()
                    .and_then(|cursors| cursors.get(&session_id).copied())
                    .unwrap_or(0);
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

    pub(super) fn shutdown(&self) {
        self.shutting_down.store(true, Ordering::SeqCst);
        self.silent_close.store(true, Ordering::SeqCst);
        let handle = self.mux.lock().ok().and_then(|mut guard| guard.take());
        drop(handle);
        if let Ok(mut slot) = self.client_id.lock() {
            *slot = None;
        }
        if let Ok(mut map) = self.pending.lock() {
            map.clear();
        }
    }
}


/// Chat-import upload worker body: read the staged archive, POST it
/// raw to the import route with progress frames, and fold the
/// terminal outcome into the final Response. Transport failures
/// map to typed RpcErrors without echoing the cookie or URL.
fn run_chat_import_upload(
    inner: &Arc<RemoteInner>,
    id: u64,
    workspace_id: &str,
    path: &str,
) -> Result<Value, RpcError> {
    let bytes = std::fs::read(path).map_err(|error| RpcError {
        code: Some(-32603),
        message: format!("cannot read import archive: {error}"),
        data: Some(json!({ "reason": "read" })),
    })?;
    let emit_id = id;
    let mut on_progress = |done: u64, total: u64| {
        inner.emit_response(
            emit_id,
            Ok(json!({ "progress": { "done": done, "total": total } })),
        );
    };
    match post_import_archive(
        &inner.agent_long_timeout,
        &inner.origin,
        &inner.cookie_pair,
        workspace_id,
        &bytes,
        &mut on_progress,
    ) {
        Ok(ImportOutcome::Ok(value)) => Ok(json!({ "outcome": { "ok": true, "value": value } })),
        Ok(ImportOutcome::Failed { reason, message }) => Ok(json!({
            "outcome": { "ok": false, "error": { "reason": reason, "message": message } }
        })),
        Err(ImportTransport::Http { status, body }) => Err(RpcError {
            code: Some(-32603),
            message: format!("import upload HTTP {status}: {body}"),
            data: Some(json!({ "reason": "http", "status": status })),
        }),
        Err(ImportTransport::Network(message)) => Err(RpcError {
            code: Some(-32603),
            message: format!("import upload failed: {message}"),
            data: Some(json!({ "reason": "network" })),
        }),
        Err(ImportTransport::Ended { invalid }) => Err(RpcError {
            code: Some(-32603),
            message: if invalid {
                "import answer was malformed".to_string()
            } else {
                "import answer ended without an outcome".to_string()
            },
            data: Some(json!({ "reason": if invalid { "invalid-answer" } else { "interrupted" } })),
        }),
    }
}
