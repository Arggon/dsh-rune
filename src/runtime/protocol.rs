//! JSON-RPC 2.0 framing for the DSH SDK runtime stdio protocol.
//!
//! One JSON object per `\n`-terminated line. A frame with both `id` and
//! `method` is a request, `id` alone is a response, and `method` alone is a
//! notification. Requests are matched to responses by id; server requests are
//! answered by echoing the same id.
//!
//! These helpers are pure (no I/O) so the framing rules are unit-testable
//! without a runtime process.

use serde::Serialize;
use serde_json::Value;

use super::Event;

/// Largest accepted frame body, excluding the terminating newline.
///
/// Bounds the reader's memory against a runaway or corrupted runtime. A larger
/// frame is a fatal protocol violation: the bridge disconnects instead of
/// truncating, because a truncated frame cannot be resynchronized.
pub const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024;

/// Identity of a JSON-RPC request, echoed verbatim between the two ends.
///
/// The bridge sends numeric ids for its own requests. A server request arrives
/// with a string id (the runtime mints `req_<uuid>`), and answering it must
/// reuse exactly that id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RpcId {
    /// A numeric id, as sent by the bridge for its own requests.
    Num(u64),
    /// A string id, as minted by the runtime for server-to-client requests.
    Str(String),
}

impl Serialize for RpcId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            RpcId::Num(value) => serializer.serialize_u64(*value),
            RpcId::Str(value) => serializer.serialize_str(value),
        }
    }
}

impl std::fmt::Display for RpcId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RpcId::Num(n) => write!(f, "{n}"),
            RpcId::Str(s) => write!(f, "{s}"),
        }
    }
}

/// A JSON-RPC error response, preserving the wire `code` and optional `data`.
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    /// Wire error code, absent when the peer sent none.
    pub code: Option<i64>,
    /// Wire error message, shown to the user as-is.
    pub message: String,
    /// Optional structured payload, passed through verbatim.
    pub data: Option<Value>,
}

impl RpcError {
    /// Build an error from a wire `error` object, falling back to a generic
    /// message when the peer omitted `message`.
    pub fn from_value(value: &Value) -> RpcError {
        RpcError {
            code: value.get("code").and_then(Value::as_i64),
            message: value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("JSON-RPC error")
                .to_owned(),
            data: value.get("data").cloned(),
        }
    }

    /// Build a local error (used for timeouts and protocol violations).
    pub fn local(message: impl Into<String>) -> RpcError {
        RpcError {
            code: None,
            message: message.into(),
            data: None,
        }
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.code {
            Some(code) => write!(f, "{code}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for RpcError {}

/// One decoded inbound frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// A response to a bridge request. `error` wins over `result` when both are
    /// present, matching the transport's dispatch rule.
    Response {
        /// Id of the request being answered.
        id: RpcId,
        /// `result` member; `Value::Null` when absent.
        result: Value,
        /// Decoded `error` member.
        error: Option<RpcError>,
    },
    /// A server-to-client request that needs a response.
    Request {
        /// Id to echo in the response.
        id: RpcId,
        /// Method name; unknown names are answered `-32601`.
        method: String,
        /// Params object; non-objects normalize to `{}`.
        params: Value,
    },
    /// A server-to-client notification that needs no response.
    Notification {
        /// Method name; unknown names are dropped.
        method: String,
        /// Params object; non-objects normalize to `{}`.
        params: Value,
    },
    /// A syntactically valid frame that carries neither `id` nor `method`, or
    /// an array. The transport ignores these.
    Ignored,
}

/// Why a line could not be classified.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameError {
    /// The line is not valid JSON.
    Malformed(String),
    /// The line is JSON but not an object.
    NotAnObject,
}

impl std::fmt::Display for FrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FrameError::Malformed(message) => write!(f, "malformed JSON: {message}"),
            FrameError::NotAnObject => f.write_str("frame is not a JSON object"),
        }
    }
}

/// Classify one line into a [`Frame`].
///
/// Mirrors the runtime's transport: requests always carry an `id` *and* a
/// `method`, responses an `id` alone, notifications a `method` alone.
pub fn classify(line: &str) -> Result<Frame, FrameError> {
    let value: Value =
        serde_json::from_str(line).map_err(|error| FrameError::Malformed(error.to_string()))?;
    let object = value.as_object().ok_or(FrameError::NotAnObject)?;
    let id = object.get("id").and_then(parse_id);
    let method = object.get("method").and_then(Value::as_str);
    match (id, method) {
        (Some(id), Some(method)) => Ok(Frame::Request {
            id,
            method: method.to_owned(),
            params: normalize_params(object.get("params")),
        }),
        (Some(id), None) => Ok(Frame::Response {
            id,
            result: object.get("result").cloned().unwrap_or(Value::Null),
            error: object.get("error").and_then(|error| {
                if error.is_object() {
                    Some(RpcError::from_value(error))
                } else {
                    None
                }
            }),
        }),
        (None, Some(method)) => Ok(Frame::Notification {
            method: method.to_owned(),
            params: normalize_params(object.get("params")),
        }),
        (None, None) => Ok(Frame::Ignored),
    }
}

/// Decode a JSON-RPC id; strings and non-negative numbers are legal.
fn parse_id(value: &Value) -> Option<RpcId> {
    match value {
        Value::Number(number) => number.as_u64().map(RpcId::Num),
        Value::String(text) => Some(RpcId::Str(text.clone())),
        _ => None,
    }
}

/// JSON-RPC params must be an object; arrays and scalars collapse to `{}`,
/// exactly as the runtime normalizes them.
fn normalize_params(params: Option<&Value>) -> Value {
    match params {
        Some(value) if value.is_object() => value.clone(),
        _ => Value::Object(serde_json::Map::new()),
    }
}

/// Build a client request frame with a numeric id.
pub fn request_frame(id: u64, method: &str, params: Option<Value>) -> Value {
    let mut frame = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method });
    if let Some(params) = params {
        frame["params"] = params;
    }
    frame
}

/// Build a successful response to a server request, echoing its id verbatim.
pub fn response_frame(id: &RpcId, result: Value) -> Value {
    let mut frame = serde_json::json!({ "jsonrpc": "2.0", "result": result });
    frame["id"] = serde_json::to_value(id).unwrap_or(Value::Null);
    frame
}

/// Build an error response to a server request, echoing its id verbatim.
pub fn error_frame(id: &RpcId, code: i64, message: &str) -> Value {
    let mut frame = serde_json::json!({
        "jsonrpc": "2.0",
        "error": { "code": code, "message": message },
    });
    frame["id"] = serde_json::to_value(id).unwrap_or(Value::Null);
    frame
}

/// One bounded read attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineRead {
    /// A complete line (without the trailing `\n`).
    Line(String),
    /// The frame exceeded [`MAX_FRAME_BYTES`]; the stream is no longer
    /// trustworthy and the caller must disconnect.
    TooLong,
    /// The stream ended. `partial` bytes were read without a newline.
    Eof {
        /// Bytes received after the last newline, if any.
        partial: bool,
    },
}

/// Read one `\n`-terminated line with a hard byte bound.
///
/// Uses [`std::io::BufRead::fill_buf`] so the buffer never grows past
/// `limit` bytes, unlike `read_until`, which can allocate an unbounded line
/// before returning.
pub fn read_bounded_line<R: std::io::BufRead>(
    reader: &mut R,
    buffer: &mut Vec<u8>,
    limit: usize,
) -> std::io::Result<LineRead> {
    buffer.clear();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            let partial = !buffer.is_empty();
            return Ok(LineRead::Eof { partial });
        }
        if let Some(newline) = available.iter().position(|byte| *byte == b'\n') {
            if buffer.len() + newline > limit {
                // Consume through the newline so a caller that chooses to keep
                // reading stays aligned with the next frame.
                reader.consume(newline + 1);
                return Ok(LineRead::TooLong);
            }
            buffer.extend_from_slice(&available[..newline]);
            reader.consume(newline + 1);
            return Ok(LineRead::Line(String::from_utf8_lossy(buffer).into_owned()));
        }
        if buffer.len() + available.len() > limit {
            return Ok(LineRead::TooLong);
        }
        let consumed = available.len();
        buffer.extend_from_slice(available);
        reader.consume(consumed);
    }
}

/// Outcome of a server-to-client request.
pub(crate) enum ServerCall {
    /// A request the UI must answer.
    Event(Event),
    /// A method the bridge does not implement; answered `-32601`.
    Unsupported(String),
    /// A known method with malformed params; answered `-32602`.
    Invalid(String),
}

/// Map a server request to an event without blocking the reader.
pub(crate) fn server_call(id: &RpcId, method: &str, params: &Value) -> ServerCall {
    match method {
        "approval/request" => {
            let Some(session_id) = string_field(params, "sessionId") else {
                return ServerCall::Invalid("approval/request requires sessionId".to_owned());
            };
            let Some(tool_name) = string_field(params, "toolName") else {
                return ServerCall::Invalid("approval/request requires toolName".to_owned());
            };
            ServerCall::Event(Event::ApprovalRequest {
                id: id.clone(),
                session_id,
                tool_name,
                call_id: string_field(params, "callId"),
                reason: string_field(params, "reason"),
            })
        }
        "user-question/ask" => {
            let Some(request_id) = string_field(params, "requestId") else {
                return ServerCall::Invalid("user-question/ask requires requestId".to_owned());
            };
            let Some(session_id) = string_field(params, "sessionId") else {
                return ServerCall::Invalid("user-question/ask requires sessionId".to_owned());
            };
            let Some(questions) = params.get("questions").and_then(Value::as_array) else {
                return ServerCall::Invalid(
                    "user-question/ask requires a questions array".to_owned(),
                );
            };
            ServerCall::Event(Event::UserQuestion {
                id: id.clone(),
                request_id,
                session_id,
                questions: questions.clone(),
            })
        }
        other => ServerCall::Unsupported(other.to_owned()),
    }
}

/// Map a notification to an event; unknown methods are dropped.
pub(crate) fn notification_event(method: &str, params: &Value) -> Option<Event> {
    match method {
        "session.event" => Some(Event::Session {
            session_id: string_field(params, "sessionId")?,
            event: params.get("event")?.clone(),
        }),
        "session.assistant-stream" => {
            let (session_id, frame) = super::assistant_stream::parse(params)?;
            Some(Event::AssistantStream { session_id, frame })
        }
        "session.status" => Some(Event::SessionStatus {
            session_id: string_field(params, "sessionId")?,
            status: string_field(params, "status")?,
        }),
        "user-question.cancelled" => Some(Event::UserQuestionCancelled {
            request_id: string_field(params, "requestId")?,
        }),
        "session.query.completed" => Some(Event::QueryCompleted {
            session_id: string_field(params, "sessionId")?,
            command_id: string_field(params, "commandId")?,
            final_response: string_field(params, "finalResponse").unwrap_or_default(),
            finish_reason: string_field(params, "finishReason").unwrap_or_default(),
        }),
        "schedule.changed" => Some(Event::ScheduleChanged),
        "plugins.install-state" => Some(Event::PluginInstallState {
            request_id: string_field(params, "requestId")?,
            phase: string_field(params, "phase").unwrap_or_default(),
            attempt_index: params
                .get("attempt")
                .and_then(|attempt| attempt.get("index"))
                .and_then(Value::as_u64),
            attempt_total: params
                .get("attempt")
                .and_then(|attempt| attempt.get("total"))
                .and_then(Value::as_u64),
        }),
        "jobs.changed" => Some(Event::JobsChanged {
            session_id: string_field(params, "sessionId"),
            job_id: string_field(params, "jobId")?,
            kind: string_field(params, "type").unwrap_or_default(),
        }),
        "subagent.started" => Some(Event::SubagentStarted {
            parent_session_id: string_field(params, "parentSessionId")?,
            child_session_id: string_field(params, "childSessionId")?,
        }),
        "subagent.finished" => Some(Event::SubagentFinished {
            parent_session_id: string_field(params, "parentSessionId")?,
            child_session_id: string_field(params, "childSessionId")?,
            status: string_field(params, "status").unwrap_or_else(|| "error".to_owned()),
            last_message: params.get("lastAssistantMessage").and_then(text_of_blocks),
        }),
        _ => None,
    }
}

/// Validate the handshake result beyond the transport's shape checks.
pub(crate) fn validate_initialize(result: &Value) -> Result<(), String> {
    match result.pointer("/serverInfo/name").and_then(Value::as_str) {
        Some(name) if !name.is_empty() => Ok(()),
        _ => Err("initialize returned no server identity".to_owned()),
    }
}

/// Wire-stable server identity from an `initialize` result.
pub(crate) fn server_name(result: &Value) -> String {
    result
        .pointer("/serverInfo/name")
        .and_then(Value::as_str)
        .unwrap_or("deepseek-harness-sdk-runtime")
        .to_owned()
}

/// Concatenate the text blocks of a content-block array, if any.
fn text_of_blocks(value: &Value) -> Option<String> {
    let blocks = value.as_array()?;
    let text: String = blocks
        .iter()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    if text.is_empty() { None } else { Some(text) }
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    req_str(value, key)
}

mod wire;

pub use self::wire::{bool_or, opt_str, req_str, rows_req, str_or, u64_field, u64_or};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor};

    #[test]
    fn classifies_response() {
        let frame = classify(r#"{"jsonrpc":"2.0","id":7,"result":{"ok":true}}"#).expect("valid");
        match frame {
            Frame::Response { id, result, error } => {
                assert_eq!(id, RpcId::Num(7));
                assert!(error.is_none());
                assert_eq!(result["ok"], Value::Bool(true));
            }
            other => panic!("expected response, got {other:?}"),
        }
    }

    #[test]
    fn classifies_error_response() {
        let frame = classify(
            r#"{"jsonrpc":"2.0","id":"abc","error":{"code":-32603,"message":"boom","data":{"x":1}}}"#,
        )
        .expect("valid");
        match frame {
            Frame::Response { id, error, .. } => {
                assert_eq!(id, RpcId::Str("abc".into()));
                let error = error.expect("error member");
                assert_eq!(error.code, Some(-32603));
                assert_eq!(error.message, "boom");
                assert_eq!(error.data.expect("data")["x"], 1);
            }
            other => panic!("expected response, got {other:?}"),
        }
    }

    #[test]
    fn classifies_request_with_string_id() {
        let frame = classify(
            r#"{"jsonrpc":"2.0","id":"req_1","method":"approval/request","params":{"sessionId":"s"}}"#,
        )
        .expect("valid");
        match frame {
            Frame::Request { id, method, params } => {
                assert_eq!(id, RpcId::Str("req_1".into()));
                assert_eq!(method, "approval/request");
                assert_eq!(params["sessionId"], "s");
            }
            other => panic!("expected request, got {other:?}"),
        }
    }

    #[test]
    fn classifies_notification_and_normalizes_params() {
        let frame = classify(r#"{"jsonrpc":"2.0","method":"session.status","params":[1,2]}"#)
            .expect("valid");
        match frame {
            Frame::Notification { method, params } => {
                assert_eq!(method, "session.status");
                assert_eq!(params, serde_json::json!({}));
            }
            other => panic!("expected notification, got {other:?}"),
        }
    }

    #[test]
    fn ignores_object_without_id_or_method() {
        assert_eq!(
            classify(r#"{"jsonrpc":"2.0"}"#).expect("valid"),
            Frame::Ignored
        );
    }

    #[test]
    fn rejects_malformed_json_and_arrays() {
        assert!(matches!(
            classify("not json"),
            Err(FrameError::Malformed(_))
        ));
        assert_eq!(classify("[1,2,3]"), Err(FrameError::NotAnObject));
    }

    #[test]
    fn echoes_server_request_id_in_response() {
        let frame = response_frame(
            &RpcId::Str("req_9".into()),
            serde_json::json!({"outcome":"cancelled"}),
        );
        assert_eq!(frame["id"], Value::String("req_9".into()));
        assert_eq!(frame["result"]["outcome"], "cancelled");

        let error = error_frame(&RpcId::Str("req_9".into()), -32601, "method not found");
        assert_eq!(error["id"], Value::String("req_9".into()));
        assert_eq!(error["error"]["code"], -32601);
    }

    #[test]
    fn reads_lines_and_reports_eof() {
        let mut reader = BufReader::new(Cursor::new(b"{\"a\":1}\n{\"b\":2}\n".to_vec()));
        let mut buffer = Vec::new();
        assert_eq!(
            read_bounded_line(&mut reader, &mut buffer, 1024).expect("read"),
            LineRead::Line("{\"a\":1}".into())
        );
        assert_eq!(
            read_bounded_line(&mut reader, &mut buffer, 1024).expect("read"),
            LineRead::Line("{\"b\":2}".into())
        );
        assert_eq!(
            read_bounded_line(&mut reader, &mut buffer, 1024).expect("read"),
            LineRead::Eof { partial: false }
        );
    }

    #[test]
    fn reports_partial_line_at_eof() {
        let mut reader = BufReader::new(Cursor::new(b"{\"a\":".to_vec()));
        let mut buffer = Vec::new();
        assert_eq!(
            read_bounded_line(&mut reader, &mut buffer, 1024).expect("read"),
            LineRead::Eof { partial: true }
        );
    }

    #[test]
    fn rejects_oversized_frame_without_growing_buffer() {
        let payload = format!("{}\n", "x".repeat(4096));
        let mut reader = BufReader::new(Cursor::new(payload.into_bytes()));
        let mut buffer = Vec::new();
        assert_eq!(
            read_bounded_line(&mut reader, &mut buffer, 64).expect("read"),
            LineRead::TooLong
        );
        assert!(buffer.len() <= 64, "buffer grew to {}", buffer.len());
    }

    #[test]
    fn parses_missing_result_as_null() {
        let frame = classify(r#"{"id":1}"#).expect("valid");
        match frame {
            Frame::Response { result, .. } => assert_eq!(result, Value::Null),
            other => panic!("expected response, got {other:?}"),
        }
    }

    // ---- wire payload -> Event mapping ----

    #[test]
    fn maps_session_event_notification() {
        let event = notification_event(
            "session.event",
            &serde_json::json!({"sessionId":"s1","event":{"type":"turn/start","seq":0,"data":{"turn":1}}}),
        )
        .expect("event");
        match event {
            Event::Session { session_id, event } => {
                assert_eq!(session_id, "s1");
                assert_eq!(event["type"], "turn/start");
            }
            other => panic!("expected session event, got {other:?}"),
        }
    }

    #[test]
    fn maps_session_status_notification() {
        let event = notification_event(
            "session.status",
            &serde_json::json!({"sessionId":"s1","status":"running"}),
        )
        .expect("event");
        assert!(matches!(event, Event::SessionStatus { status, .. } if status == "running"));
    }

    #[test]
    fn maps_query_completed_notification() {
        let event = notification_event(
            "session.query.completed",
            &serde_json::json!({"sessionId":"s1","commandId":"c1","finalResponse":"ok","finishReason":"completed"}),
        )
        .expect("event");
        match event {
            Event::QueryCompleted {
                command_id,
                final_response,
                finish_reason,
                ..
            } => {
                assert_eq!(command_id, "c1");
                assert_eq!(final_response, "ok");
                assert_eq!(finish_reason, "completed");
            }
            other => panic!("expected query completion, got {other:?}"),
        }
    }

    #[test]
    fn maps_subagent_finished_text_blocks() {
        let event = notification_event(
            "subagent.finished",
            &serde_json::json!({
                "parentSessionId":"p","childSessionId":"c","status":"ok",
                "lastAssistantMessage":[{"type":"text","text":"done"},{"type":"reasoning","text":"x"}]
            }),
        )
        .expect("event");
        match event {
            Event::SubagentFinished {
                last_message,
                status,
                ..
            } => {
                assert_eq!(last_message.as_deref(), Some("done"));
                assert_eq!(status, "ok");
            }
            other => panic!("expected subagent finished, got {other:?}"),
        }
    }

    #[test]
    fn omits_last_message_without_text_blocks() {
        let event = notification_event(
            "subagent.finished",
            &serde_json::json!({
                "parentSessionId":"p","childSessionId":"c","status":"error",
                "lastAssistantMessage":[{"type":"reasoning","text":"x"}]
            }),
        )
        .expect("event");
        assert!(matches!(
            event,
            Event::SubagentFinished {
                last_message: None,
                ..
            }
        ));
    }

    #[test]
    fn maps_schedule_changed_notification() {
        let event = notification_event("schedule.changed", &serde_json::json!({})).expect("event");
        assert!(matches!(event, Event::ScheduleChanged));
    }

    #[test]
    fn maps_plugin_install_state_notifications() {
        let event = notification_event(
            "plugins.install-state",
            &serde_json::json!({"requestId": "req-1", "phase": "installing", "attempt": {"registry": null, "index": 1, "total": 2}}),
        )
        .expect("event");
        assert!(
            matches!(event, Event::PluginInstallState { ref request_id, ref phase, attempt_index: Some(1), attempt_total: Some(2) } if request_id == "req-1" && phase == "installing")
        );
        let applying = notification_event(
            "plugins.install-state",
            &serde_json::json!({"requestId": "req-1", "phase": "applying"}),
        )
        .expect("event");
        assert!(matches!(
            applying,
            Event::PluginInstallState {
                attempt_index: None,
                attempt_total: None,
                ..
            }
        ));
        assert!(
            notification_event(
                "plugins.install-state",
                &serde_json::json!({"phase": "applying"})
            )
            .is_none()
        );
    }
    #[test]
    fn maps_jobs_changed_notifications() {
        let owned = notification_event(
            "jobs.changed",
            &serde_json::json!({"jobId": "bash-1", "type": "output", "sessionId": "sess-1"}),
        )
        .expect("event");
        assert!(
            matches!(owned, Event::JobsChanged { session_id: Some(ref id), kind: ref k, .. } if id == "sess-1" && k == "output")
        );
        let unowned = notification_event(
            "jobs.changed",
            &serde_json::json!({"jobId": "bash-2", "type": "settled"}),
        )
        .expect("event");
        assert!(
            matches!(unowned, Event::JobsChanged { session_id: None, kind: ref k, .. } if k == "settled")
        );
        assert!(
            notification_event("jobs.changed", &serde_json::json!({"type": "output"})).is_none()
        );
    }

    #[test]
    fn drops_unknown_notifications_and_malformed_events() {
        assert!(notification_event("session.ping", &serde_json::json!({})).is_none());
        assert!(
            notification_event("session.event", &serde_json::json!({"sessionId":"s"})).is_none()
        );
    }

    #[test]
    fn maps_approval_and_question_requests() {
        let approval = server_call(
            &RpcId::Str("req_1".into()),
            "approval/request",
            &serde_json::json!({"sessionId":"s","toolName":"write","callId":"c","reason":"r"}),
        );
        match approval {
            ServerCall::Event(Event::ApprovalRequest {
                id,
                tool_name,
                call_id,
                ..
            }) => {
                assert_eq!(id, RpcId::Str("req_1".into()));
                assert_eq!(tool_name, "write");
                assert_eq!(call_id.as_deref(), Some("c"));
            }
            _ => panic!("expected approval event"),
        }

        let question = server_call(
            &RpcId::Str("req_2".into()),
            "user-question/ask",
            &serde_json::json!({"requestId":"q","sessionId":"s","questions":[{"id":"a"}]}),
        );
        match question {
            ServerCall::Event(Event::UserQuestion {
                questions,
                request_id,
                ..
            }) => {
                assert_eq!(questions.len(), 1);
                assert_eq!(request_id, "q");
            }
            _ => panic!("expected question event"),
        }
    }

    #[test]
    fn rejects_malformed_requests_and_marks_unknown_ones() {
        assert!(matches!(
            server_call(&RpcId::Num(1), "approval/request", &serde_json::json!({})),
            ServerCall::Invalid(_)
        ));
        assert!(matches!(
            server_call(&RpcId::Num(1), "session/prompt", &serde_json::json!({})),
            ServerCall::Unsupported(method) if method == "session/prompt"
        ));
    }

    #[test]
    fn validates_initialize_identity() {
        assert!(
            validate_initialize(
                &serde_json::json!({"serverInfo":{"name":"deepseek-harness-sdk-runtime"}})
            )
            .is_ok()
        );
        assert_eq!(
            server_name(&serde_json::json!({"serverInfo":{"name":"x"}})),
            "x"
        );
        assert!(validate_initialize(&serde_json::json!({"serverInfo":{}})).is_err());
        assert!(validate_initialize(&serde_json::json!({})).is_err());
    }
}
