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

/// One line of the DeepSeek chat import upload answer
/// (`application/x-ndjson`): progress while Sessions are written, then
/// exactly one outcome line. Wire pinned from the host types
/// (`DeepseekChatImportLine`) and the browser reader (`client/upload.ts`
/// `lineOf`/`responseOf`): a line that is not an object, not a known
/// `type`, or whose fields do not match that type is invalid and settles
/// the answer (first invalid line wins; later lines cannot replace it).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ImportLine {
    /// Sessions imported so far and the Sessions the import tries to write.
    Progress {
        /// Sessions imported so far.
        done: u64,
        /// Sessions the import tries to write.
        total: u64,
    },
    /// The terminal outcome line.
    Outcome(ImportOutcome),
}

/// The terminal outcome of one upload, mirroring the host
/// `DeepseekChatImportResponse` (`{ok:true,value}` / `{ok:false,error}`).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ImportOutcome {
    /// The import completed; `value` is the host result object untouched
    /// (workspaceId, workspacePath, sessionIds, conversationCount,
    /// omittedByLimit, skipped[{conversationId,title,reason}]).
    Ok(Value),
    /// The import stopped as a whole with a typed failure reason.
    Failed {
        /// One of the host failure reasons (see FAILURE_REASONS).
        reason: String,
        /// English diagnostic from the host.
        message: String,
    },
}

/// Failure categories the host may report; a decoded line claiming
/// another one is invalid (mirror of client/upload.ts FAILURE_REASONS).
pub(super) const IMPORT_FAILURE_REASONS: [&str; 8] = [
    "too-large",
    "unreadable-archive",
    "missing-manifest",
    "missing-index",
    "unsupported-version",
    "no-conversations",
    "workspace-not-found",
    "busy",
];

fn import_line_is_object(value: &Value) -> bool {
    value.is_object()
}

fn import_result_is_valid(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    let string_list = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(|items| items.iter().all(Value::is_string))
    };
    let skipped = object
        .get("skipped")
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items.iter().all(|skip| {
                skip.as_object().is_some_and(|fields| {
                    fields.get("conversationId").is_some_and(Value::is_string)
                        && fields
                            .get("title")
                            .is_some_and(|title| title.is_null() || title.is_string())
                        && fields.get("reason").is_some_and(Value::is_string)
                })
            })
        });
    object.get("workspaceId").is_some_and(Value::is_string)
        && object.get("workspacePath").is_some_and(Value::is_string)
        && string_list("sessionIds")
        && object
            .get("conversationCount")
            .is_some_and(Value::is_number)
        && object.get("omittedByLimit").is_some_and(Value::is_number)
        && skipped
}

/// Validate one decoded outcome value (mirror of client/upload.ts
/// `responseOf`); `None` marks a value that is not a response.
fn import_response_of(value: &Value) -> Option<ImportOutcome> {
    if !import_line_is_object(value) {
        return None;
    }
    match value.get("ok").and_then(Value::as_bool) {
        Some(true) => {
            let result = value.get("value")?;
            import_result_is_valid(result).then(|| ImportOutcome::Ok(result.clone()))
        }
        Some(false) => {
            let error = value.get("error")?;
            let reason = error.get("reason").and_then(Value::as_str)?;
            if !IMPORT_FAILURE_REASONS.contains(&reason) {
                return None;
            }
            let message = error.get("message").and_then(Value::as_str)?;
            Some(ImportOutcome::Failed {
                reason: reason.to_string(),
                message: message.to_string(),
            })
        }
        None => None,
    }
}

/// Validate one decoded answer line (mirror of client/upload.ts
/// `lineOf`). A progress line needs numeric `done`/`total`; an outcome
/// line needs a valid outcome under `outcome`.
pub(super) fn parse_import_line(value: &Value) -> Option<ImportLine> {
    if !import_line_is_object(value) {
        return None;
    }
    match value.get("type").and_then(Value::as_str) {
        Some("progress") => {
            let done = value.get("done").and_then(Value::as_u64)?;
            let total = value.get("total").and_then(Value::as_u64)?;
            Some(ImportLine::Progress { done, total })
        }
        Some("outcome") => import_response_of(value.get("outcome")?).map(ImportLine::Outcome),
        _ => None,
    }
}

/// Parse one NDJSON text line; `None` marks a line that is not JSON or
/// not a valid line value (mirror of client/upload.ts `parseLine`).
pub(super) fn parse_import_text_line(text: &str) -> Option<ImportLine> {
    let value: Value = serde_json::from_str(text).ok()?;
    parse_import_line(&value)
}

/// Encode one query component for the upload route (URLSearchParams
/// shape): the workspace id is a token, percent-encoding only the
/// characters that would change the query structure.
fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// Build the upload route URL for one workspace (mirror of
/// client/upload.ts `uploadArchive`: `UPLOAD_ROUTE?workspaceId=...`
/// resolved against the origin). The host requires a non-empty
/// `workspaceId` query parameter (400 otherwise) and an
/// `application/octet-stream` body (415 otherwise).
pub(super) fn import_upload_url(origin: &str, workspace_id: &str) -> String {
    format!(
        "{}/api/deepseek-chat-import/archive?workspaceId={}",
        origin.trim_end_matches('/'),
        encode_query_component(workspace_id),
    )
}

/// How one upload attempt ended without an outcome line.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ImportTransport {
    /// The host answered with a non-200 HTTP status; the body text is
    /// kept for the diagnostic (mirror of the browser `HTTP {status}: ...`).
    Http {
        /// HTTP status code.
        status: u16,
        /// Response body text.
        body: String,
    },
    /// The request never completed (DNS, connect, timeout, body read).
    Network(String),
    /// The answer ended without an outcome line: it was interrupted,
    /// or its first line was malformed (when `invalid` is set).
    Ended {
        /// Whether a malformed line settled the answer.
        invalid: bool,
    },
}

/// Fold one complete NDJSON text (every line received so far, as the
/// browser reader does) into progress callbacks and the single outcome.
/// The first invalid line settles the answer; later lines and an
/// outcome cannot replace it.
pub(super) struct ImportAnswer {
    /// Bytes already consumed by complete lines.
    parsed: usize,
    /// The terminal outcome, once an outcome line arrived.
    outcome: Option<ImportOutcome>,
    /// Whether an invalid line settled the answer.
    invalid: bool,
}

impl ImportAnswer {
    /// Start a fresh collector for one answer stream.
    pub(super) fn new() -> Self {
        Self {
            parsed: 0,
            outcome: None,
            invalid: false,
        }
    }

    /// Fold the whole answer text received so far. Returns true once an
    /// invalid line has settled the answer (the caller stops reading).
    pub(super) fn take(&mut self, text: &str, on_progress: &mut dyn FnMut(u64, u64)) -> bool {
        while let Some(end) = text[self.parsed..].find('\n') {
            let line_end = self.parsed + end;
            let line = &text[self.parsed..line_end];
            self.parsed = line_end + 1;
            match parse_import_text_line(line) {
                None => {
                    self.invalid = true;
                    return true;
                }
                Some(ImportLine::Progress { done, total }) => on_progress(done, total),
                Some(ImportLine::Outcome(outcome)) => self.outcome = Some(outcome),
            }
        }
        false
    }

    /// The settled outcome, or the transport failure that replaced it:
    /// an invalid line reports the invalid-answer diagnostic; an answer
    /// that ended without an outcome reports the interrupted diagnostic
    /// (mirror of client/upload.ts `finish`).
    pub(super) fn finish(self) -> Result<ImportOutcome, ImportTransport> {
        if self.invalid {
            return Err(ImportTransport::Ended { invalid: true });
        }
        self.outcome
            .ok_or(ImportTransport::Ended { invalid: false })
    }

    /// Whether an outcome line has arrived.
    pub(super) fn has_outcome(&self) -> bool {
        self.outcome.is_some()
    }
}

/// POST one raw archive to the import upload route and stream the
/// NDJSON answer back line by line.
///
/// This is the raw-body twin of [`post_unary`]: same agent, same
/// origin/cookie threading (`cookie_pair` is the whole `name=value`
/// pair from the pairing exchange, sent verbatim), same `origin`
/// header echo. The body is the complete export archive as
/// `application/octet-stream`; the host buffers it in memory under its
/// `maxUploadBytes` cap, then streams progress lines and one outcome
/// line. Each complete line is folded through [`ImportAnswer`] as it
/// arrives; the first malformed line settles the answer and the rest
/// of the stream is not read. Callers supply an agent whose per-call
/// timeout covers the whole import (the unary 30 s agent would cut a
/// large import short; timeouts are per call here on purpose).
pub(super) fn post_import_archive(
    agent: &ureq::Agent,
    origin: &str,
    cookie_pair: &str,
    workspace_id: &str,
    archive: &[u8],
    on_progress: &mut dyn FnMut(u64, u64),
) -> Result<ImportOutcome, ImportTransport> {
    use std::io::{BufRead, BufReader};

    let url = import_upload_url(origin, workspace_id);
    let mut response = agent
        .post(&url)
        .header("content-type", "application/octet-stream")
        .header("cookie", cookie_pair)
        .header("origin", origin.trim_end_matches('/'))
        .send(archive)
        .map_err(|error| ImportTransport::Network(transport_message(&error)))?;
    let status = response.status().as_u16();
    if status != 200 {
        let mut body = String::new();
        use std::io::Read;
        let _ = response.body_mut().as_reader().read_to_string(&mut body);
        return Err(ImportTransport::Http { status, body });
    }
    let mut answer = ImportAnswer::new();
    let mut reader = BufReader::new(response.body_mut().as_reader());
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {
                let settled = answer.take(&line, on_progress);
                if settled || answer.has_outcome() {
                    break;
                }
            }
            Err(error) => return Err(ImportTransport::Network(error.to_string())),
        }
    }
    answer.finish()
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

    fn import_result_fixture() -> Value {
        json!({
            "workspaceId": "ws-1",
            "workspacePath": "/work/ws-1",
            "sessionIds": ["s1", "s2"],
            "conversationCount": 3,
            "omittedByLimit": 1,
            "skipped": [{ "conversationId": "c9", "title": "Old chat", "reason": "unreadable" }],
        })
    }

    #[test]
    fn parses_import_progress_line_golden() {
        let line = parse_import_text_line(r#"{"type":"progress","done":2,"total":5}"#);
        assert_eq!(line, Some(ImportLine::Progress { done: 2, total: 5 }));
    }

    #[test]
    fn parses_import_outcome_ok_golden() {
        let text = format!(
            r#"{{"type":"outcome","outcome":{{"ok":true,"value":{}}}}}"#,
            import_result_fixture()
        );
        match parse_import_text_line(&text) {
            Some(ImportLine::Outcome(ImportOutcome::Ok(value))) => {
                assert_eq!(value, import_result_fixture());
            }
            other => panic!("expected import outcome ok, got {other:?}"),
        }
    }

    #[test]
    fn parses_import_outcome_failure_golden() {
        let line = parse_import_text_line(
            r#"{"type":"outcome","outcome":{"ok":false,"error":{"reason":"too-large","message":"the archive exceeds 10 bytes"}}}"#,
        );
        assert_eq!(
            line,
            Some(ImportLine::Outcome(ImportOutcome::Failed {
                reason: "too-large".to_string(),
                message: "the archive exceeds 10 bytes".to_string(),
            }))
        );
    }

    #[test]
    fn rejects_malformed_import_lines() {
        for text in [
            "not json",
            r#"["array"]"#,
            r#"{"type":"progress","done":"2","total":5}"#,
            r#"{"type":"progress","done":2}"#,
            r#"{"type":"mystery","done":2,"total":5}"#,
            r#"{"type":"outcome","outcome":{"ok":false,"error":{"reason":"nope","message":"x"}}}"#,
            r#"{"type":"outcome","outcome":{"ok":true,"value":{"workspaceId":"ws"}}}"#,
            r#"{"type":"outcome"#,
        ] {
            assert_eq!(parse_import_text_line(text), None, "{text}");
        }
    }

    #[test]
    fn import_answer_folds_progress_then_outcome_across_chunks() {
        let mut answer = ImportAnswer::new();
        let mut seen: Vec<(u64, u64)> = Vec::new();
        let chunk1 =
            "{\"type\":\"progress\",\"done\":1,\"total\":2}\n{\"type\":\"progress\",\"done\":";
        assert!(!answer.take(chunk1, &mut |done, total| seen.push((done, total))));
        let chunk2 = format!(
            "2,\"total\":2}}\n{{\"type\":\"outcome\",\"outcome\":{{\"ok\":true,\"value\":{}}}}}\n",
            import_result_fixture()
        );
        let whole = format!("{chunk1}{chunk2}");
        assert!(!answer.take(&whole, &mut |done, total| seen.push((done, total))));
        assert_eq!(seen, [(1, 2), (2, 2)]);
        match answer.finish() {
            Ok(ImportOutcome::Ok(value)) => assert_eq!(value, import_result_fixture()),
            other => panic!("expected import ok outcome, got {other:?}"),
        }
    }

    #[test]
    fn import_answer_first_invalid_line_settles_over_later_outcome() {
        let mut answer = ImportAnswer::new();
        let text = format!(
            "garbage\n{{\"type\":\"outcome\",\"outcome\":{{\"ok\":true,\"value\":{}}}}}\n",
            import_result_fixture()
        );
        assert!(answer.take(&text, &mut |_, _| {}));
        assert_eq!(
            answer.finish(),
            Err(ImportTransport::Ended { invalid: true })
        );
    }

    #[test]
    fn import_answer_ended_without_outcome_is_interrupted() {
        let mut answer = ImportAnswer::new();
        let text = "{\"type\":\"progress\",\"done\":1,\"total\":2}\n";
        assert!(!answer.take(text, &mut |_, _| {}));
        assert_eq!(
            answer.finish(),
            Err(ImportTransport::Ended { invalid: false })
        );
    }

    #[test]
    fn builds_import_upload_url_with_workspace_query() {
        assert_eq!(
            import_upload_url("http://127.0.0.1:3080/", "ws-1"),
            "http://127.0.0.1:3080/api/deepseek-chat-import/archive?workspaceId=ws-1"
        );
        assert_eq!(
            import_upload_url("http://127.0.0.1:3080", "ws/a b"),
            "http://127.0.0.1:3080/api/deepseek-chat-import/archive?workspaceId=ws%2Fa%20b"
        );
    }
}
