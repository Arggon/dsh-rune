//! DeepSeek chat export import: limits pre-check, archive pick, upload.
//!
//! The host route (`POST /api/deepseek-chat-import/archive?workspaceId=`,
//! octet-stream body, NDJSON progress + one outcome line) is pinned in
//! `runtime::remote::rpc`. This module owns the app-side orchestration:
//! ask the owner-only `deepseekChatImport/limits` Remote for
//! `maxUploadBytes`, pick the export with the native chooser, stat the
//! file and refuse oversize archives before reading them, then upload
//! on a worker thread and fold progress back into the attach chooser.
//!
//! The raw POST needs the pairing cookie, which only the remote backend
//! holds (`RemoteInner::cookie_pair`); the upload dispatch itself is
//! delivered by the backend hook documented in `start_import` (the
//! bridge shim for the limits read is local to this module).

use std::path::PathBuf;
use std::sync::mpsc;

use rune::Tx;
use serde_json::Value;

use super::App;

/// Default upload-size limit until a limits snapshot lands (Host default
/// `maxUploadBytes` is 512 MiB; the pre-check below is only a guardrail
/// until the owner-only limits read answers).
pub(super) const DEFAULT_CHAT_IMPORT_MAX_UPLOAD_BYTES: u64 = 512 * 1024 * 1024;

/// Parsed `deepseekChatImport/limits` snapshot: the largest export
/// archive, in bytes, one upload may carry. The host returns only this
/// field (the config `maxSessions`/`maxEntryBytes`/`maxTitleBytes` stay
/// host-side; the browser pre-check reads the same single field).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DeepseekChatImportLimits {
    /// Largest accepted archive size, in bytes.
    pub max_upload_bytes: u64,
}

impl Default for DeepseekChatImportLimits {
    fn default() -> Self {
        Self {
            max_upload_bytes: DEFAULT_CHAT_IMPORT_MAX_UPLOAD_BYTES,
        }
    }
}

/// Parse the limits result; `None` on any missing required field
/// (mirror of the pure CoT limits parser).
pub(crate) fn parse_chat_import_limits(value: &Value) -> Option<DeepseekChatImportLimits> {
    Some(DeepseekChatImportLimits {
        max_upload_bytes: value.get("maxUploadBytes")?.as_u64()?,
    })
}

/// Why one import attempt stopped before (or without) an upload. The
/// host failure reasons ride the outcome line; the transport variants
/// cover everything before an outcome arrives.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // wire-complete: backend/poll hooks call these
pub(crate) enum ChatImportFailure {
    /// The chosen archive exceeds the host limit; refused before read.
    TooLarge {
        /// Archive size in bytes.
        size: u64,
        /// Host limit in bytes.
        limit: u64,
    },
    /// The host answered with a non-200 HTTP status.
    Http {
        /// HTTP status code.
        status: u16,
        /// Response body text.
        body: String,
    },
    /// The request never completed (DNS, connect, timeout, body read).
    Network(String),
    /// The answer ended without an outcome line (interrupted).
    Interrupted,
    /// A malformed answer line settled the answer.
    MalformedStream,
    /// The host refused the import as a whole with a typed reason
    /// (too-large, unreadable-archive, missing-manifest, missing-index,
    /// unsupported-version, no-conversations, workspace-not-found, busy).
    Host {
        /// Host failure reason.
        reason: String,
        /// Host diagnostic.
        message: String,
    },
    /// The picked file could not be statted or read.
    Read(String),
    /// No remote host origin is attached this launch (local stdio mode
    /// has no HTTP route to upload to), or the backend upload dispatch
    /// has not landed yet (honest unavailable in both cases).
    Unavailable,
    /// No workspace can receive the import.
    NoWorkspace,
}

impl ChatImportFailure {
    /// Localized one-line diagnostic for the chooser error row / toast.
    pub(crate) fn message(&self) -> String {
        match self {
            ChatImportFailure::TooLarge { size, limit } => crate::t!(
                "notify.error.chat_import_too_large",
                size = size,
                limit = limit
            ),
            ChatImportFailure::Http { status, body } => {
                if body.trim().is_empty() {
                    crate::t!("notify.error.chat_import_http", status = status)
                } else {
                    crate::t!(
                        "notify.error.chat_import_http_body",
                        status = status,
                        body = body
                    )
                }
            }
            ChatImportFailure::Network(error) => {
                crate::t!("notify.error.chat_import_network", error = error)
            }
            ChatImportFailure::Interrupted => {
                crate::t!("notify.error.chat_import_interrupted").to_string()
            }
            ChatImportFailure::MalformedStream => {
                crate::t!("notify.error.chat_import_invalid_answer").to_string()
            }
            ChatImportFailure::Host { reason, message } => crate::t!(
                "notify.error.chat_import_host",
                reason = reason,
                message = message
            ),
            ChatImportFailure::Read(error) => {
                crate::t!("notify.error.chat_import_read", error = error)
            }
            ChatImportFailure::Unavailable => {
                crate::t!("notify.error.chat_import_unavailable").to_string()
            }
            ChatImportFailure::NoWorkspace => {
                crate::t!("notify.error.chat_import_no_workspace").to_string()
            }
        }
    }
}

/// One import attempt's progress as shown in the attach chooser.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(dead_code)] // wire-complete: backend/poll hooks call these
pub(crate) enum ChatImportProgress {
    /// The archive is being sent.
    Uploading,
    /// The host is reading the archive.
    Reading,
    /// Sessions are being written (done of total).
    Importing {
        /// Sessions imported so far.
        done: u64,
        /// Sessions the import tries to write.
        total: u64,
    },
}

/// The host result object of a completed import, carried untouched
/// (workspaceId, workspacePath, sessionIds, conversationCount,
/// omittedByLimit, skipped).
pub(crate) type ChatImportOutcome = Value;

/// Import state owned by the App: limits snapshot, staged archive,
/// worker channel, and the chooser progress/error lines.
#[derive(Debug, Default)]
pub(crate) struct ChatImportState {
    /// Latest limits snapshot (default host limit until one lands).
    pub limits: DeepseekChatImportLimits,
    /// In-flight `deepseekChatImport/limits` request id, when pending.
    pub limits_request: Option<u64>,
    /// In-flight `deepseekChatImport/upload` request id, when pending.
    pub upload_request: Option<u64>,
    /// Picked archive path, when one is staged for import.
    pub path: Option<PathBuf>,
    /// Picked archive size in bytes, when statted.
    pub size: Option<u64>,
    /// Whether the worker upload is running.
    pub busy: bool,
    /// Current progress line, while busy.
    pub progress: Option<ChatImportProgress>,
    /// Last failure diagnostic, shown in the chooser until dismissed.
    pub error: Option<String>,
    /// Worker result channel (the outcome folds on poll).
    pub(super) rx: Option<mpsc::Receiver<Result<ChatImportOutcome, ChatImportFailure>>>,
}

impl App {
    /// Pick one DeepSeek chat export archive and stage it for import.
    pub fn pick_chat_import_archive(&mut self, tx: &mut Tx) {
        pick_archive(self, tx)
    }

    /// Start the staged DeepSeek chat export import upload.
    #[allow(dead_code)] // wire-complete: chooser submit calls this once the backend hook lands
    pub fn start_chat_import(&mut self, tx: &mut Tx) {
        start_import(self, tx)
    }
}

/// Refresh the limits snapshot once per chooser open when none is in
/// flight (refresh-based invalidation, mirrors the CoT limits read).
pub(crate) fn request_chat_import_limits(app: &mut App) {
    if app.chat_import.limits_request.is_some() {
        return;
    }
    let Some(bridge) = &app.bridge else {
        return;
    };
    app.chat_import.limits_request = Some(bridge.chat_import_limits());
}

/// Fold one `deepseekChatImport/limits` response. Returns
/// `Err(result)` untouched when the id belongs to another request
/// (mirror of `fold_cot_translation_response`). Integration hook: call
/// beside the CoT fold in `bridge_host_handle.rs`.
#[allow(dead_code)] // wire-complete: backend/poll hooks call these
pub(crate) fn fold_chat_import_limits_response(
    app: &mut App,
    id: u64,
    result: Result<Value, crate::runtime::RpcError>,
    tx: &mut Tx,
) -> Result<(), Result<Value, crate::runtime::RpcError>> {
    if Some(id) != app.chat_import.limits_request {
        return Err(result);
    }
    app.chat_import.limits_request = None;
    let _ = result
        .as_ref()
        .ok()
        .and_then(parse_chat_import_limits)
        .map(|limits| app.chat_import.limits = limits);
    tx.instant();
    Ok(())
}

/// Pick one export archive with the native chooser, stat it, and run
/// the limits pre-check before any read (the browser mirror refuses
/// `file.size > limit` with a typed too-large outcome; Rune refuses
/// before reading the file at all). The picked path stages in the
/// chooser state; the upload itself starts from `start_import`.
pub(crate) fn pick_archive(app: &mut App, tx: &mut Tx) {
    if app.chat_import.busy || app.chat_import.rx.is_some() {
        return;
    }
    if app.remote_origin().is_none() {
        app.chat_import.error = Some(ChatImportFailure::Unavailable.message());
        tx.instant();
        return;
    }
    request_chat_import_limits(app);
    match super::pick_paths(true) {
        Ok(paths) if !paths.is_empty() => {
            stage_chat_import_path(app, &paths[0], tx);
        }
        Ok(_) => {}
        Err(error) => app.chat_import.error = Some(error),
    }
}

/// Stat one picked archive and apply the limits pre-check. Oversize
/// archives are refused before any read (typed too-large), the same
/// guard the browser applies on `file.size`.
pub(crate) fn stage_chat_import_path(app: &mut App, path: &std::path::Path, tx: &mut Tx) {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let size = meta.len();
            let limit = app.chat_import.limits.max_upload_bytes;
            if size > limit {
                let failure = ChatImportFailure::TooLarge { size, limit };
                app.chat_import.error = Some(failure.message());
                app.chat_import.path = None;
                app.chat_import.size = None;
            } else {
                app.chat_import.path = Some(path.to_path_buf());
                app.chat_import.size = Some(size);
                app.chat_import.error = None;
            }
        }
        Err(error) => {
            let failure = ChatImportFailure::Read(error.to_string());
            app.chat_import.error = Some(failure.message());
            app.chat_import.path = None;
            app.chat_import.size = None;
        }
    }
    tx.instant();
}

/// Resolve the workspace that receives the import: the workspace holding
/// the current session (browser mirror), else the default workspace,
/// else the first workspace. `None` refuses with a typed no-workspace
/// outcome before any upload.
#[allow(dead_code)] // wire-complete: start_import resolves through this
pub(crate) fn chat_import_workspace_id(app: &App) -> Option<String> {
    let current = app.session.id.as_str();
    if !current.is_empty()
        && let Some(ws) = app
            .workspaces
            .iter()
            .find(|ws| ws.session_ids.iter().any(|id| id == current))
    {
        return Some(ws.id.clone());
    }
    if let Some(ws) = app.workspaces.iter().find(|ws| ws.is_default) {
        return Some(ws.id.clone());
    }
    app.workspaces.first().map(|ws| ws.id.clone())
}

/// Start the worker upload for the staged archive.
///
/// BACKEND HOOK (lead-owned `src/runtime/remote/backend/**`, not in this
/// slice's scope): the raw POST helper `post_import_archive` (rpc.rs)
/// needs `&this.origin` + `&this.cookie_pair` + `this.agent` with a
/// long per-call timeout, exactly as `dispatch.rs` threads them into
/// `post_unary`. The backend intercept for the synthetic Bridge method
/// `deepseekChatImport/upload` (params `{workspaceId, path}`) should:
/// read the file bounded by the limits snapshot, spawn
/// `dsh-rune-chat-import`, call `post_import_archive` with a progress
/// callback emitting successive `Event::Response {id, Ok({progress})}`
/// frames, and finish with `Ok({outcome})` or `Err(transport)`. Until
/// that hook lands, this app function refuses with the honest
/// unavailable outcome rather than staging a fake in-flight state; the
/// limits read, picker, pre-check, parser, and refresh below are live.
#[allow(dead_code)] // wire-complete: backend hook dispatches from here
pub(crate) fn start_import(app: &mut App, tx: &mut Tx) {
    if app.chat_import.busy || app.chat_import.rx.is_some() {
        return;
    }
    if app.remote_origin().is_none() {
        let failure = ChatImportFailure::Unavailable;
        app.chat_import.error = Some(failure.message());
        tx.instant();
        return;
    }
    let Some(_path) = app.chat_import.path.clone() else {
        tx.instant();
        return;
    };
    let Some(_workspace_id) = chat_import_workspace_id(app) else {
        let failure = ChatImportFailure::NoWorkspace;
        app.chat_import.error = Some(failure.message());
        tx.instant();
        return;
    };
    let Some(bridge) = &app.bridge else {
        let failure = ChatImportFailure::Unavailable;
        app.chat_import.error = Some(failure.message());
        tx.instant();
        return;
    };
    let path_text = _path.to_string_lossy().into_owned();
    app.chat_import.busy = true;
    app.chat_import.error = None;
    app.chat_import.progress = Some(ChatImportProgress::Uploading);
    app.chat_import.upload_request =
        Some(bridge.chat_import_upload(&_workspace_id, &path_text));
    tx.instant();
}

/// Drain the worker channel on poll: progress frames update the
/// chooser progress line; the terminal outcome notifies, refreshes the
/// session list (imported Sessions are written without a live Agent,
/// so the list learns of them only by reloading — browser mirror in
/// `mount.ts`), and closes the chooser on success or error.
/// Integration hook: call from `poll.rs` beside the other channel folds.
#[allow(dead_code)] // wire-complete: backend/poll hooks call these
pub(crate) fn poll_chat_import(app: &mut App, tx: &mut Tx) -> bool {
    let Some(rx) = &app.chat_import.rx else {
        return false;
    };
    let mut pending = Vec::new();
    while let Ok(result) = rx.try_recv() {
        pending.push(result);
    }
    let mut changed = false;
    for result in pending {
        changed = true;
        match result {
            Ok(outcome) => {
                app.chat_import.busy = false;
                app.chat_import.rx = None;
                app.chat_import.progress = None;
                app.chat_import.path = None;
                app.chat_import.size = None;
                let count = outcome
                    .get("sessionIds")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                app.notify(crate::t!("notify.chat_import_done", count = count), tx);
                app.request_session_list();
                app.overlay = crate::app::Overlay::None;
            }
            Err(failure) => {
                app.chat_import.busy = false;
                app.chat_import.rx = None;
                app.chat_import.progress = None;
                app.chat_import.error = Some(failure.message());
                app.overlay = crate::app::Overlay::None;
            }
        }
    }
    if changed {
        tx.instant();
    }
    changed
}



/// Fold one `deepseekChatImport/upload` response frame: progress
/// frames update the chooser line; the terminal outcome (or a
/// transport error) notifies, refreshes the session list, and
/// closes the chooser — mirroring the browser `mount.ts` finally.
pub(crate) fn fold_chat_import_upload_response(
    app: &mut App,
    id: u64,
    result: Result<Value, crate::runtime::RpcError>,
    tx: &mut Tx,
) -> Result<(), Result<Value, crate::runtime::RpcError>> {
    if Some(id) != app.chat_import.upload_request {
        return Err(result);
    }
    match &result {
        Ok(value) if value.get("progress").is_some() => {
            let done = value["progress"]["done"].as_u64().unwrap_or(0);
            let total = value["progress"]["total"].as_u64().unwrap_or(0);
            app.chat_import.progress = Some(ChatImportProgress::Importing { done, total });
        }
        Ok(value) => {
            app.chat_import.upload_request = None;
            app.chat_import.busy = false;
            app.chat_import.progress = None;
            let outcome = value.get("outcome").cloned().unwrap_or(Value::Null);
            if outcome.get("ok").and_then(Value::as_bool) == Some(true) {
                let inner = outcome.get("value").cloned().unwrap_or(Value::Null);
                let count = inner
                    .get("sessionIds")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                app.chat_import.path = None;
                app.chat_import.size = None;
                app.notify(crate::t!("notify.chat_import_done", count = count), tx);
                app.request_session_list();
                app.overlay = crate::app::Overlay::None;
            } else {
                let reason = outcome["error"]["reason"]
                    .as_str()
                    .unwrap_or("unavailable")
                    .to_string();
                let message = outcome["error"]["message"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                let failure = ChatImportFailure::Host { reason, message };
                app.chat_import.error = Some(failure.message());
                app.overlay = crate::app::Overlay::None;
            }
        }
        Err(error) => {
            app.chat_import.upload_request = None;
            app.chat_import.busy = false;
            app.chat_import.progress = None;
            let reason = error
                .data
                .as_ref()
                .and_then(|data| data.get("reason"))
                .and_then(Value::as_str)
                .unwrap_or("network")
                .to_string();
            let failure = match reason.as_str() {
                "http" => ChatImportFailure::Http {
                    status: error
                        .data
                        .as_ref()
                        .and_then(|data| data.get("status"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as u16,
                    body: error.message.clone(),
                },
                "read" => ChatImportFailure::Read(error.message.clone()),
                "invalid-answer" => ChatImportFailure::MalformedStream,
                "interrupted" => ChatImportFailure::Interrupted,
                _ => ChatImportFailure::Network(error.message.clone()),
            };
            app.chat_import.error = Some(failure.message());
            app.overlay = crate::app::Overlay::None;
        }
    }
    tx.instant();
    Ok(())
}

#[cfg(test)]
#[path = "chat_import_tests.rs"]
mod tests;
