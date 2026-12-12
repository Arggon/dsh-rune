//! Unary Host gateway RPC: Connection envelopes over HTTP POST.
//!
//! Wire shape (packages/client/connection/src/rpc.ts): the client posts
//! {type:client-request, rpcId, method, payload:{args}} to /api/<endpoint>
//! and the host answers {type:server-response, rpcId, result:{ok:true,value}
//! or {ok:false,error:{code,message,details}}}. Args are keyed by the
//! endpoint's wire parameter names (see the generated remote-client tables).

use std::time::Duration;

use serde_json::{Value, json};

/// Failure of one unary gateway call. Messages never carry the session
/// cookie or any launch token.
#[derive(Debug, thiserror::Error)]
pub(super) enum UnaryError {
    /// The host answered with a well-formed remote failure.
    #[error("remote error {code}: {message}")]
    Remote {
        /// Wire error code, for example session/writer-held.
        code: String,
        /// Wire error message.
        message: String,
        /// Wire error details object (empty when the host sent none).
        details: Value,
    },
    /// The host answered with a non-200 HTTP status (for example 401 when
    /// the stored cookie no longer authenticates).
    #[error("gateway HTTP status {0}")]
    HttpStatus(u16),
    /// The response was not a valid server-response envelope.
    #[error("invalid gateway response: {0}")]
    Protocol(String),
    /// The request never completed (DNS, connect, timeout, body read).
    #[error("gateway transport failure: {0}")]
    Transport(String),
}

/// Build one client-request envelope for endpoint with the given args object.
pub(super) fn build_request_envelope(rpc_id: &str, endpoint: &str, args: Value) -> Value {
    json!({
        "type": "client-request",
        "rpcId": rpc_id,
        "method": endpoint,
        "payload": { "args": args },
    })
}

/// Build the $events/result envelope: payload.args is the RemoteEventResult
/// {clientId, eventId, outcome} the gateway parses (stream-protocol.ts).
/// Kept as the typed wire builder; the live path inlines the same args via
/// post_unary in the remote backend.
#[allow(dead_code)]
pub(super) fn build_event_result_envelope(
    rpc_id: &str,
    client_id: &str,
    event_id: &str,
    outcome: Value,
) -> Value {
    build_request_envelope(
        rpc_id,
        "$events/result",
        json!({ "clientId": client_id, "eventId": event_id, "outcome": outcome }),
    )
}

/// Parse one server-response envelope. A successful void result arrives
/// without a value field (JSON drops undefined) and parses as Null.
pub(super) fn parse_response_envelope(value: &Value) -> Result<Value, UnaryError> {
    let Some(object) = value.as_object() else {
        return Err(UnaryError::Protocol("response is not an object".to_owned()));
    };
    if object.get("type").and_then(Value::as_str) != Some("server-response") {
        return Err(UnaryError::Protocol(
            "response type is not server-response".to_owned(),
        ));
    }
    if object.get("rpcId").and_then(Value::as_str).is_none() {
        return Err(UnaryError::Protocol("response carries no rpcId".to_owned()));
    }
    let Some(result) = object.get("result").and_then(Value::as_object) else {
        return Err(UnaryError::Protocol(
            "response carries no result object".to_owned(),
        ));
    };
    match result.get("ok").and_then(Value::as_bool) {
        Some(true) => Ok(result.get("value").cloned().unwrap_or(Value::Null)),
        Some(false) => {
            let error = result.get("error").and_then(Value::as_object);
            let code = error
                .and_then(|fields| fields.get("code"))
                .and_then(Value::as_str)
                .unwrap_or("gateway/internal")
                .to_owned();
            let message = error
                .and_then(|fields| fields.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("remote call failed")
                .to_owned();
            let details = error
                .and_then(|fields| fields.get("details"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            Err(UnaryError::Remote {
                code,
                message,
                details,
            })
        }
        None => Err(UnaryError::Protocol(
            "result.ok is not a boolean".to_owned(),
        )),
    }
}

/// HTTP agent for gateway calls: redirects are never followed (the connect
/// exchange needs the raw 302) and HTTP error statuses are returned to the
/// caller instead of raised, so statuses map to typed errors here.
pub(super) fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_per_call(Some(timeout))
            .build(),
    )
}

/// Describe a ureq failure without echoing request URLs: URLs on this path
/// carry no secret once the token exchange is done, but error text is shown
/// in diagnostics, so only the io cause is kept.
pub(super) fn transport_message(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Io(inner) => inner.to_string(),
        ureq::Error::Timeout(_) => "request timed out".to_owned(),
        _ => "request failed".to_owned(),
    }
}

/// POST one unary envelope to /api/<endpoint> and parse the response.
///
/// endpoint is a TypertRemoteMap key such as session/list; args is keyed by
/// that endpoint's wire parameter names. The sent rpcId is minted here and
/// the echoed rpcId must match, mirroring the browser Connection caller.
pub(super) fn post_unary(
    agent: &ureq::Agent,
    origin: &str,
    cookie_pair: &str,
    endpoint: &str,
    args: Value,
) -> Result<Value, UnaryError> {
    let rpc_id = uuid::Uuid::new_v4().to_string();
    let envelope = build_request_envelope(&rpc_id, endpoint, args);
    let url = format!("{}/api/{}", origin.trim_end_matches('/'), endpoint);
    let mut response = agent
        .post(&url)
        .header("content-type", "application/json")
        .header("cookie", cookie_pair)
        .header("origin", origin.trim_end_matches('/'))
        .send(envelope.to_string())
        .map_err(|error| UnaryError::Transport(transport_message(&error)))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(UnaryError::HttpStatus(status));
    }
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|error| UnaryError::Transport(error.to_string()))?;
    let parsed: Value = serde_json::from_str(&body)
        .map_err(|error| UnaryError::Protocol(format!("response body is not JSON: {error}")))?;
    let echoed = parsed.get("rpcId").and_then(Value::as_str);
    if echoed != Some(rpc_id.as_str()) {
        return Err(UnaryError::Protocol(
            "response rpcId does not match the request".to_owned(),
        ));
    }
    parse_response_envelope(&parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_session_list_envelope_with_request_key() {
        let envelope = build_request_envelope("rpc-1", "session/list", json!({ "_request": {} }));
        assert_eq!(envelope["type"], "client-request");
        assert_eq!(envelope["rpcId"], "rpc-1");
        assert_eq!(envelope["method"], "session/list");
        assert_eq!(envelope["payload"], json!({ "args": { "_request": {} } }));
    }

    #[test]
    fn builds_event_result_envelope_with_result_args() {
        let envelope = build_event_result_envelope(
            "rpc-2",
            "client-1",
            "event-9",
            json!({ "kind": "result", "value": { "outcome": "allowed-once" } }),
        );
        assert_eq!(envelope["method"], "$events/result");
        assert_eq!(
            envelope["payload"],
            json!({ "args": { "clientId": "client-1", "eventId": "event-9", "outcome": { "kind": "result", "value": { "outcome": "allowed-once" } } } }),
        );
    }

    #[test]
    fn parses_success_value_and_void_success() {
        let with_value = json!({ "type": "server-response", "rpcId": "r", "result": { "ok": true, "value": { "items": [] } } });
        assert_eq!(
            parse_response_envelope(&with_value).unwrap(),
            json!({ "items": [] })
        );
        let void_ok = json!({ "type": "server-response", "rpcId": "r", "result": { "ok": true } });
        assert_eq!(parse_response_envelope(&void_ok).unwrap(), Value::Null);
    }

    #[test]
    fn parses_remote_failure_with_code_message_details() {
        let failed = json!({ "type": "server-response", "rpcId": "r", "result": { "ok": false, "error": { "code": "session/writer-held", "message": "held", "details": { "sessionId": "s1" } } } });
        match parse_response_envelope(&failed) {
            Err(UnaryError::Remote {
                code,
                message,
                details,
            }) => {
                assert_eq!(code, "session/writer-held");
                assert_eq!(message, "held");
                assert_eq!(details, json!({ "sessionId": "s1" }));
            }
            other => panic!("expected remote failure, got {other:?}"),
        }
    }

    #[test]
    fn rejects_malformed_envelopes() {
        for value in [
            json!({ "type": "client-request", "rpcId": "r", "result": { "ok": true } }),
            json!({ "type": "server-response", "result": { "ok": true } }),
            json!({ "type": "server-response", "rpcId": "r", "result": { "ok": "yes" } }),
            json!(["not", "an", "object"]),
        ] {
            assert!(matches!(
                parse_response_envelope(&value),
                Err(UnaryError::Protocol(_))
            ));
        }
    }
}
