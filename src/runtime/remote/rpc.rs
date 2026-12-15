use std::time::Duration;

use serde_json::{Value, json};

#[derive(Debug, thiserror::Error)]
pub(super) enum UnaryError {
    #[error("remote error {code}: {message}")]
    Remote {
        code: String,
        message: String,
        details: Value,
    },
    #[error("gateway HTTP status {0}")]
    HttpStatus(u16),
    #[error("invalid gateway response: {0}")]
    Protocol(String),
    #[error("gateway transport failure: {0}")]
    Transport(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum ImportLine {
    Progress { done: u64, total: u64 },
    Outcome(ImportOutcome),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum ImportOutcome {
    Ok(Value),
    Failed { reason: String, message: String },
}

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

pub(super) fn parse_import_text_line(text: &str) -> Option<ImportLine> {
    let value: Value = serde_json::from_str(text).ok()?;
    parse_import_line(&value)
}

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

pub(super) fn import_upload_url(origin: &str, workspace_id: &str) -> String {
    format!(
        "{}/api/deepseek-chat-import/archive?workspaceId={}",
        origin.trim_end_matches('/'),
        encode_query_component(workspace_id),
    )
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum ImportTransport {
    Http { status: u16, body: String },
    Network(String),
    Ended { invalid: bool },
}

pub(super) struct ImportAnswer {
    parsed: usize,
    outcome: Option<ImportOutcome>,
    invalid: bool,
}

impl ImportAnswer {
    pub(super) fn new() -> Self {
        Self {
            parsed: 0,
            outcome: None,
            invalid: false,
        }
    }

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

    pub(super) fn finish(self) -> Result<ImportOutcome, ImportTransport> {
        if self.invalid {
            return Err(ImportTransport::Ended { invalid: true });
        }
        self.outcome
            .ok_or(ImportTransport::Ended { invalid: false })
    }

    pub(super) fn has_outcome(&self) -> bool {
        self.outcome.is_some()
    }
}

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

pub(super) fn build_request_envelope(rpc_id: &str, endpoint: &str, args: Value) -> Value {
    json!({
        "type": "client-request",
        "rpcId": rpc_id,
        "method": endpoint,
        "payload": { "args": args },
    })
}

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

pub(super) fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_per_call(Some(timeout))
            .build(),
    )
}

pub(super) fn transport_message(error: &ureq::Error) -> String {
    match error {
        ureq::Error::Io(inner) => inner.to_string(),
        ureq::Error::Timeout(_) => "request timed out".to_owned(),
        _ => "request failed".to_owned(),
    }
}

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
