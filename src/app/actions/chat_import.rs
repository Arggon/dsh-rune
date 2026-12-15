use std::path::PathBuf;
use std::sync::mpsc;

use rune::Tx;
use serde_json::Value;

use super::App;

pub(super) const DEFAULT_CHAT_IMPORT_MAX_UPLOAD_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DeepseekChatImportLimits {
    pub max_upload_bytes: u64,
}

impl Default for DeepseekChatImportLimits {
    fn default() -> Self {
        Self {
            max_upload_bytes: DEFAULT_CHAT_IMPORT_MAX_UPLOAD_BYTES,
        }
    }
}

pub(crate) fn parse_chat_import_limits(value: &Value) -> Option<DeepseekChatImportLimits> {
    Some(DeepseekChatImportLimits {
        max_upload_bytes: value.get("maxUploadBytes")?.as_u64()?,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChatImportFailure {
    TooLarge { size: u64, limit: u64 },
    Http { status: u16, body: String },
    Network(String),
    Interrupted,
    MalformedStream,
    Host { reason: String, message: String },
    Read(String),
    Unavailable,
    NoWorkspace,
}

impl ChatImportFailure {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChatImportProgress {
    Uploading,
    Importing { done: u64, total: u64 },
}

pub(crate) type ChatImportOutcome = Value;

#[derive(Debug, Default)]
pub(crate) struct ChatImportState {
    pub limits: DeepseekChatImportLimits,
    pub limits_request: Option<u64>,
    pub upload_request: Option<u64>,
    pub path: Option<PathBuf>,
    pub size: Option<u64>,
    pub busy: bool,
    pub progress: Option<ChatImportProgress>,
    pub error: Option<String>,
    pub(super) rx: Option<mpsc::Receiver<Result<ChatImportOutcome, ChatImportFailure>>>,
}

impl App {
    pub fn pick_chat_import_archive(&mut self, tx: &mut Tx) {
        pick_archive(self, tx)
    }
}

pub(crate) fn request_chat_import_limits(app: &mut App) {
    if app.chat_import.limits_request.is_some() {
        return;
    }
    let Some(bridge) = &app.bridge else {
        return;
    };
    app.chat_import.limits_request = Some(bridge.chat_import_limits());
}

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
            if app.chat_import.path.is_some() {
                start_import(app, tx);
            }
        }
        Ok(_) => {}
        Err(error) => app.chat_import.error = Some(error),
    }
}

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
    app.chat_import.upload_request = Some(bridge.chat_import_upload(&_workspace_id, &path_text));
    tx.instant();
}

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
