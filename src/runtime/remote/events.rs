//! $events downlink frames and waterfall outcomes (stream-protocol.ts).
//!
//! The $events logical stream first carries {type:ready, clientId, host}
//! binding later HTTP results to this generation. After that it carries
//! {type:emit, event, args} notifications, {type:waterfall, event, eventId,
//! agentId, request} pending approvals/questions, and {type:cancel, eventId}
//! when a pending waterfall settles elsewhere (written below). Answers go
//! back over unary $events/result, never over the socket.

use serde_json::{Value, json};

/// One parsed $events downlink item.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum DownlinkFrame {
    /// Stream ready: binds this generation's clientId and host facts.
    Ready {
        /// Generation identity for $events/result calls.
        client_id: String,
        /// Host home directory, for path abbreviation in the UI.
        host_home: String,
    },
    /// Host notification to forward (event name plus args array).
    Emit {
        /// Cordis event name.
        event: String,
        /// Event arguments as sent by the host.
        args: Value,
    },
    /// Pending Agent-scoped waterfall awaiting an answer.
    Waterfall {
        /// Waterfall event name (permission request / user question).
        event: String,
        /// Correlation id echoed in the $events/result answer.
        event_id: String,
        /// Agent the request is scoped to (wire session identity).
        agent_id: String,
        /// JSON request fields with agent/signal projected out.
        request: Value,
    },
    /// A pending waterfall settled by another answering client.
    Cancel {
        /// Correlation id of the settled waterfall.
        event_id: String,
    },
}

/// Parse one $events item value into a typed frame. Unknown types are an
/// error: silently dropping a waterfall would hang the host-side caller.
pub(super) fn parse_downlink(value: &Value) -> Result<DownlinkFrame, String> {
    let Some(object) = value.as_object() else {
        return Err("$events item is not an object".to_owned());
    };
    let text = |key: &str| {
        object
            .get(key)
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
    };
    match object.get("type").and_then(Value::as_str) {
        Some("ready") => Ok(DownlinkFrame::Ready {
            client_id: text("clientId")
                .filter(|id| !id.is_empty())
                .ok_or_else(|| "ready frame carries no clientId".to_owned())?,
            host_home: object
                .get("host")
                .and_then(Value::as_object)
                .and_then(|host| host.get("home"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        }),
        Some("emit") => Ok(DownlinkFrame::Emit {
            event: text("event").ok_or_else(|| "emit frame carries no event".to_owned())?,
            args: object.get("args").cloned().unwrap_or(Value::Null),
        }),
        Some("waterfall") => Ok(DownlinkFrame::Waterfall {
            event: text("event").ok_or_else(|| "waterfall frame carries no event".to_owned())?,
            event_id: text("eventId")
                .filter(|id| !id.is_empty())
                .ok_or_else(|| "waterfall frame carries no eventId".to_owned())?,
            agent_id: text("agentId").unwrap_or_default(),
            request: object.get("request").cloned().unwrap_or(Value::Null),
        }),
        Some("cancel") => Ok(DownlinkFrame::Cancel {
            event_id: text("eventId")
                .filter(|id| !id.is_empty())
                .ok_or_else(|| "cancel frame carries no eventId".to_owned())?,
        }),
        other => Err(format!("unknown $events frame type {other:?}")),
    }
}

/// Outcome: this client declines to answer; the waterfall continues to the
/// next listener (or settles unanswered host-side).
pub(super) fn next_outcome() -> Value {
    json!({ "kind": "next" })
}

/// Outcome: this client answers with a result value.
pub(super) fn result_outcome(value: Value) -> Value {
    json!({ "kind": "result", "value": value })
}

/// Outcome: this client rejects the waterfall with a wire-safe error.
pub(super) fn rejected_outcome(
    name: &str,
    message: &str,
    code: Option<&str>,
    details: Option<Value>,
) -> Value {
    let mut error = json!({ "name": name, "message": message });
    if let Some(code) = code {
        error["code"] = json!(code);
    }
    if let Some(details) = details {
        error["details"] = details;
    }
    json!({ "kind": "rejected", "error": error })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ready_emit_waterfall_and_cancel() {
        assert_eq!(
            parse_downlink(
                &json!({ "type": "ready", "clientId": "c1", "host": { "home": "/home/op" } })
            )
            .unwrap(),
            DownlinkFrame::Ready {
                client_id: "c1".to_owned(),
                host_home: "/home/op".to_owned()
            }
        );
        assert_eq!(
            parse_downlink(&json!({ "type": "emit", "event": "session.updated", "args": [1, 2] }))
                .unwrap(),
            DownlinkFrame::Emit {
                event: "session.updated".to_owned(),
                args: json!([1, 2])
            }
        );
        assert_eq!(
            parse_downlink(&json!({ "type": "waterfall", "event": "agent.tool.approval", "eventId": "e1", "agentId": "s1", "request": { "toolName": "shell" } })).unwrap(),
            DownlinkFrame::Waterfall {
                event: "agent.tool.approval".to_owned(),
                event_id: "e1".to_owned(),
                agent_id: "s1".to_owned(),
                request: json!({ "toolName": "shell" }),
            }
        );
        assert_eq!(
            parse_downlink(&json!({ "type": "cancel", "eventId": "e1" })).unwrap(),
            DownlinkFrame::Cancel {
                event_id: "e1".to_owned()
            }
        );
    }

    #[test]
    fn rejects_malformed_downlink_frames() {
        assert!(parse_downlink(&json!({ "type": "ready" })).is_err());
        assert!(parse_downlink(&json!({ "type": "waterfall", "event": "x" })).is_err());
        assert!(parse_downlink(&json!({ "type": "mystery" })).is_err());
        assert!(parse_downlink(&json!("text")).is_err());
    }

    #[test]
    fn builds_outcomes() {
        assert_eq!(next_outcome(), json!({ "kind": "next" }));
        assert_eq!(
            result_outcome(json!({ "outcome": "allowed-once" })),
            json!({ "kind": "result", "value": { "outcome": "allowed-once" } })
        );
        assert_eq!(
            rejected_outcome("Error", "no", Some("x/y"), None),
            json!({ "kind": "rejected", "error": { "name": "Error", "message": "no", "code": "x/y" } })
        );
    }
}
