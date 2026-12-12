//! Worker spawning and RPC error/outcome translation for the remote backend.

use serde_json::{Value, json};

use super::super::events::{rejected_outcome, result_outcome};
use super::super::rpc::UnaryError;
use super::PendingKind;
use crate::runtime::protocol::RpcError;

pub(super) fn spawn_worker(name: &str, job: impl FnOnce() + Send + 'static) {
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
    let code = message
        .split_once(": ")
        .map(|(code, _)| code)
        .filter(|code| code.contains('/'));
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
        UnaryError::Remote {
            code,
            message,
            details,
        } => {
            let mut data = json!({ "remoteCode": code });
            if let (Some(target), Some(source)) = (data.as_object_mut(), details.as_object()) {
                for (key, value) in source {
                    target.entry(key.clone()).or_insert_with(|| value.clone());
                }
            }
            RpcError {
                code: None,
                message: format!("{code}: {message}"),
                data: Some(data),
            }
        }
        UnaryError::HttpStatus(401) => RpcError {
            code: None,
            message: "gateway rejected the session cookie (HTTP 401); re-pair the profile"
                .to_owned(),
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
