//! Bridge method -> gateway endpoint plans for session-scoped methods.
//!
//! Pure translation: SDK-shaped params become gateway wire args keyed by the
//! endpoint's TypertRemoteMap parameter names (generated remote-client
//! tables under packages/*/lib). Result reshaping happens in backend.rs
//! where the SDK-shaped result the UI parses is synthesized.
//!
//! Session scope here: session/query (prompt and native commands), resume
//! via follow, rename, fork, retry, queue mutations, files/upload, and
//! session/list. Admin methods (plugins, market, settings, credentials,
//! schedule, account, feedback, presets) live in the admin plan table added
//! by a later slice; anything unmapped is typed-unsupported, never a silent
//! local fallback.

use serde_json::{Value, json};

/// What the remote backend should do for one Bridge dispatch.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Plan {
    /// One unary gateway call; the result passes through reshaped by caller.
    Unary {
        /// TypertRemoteMap endpoint, for example session/rename.
        endpoint: String,
        /// Wire args object keyed by endpoint parameter names.
        args: Value,
    },
    /// session/query as a prompt (gateway session/prompt).
    Prompt {
        /// Target session.
        session_id: String,
        /// Client-minted prompt request id (gateway SessionRequestId).
        request_id: String,
        /// Optional preset to select on the session before prompting.
        agent_preset: Option<String>,
        /// Gateway prompt request object (without the args wrapper).
        request: Value,
    },
    /// session/query as a native command line (gateway commands/execute).
    /// The gateway prompt endpoint does not route slash commands; the Web
    /// client calls commands/execute directly, and so does this mapper.
    Command {
        /// Target session (the Agent identity).
        session_id: String,
        /// Optional preset to select before executing.
        agent_preset: Option<String>,
        /// Full command line including the leading slash.
        line: String,
        /// Submitted attachments in gateway command shape.
        attachments: Value,
    },
    /// session/resume composed from a session/follow stream.
    Resume {
        /// Session to follow and activate.
        session_id: String,
    },
    /// No gateway equivalent in remote mode: the backend answers a typed
    /// remoteUnsupported error for this method.
    Unsupported,
}

fn text_field(params: &Value, key: &str) -> String {
    params.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn opt_text_field(params: &Value, key: &str) -> Option<String> {
    params.get(key).and_then(Value::as_str).filter(|text| !text.is_empty()).map(ToOwned::to_owned)
}

/// Translate one Bridge method plus SDK params into a gateway plan.
pub(super) fn plan(method: &str, params: &Value) -> Plan {
    match method {
        "session/query" => prompt_or_command_plan(params),
        "session/resume" => Plan::Resume { session_id: text_field(params, "sessionId") },
        "session/list" => Plan::Unary {
            endpoint: "session/list".to_owned(),
            args: json!({ "_request": {} }),
        },
        "session/rename" => Plan::Unary {
            endpoint: "session/rename".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "title": text_field(params, "title") } }),
        },
        "session/fork" => {
            let mut request = json!({ "sessionId": text_field(params, "sessionId") });
            if let Some(at_seq) = params.get("atSeq") {
                request["atSeq"] = at_seq.clone();
            }
            Plan::Unary { endpoint: "session/fork".to_owned(), args: json!({ "request": request }) }
        }
        "session/retry" => retry_plan(params),
        "session/queue/edit" => queue_plan(params, json!({ "kind": "edit", "content": [{ "type": "text", "text": text_field(params, "text") }] })),
        "session/queue/remove" => queue_plan(params, json!({ "kind": "remove" })),
        "session/queue/steer" => queue_plan(params, json!({ "kind": "steer" })),
        "files/upload" => Plan::Unary {
            endpoint: "fileUploads/upload".to_owned(),
            args: json!({
                "agentId": text_field(params, "sessionId"),
                "request": { "data": text_field(params, "data"), "name": text_field(params, "name") },
            }),
        },
        _ => Plan::Unsupported,
    }
}

fn queue_plan(params: &Value, action: Value) -> Plan {
    Plan::Unary {
        endpoint: "session/updateQueue".to_owned(),
        args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "itemId": text_field(params, "itemId"), "action": action } }),
    }
}

/// session/retry is an empty gateway prompt: the host records source kind
/// retry for empty content (session-controller prompt).
fn retry_plan(params: &Value) -> Plan {
    let session_id = text_field(params, "sessionId");
    let request_id = uuid::Uuid::new_v4().to_string();
    Plan::Prompt {
        session_id: session_id.clone(),
        request_id: request_id.clone(),
        agent_preset: None,
        request: json!({ "requestId": request_id, "sessionId": session_id, "mode": "queue", "content": [] }),
    }
}

/// session/query: a leading slash in the first text block routes to
/// commands/execute (matching the Web client); everything else is a prompt
/// with content reshaped to PromptContentPart (mimeType -> mediaType).
fn prompt_or_command_plan(params: &Value) -> Plan {
    let session_id = text_field(params, "sessionId");
    let agent_preset = opt_text_field(params, "agentPreset");
    let blocks = params.get("contentBlocks").and_then(Value::as_array).cloned().unwrap_or_default();
    let first_text = blocks.iter().find(|block| block.get("type").and_then(Value::as_str) == Some("text"));
    let first_text_value = first_text.and_then(|block| block.get("text")).and_then(Value::as_str).unwrap_or_default();
    if first_text_value.trim_start().starts_with('/') {
        let attachments: Vec<Value> = blocks
            .iter()
            .filter_map(|block| match block.get("type").and_then(Value::as_str) {
                Some("image") => {
                    let mut attachment = json!({
                        "type": "image",
                        "data": block.get("data").and_then(Value::as_str).unwrap_or_default(),
                        "mediaType": block.get("mimeType").and_then(Value::as_str).unwrap_or_default(),
                    });
                    if let Some(name) = block.get("name").and_then(Value::as_str) {
                        attachment["name"] = json!(name);
                    }
                    Some(attachment)
                }
                Some("file") => Some(json!({ "type": "file", "receiptId": block.get("receiptId").and_then(Value::as_str).unwrap_or_default() })),
                _ => None,
            })
            .collect();
        return Plan::Command {
            session_id,
            agent_preset,
            line: first_text_value.to_owned(),
            attachments: Value::Array(attachments),
        };
    }
    let content: Vec<Value> = blocks
        .iter()
        .map(|block| match block.get("type").and_then(Value::as_str) {
            Some("image") => {
                let mut part = json!({
                    "type": "image",
                    "mediaType": block.get("mimeType").and_then(Value::as_str).unwrap_or_default(),
                    "data": block.get("data").and_then(Value::as_str).unwrap_or_default(),
                });
                if let Some(name) = block.get("name").and_then(Value::as_str) {
                    part["name"] = json!(name);
                }
                part
            }
            Some("file") => json!({ "type": "file", "receiptId": block.get("receiptId").and_then(Value::as_str).unwrap_or_default() }),
            _ => json!({ "type": "text", "text": block.get("text").and_then(Value::as_str).unwrap_or_default() }),
        })
        .collect();
    let request_id = uuid::Uuid::new_v4().to_string();
    let mut request = json!({
        "requestId": request_id,
        "sessionId": session_id,
        "mode": "queue",
        "content": content,
    });
    if let Some(zone) = params.get("timeZone").and_then(Value::as_str) {
        request["clientTimeZone"] = json!(zone);
    }
    Plan::Prompt { session_id, request_id, agent_preset, request }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_rename_fork_and_queue() {
        assert_eq!(
            plan("session/rename", &json!({ "sessionId": "s1", "title": "New" })),
            Plan::Unary { endpoint: "session/rename".to_owned(), args: json!({ "request": { "sessionId": "s1", "title": "New" } }) }
        );
        assert_eq!(
            plan("session/fork", &json!({ "sessionId": "s1", "atSeq": 7 })),
            Plan::Unary { endpoint: "session/fork".to_owned(), args: json!({ "request": { "sessionId": "s1", "atSeq": 7 } }) }
        );
        assert_eq!(
            plan("session/queue/edit", &json!({ "sessionId": "s1", "itemId": "m1", "text": "again" })),
            Plan::Unary { endpoint: "session/updateQueue".to_owned(), args: json!({ "request": { "sessionId": "s1", "itemId": "m1", "action": { "kind": "edit", "content": [{ "type": "text", "text": "again" }] } } }) }
        );
        assert_eq!(
            plan("session/queue/steer", &json!({ "sessionId": "s1", "itemId": "m1" })),
            Plan::Unary { endpoint: "session/updateQueue".to_owned(), args: json!({ "request": { "sessionId": "s1", "itemId": "m1", "action": { "kind": "steer" } } }) }
        );
    }

    #[test]
    fn maps_session_list_and_upload() {
        assert_eq!(
            plan("session/list", &json!({})),
            Plan::Unary { endpoint: "session/list".to_owned(), args: json!({ "_request": {} }) }
        );
        assert_eq!(
            plan("files/upload", &json!({ "sessionId": "s1", "name": "a.txt", "data": "AA==" })),
            Plan::Unary { endpoint: "fileUploads/upload".to_owned(), args: json!({ "agentId": "s1", "request": { "data": "AA==", "name": "a.txt" } }) }
        );
    }

    #[test]
    fn maps_plain_prompt_with_media_type_reshape() {
        let planned = plan("session/query", &json!({
            "sessionId": "s1",
            "timeZone": "UTC",
            "contentBlocks": [
                { "type": "text", "text": "hello" },
                { "type": "image", "mimeType": "image/png", "data": "AA==", "name": "p.png" },
                { "type": "file", "receiptId": "r1" },
            ],
        }));
        let Plan::Prompt { session_id, request, .. } = planned else { panic!("expected prompt plan, got {planned:?}") };
        assert_eq!(session_id, "s1");
        assert_eq!(request["mode"], "queue");
        assert_eq!(request["clientTimeZone"], "UTC");
        assert_eq!(request["content"][0], json!({ "type": "text", "text": "hello" }));
        assert_eq!(request["content"][1], json!({ "type": "image", "mediaType": "image/png", "data": "AA==", "name": "p.png" }));
        assert_eq!(request["content"][2], json!({ "type": "file", "receiptId": "r1" }));
        assert!(request["requestId"].as_str().is_some_and(|id| !id.is_empty()));
    }

    #[test]
    fn maps_slash_line_to_command_plan() {
        let planned = plan("session/query", &json!({
            "sessionId": "s1",
            "contentBlocks": [{ "type": "text", "text": "/compact" }],
        }));
        assert_eq!(
            planned,
            Plan::Command { session_id: "s1".to_owned(), agent_preset: None, line: "/compact".to_owned(), attachments: json!([]) }
        );
    }

    #[test]
    fn maps_retry_to_empty_prompt_and_resume() {
        match plan("session/retry", &json!({ "sessionId": "s1" })) {
            Plan::Prompt { request, .. } => {
                assert_eq!(request["content"], json!([]));
                assert_eq!(request["sessionId"], "s1");
            }
            other => panic!("expected retry prompt, got {other:?}"),
        }
        assert_eq!(plan("session/resume", &json!({ "sessionId": "s1" })), Plan::Resume { session_id: "s1".to_owned() });
    }

    #[test]
    fn leaves_unmapped_methods_unsupported() {
        assert_eq!(plan("session/working-directory/set", &json!({ "sessionId": "s1", "path": "/x" })), Plan::Unsupported);
        assert_eq!(plan("plugins/list", &json!({})), Plan::Unsupported);
    }
}
