//! Named argument builders and session prompt plans for method mapping.

use serde_json::{Value, json};

use super::{Plan, text_field};
use crate::runtime::protocol::opt_str;

/// agentPresets/composition wire args: the preset identity only when named.
pub(super) fn preset_composition_args(params: &Value) -> Value {
    match opt_str(params, "agentPreset") {
        Some(agent_preset) => json!({ "agentPreset": agent_preset }),
        None => json!({}),
    }
}

/// agentPresets/setDefault wire args, forwarding the revision fence when supplied.
pub(super) fn preset_set_default_args(params: &Value) -> Value {
    let mut args = json!({ "agentPreset": text_field(params, "agentPreset") });
    if let Some(revision) = params.get("expectedRevision") {
        args["expectedRevision"] = revision.clone();
    }
    args
}

/// pluginManager/installBundle options: forward the named install controls when supplied.
pub(super) fn plugin_install_options(params: &Value) -> Value {
    let mut options =
        json!({ "enabled": params.get("enabled").and_then(Value::as_bool).unwrap_or(true) });
    if let Some(request_id) = opt_str(params, "requestId") {
        options["requestId"] = json!(request_id);
    }
    if let Some(approved) = params.get("approvedBuilds") {
        options["approvedBuilds"] = approved.clone();
    }
    if let Some(registry) = params.get("registry") {
        options["registry"] = registry.clone();
    }
    if let Some(save_exact) = params.get("saveExact").and_then(Value::as_bool) {
        options["saveExact"] = json!(save_exact);
    }
    options
}

/// pluginManager/inspect options: the registry asked first, only when supplied.
pub(super) fn plugin_inspect_options(params: &Value) -> Value {
    match params.get("registry") {
        Some(registry) => json!({ "registry": registry.clone() }),
        None => json!({}),
    }
}

/// speech/transcribe gateway request: canonical WAV base64 with optional selection hints.
pub(super) fn speech_transcribe_request(params: &Value) -> Value {
    let mut request = json!({ "audioBase64": text_field(params, "audioBase64") });
    for key in ["providerId", "language"] {
        if let Some(value) = opt_str(params, key) {
            request[key] = json!(value);
        }
    }
    request
}

/// speech/prepare gateway args: provider identity plus optional preparation options.
pub(super) fn speech_prepare_args(params: &Value) -> Value {
    let mut args = json!({ "providerId": text_field(params, "providerId") });
    if let Some(options) = params.get("options") {
        args["options"] = options.clone();
    }
    args
}

/// cotTranslation/translate gateway args: the Bridge shim nests the
/// TranslationRequest under `request` (the wire shape); flat params are
/// assembled into the same nested request for direct dispatchers.
pub(super) fn cot_translation_args(params: &Value) -> Value {
    if let Some(request) = params.get("request").filter(|value| value.is_object()) {
        return json!({ "request": request.clone() });
    }
    let mut request = json!({
        "text": text_field(params, "text"),
        "targetLanguage": text_field(params, "targetLanguage"),
    });
    for key in ["sourceLanguage", "provider", "sessionId"] {
        if let Some(value) = opt_str(params, key) {
            request[key] = json!(value);
        }
    }
    json!({ "request": request })
}

/// readAloud/synthesize stream plan: one planned segment under the
/// endpoint's `request` parameter (SegmentRequest). Flat params are the
/// Bridge shim shape; a nested `request` object passes through untouched.
pub(super) fn read_aloud_synthesize_plan(params: &Value) -> Plan {
    if let Some(request) = params.get("request").filter(|value| value.is_object()) {
        let session_id = request
            .get("sessionId")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        return Plan::Stream {
            endpoint: "readAloud/synthesize".to_owned(),
            args: json!({ "request": request.clone() }),
            session_id,
        };
    }
    let session_id = text_field(params, "sessionId");
    Plan::Stream {
        endpoint: "readAloud/synthesize".to_owned(),
        args: json!({
            "request": {
                "sessionId": session_id,
                "messageId": text_field(params, "messageId"),
                "seq": params.get("seq").cloned().unwrap_or(Value::Null),
                "voice": text_field(params, "voice"),
                "start": params.get("start").cloned().unwrap_or(Value::Null),
                "end": params.get("end").cloned().unwrap_or(Value::Null),
            }
        }),
        session_id: Some(session_id),
    }
}

/// claudeCodeMods/watchBand stream args: the session id as `agentId`
/// (TypertRemoteMap key pins flat args; `agentId` is `SessionId`).
pub(super) fn claude_code_mods_watch_args(params: &Value) -> Value {
    let agent_id = opt_str(params, "agentId")
        .or_else(|| opt_str(params, "sessionId"))
        .unwrap_or_default();
    json!({ "agentId": agent_id })
}

/// claudeCodeMods/pressBand wire args: generation the client saw plus
/// the host-held action id it names.
pub(super) fn claude_code_mods_press_args(params: &Value) -> Value {
    let agent_id = opt_str(params, "agentId")
        .or_else(|| opt_str(params, "sessionId"))
        .unwrap_or_default();
    json!({
        "agentId": agent_id,
        "generation": params.get("generation").cloned().unwrap_or(Value::Null),
        "actionId": text_field(params, "actionId"),
    })
}

/// readAloud/sample stream args: voice plus the sample language.
pub(super) fn sample_args(params: &Value) -> Value {
    if let Some(request) = params.get("request").filter(|value| value.is_object()) {
        return json!({ "request": request.clone() });
    }
    json!({
        "request": {
            "voice": text_field(params, "voice"),
            "language": text_field(params, "language"),
        }
    })
}

/// environmentOption/listDirectories wire args: host handle plus path.
pub(super) fn environment_listing_args(params: &Value) -> Value {
    json!({
        "handle": text_field(params, "handle"),
        "path": text_field(params, "path"),
    })
}

/// environmentOption/setSelection wire args: session, host handle, cwd.
pub(super) fn environment_set_selection_args(params: &Value) -> Value {
    json!({
        "sessionId": text_field(params, "sessionId"),
        "handle": text_field(params, "handle"),
        "cwd": text_field(params, "cwd"),
    })
}

/// AccountClientMetadata from a Bridge account params object.
pub(super) fn account_client(params: &Value) -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "locale": text_field(params, "locale"),
        "timezoneOffsetSeconds": params.get("timezoneOffsetSeconds").and_then(Value::as_i64).unwrap_or(0),
    })
}

/// MarketQuery with the SDK server's sort choice: index order for empty
/// text, relevance ranking otherwise (sdk server market search).
pub(super) fn market_query(params: &Value) -> Value {
    let text = text_field(params, "text");
    let mut query = json!({
        "sort": if text.trim().is_empty() { json!({ "kind": "index" }) } else { json!({ "kind": "relevance" }) },
        "offset": params.get("offset").and_then(Value::as_u64).unwrap_or(0),
        "limit": params.get("limit").and_then(Value::as_u64).unwrap_or(20),
    });
    if !text.is_empty() {
        query["text"] = json!(text);
    }
    if let Some(category) = params
        .get("category")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
    {
        query["category"] = json!(category);
    }
    query
}

/// ScheduleEditRequest: id and action always; patch only for update;
/// expectedUpdatedAt only when the caller supplied one.
pub(super) fn schedule_edit_request(params: &Value) -> Value {
    let mut request =
        json!({ "id": text_field(params, "id"), "action": text_field(params, "action") });
    if let Some(patch) = params.get("patch") {
        request["patch"] = patch.clone();
    }
    if let Some(expected) = params.get("expectedUpdatedAt") {
        request["expectedUpdatedAt"] = expected.clone();
    }
    request
}

/// MessageFeedbackPutRequest with optional note/category preserved.
pub(super) fn feedback_put_request(params: &Value) -> Value {
    let mut request = json!({
        "sessionId": text_field(params, "sessionId"),
        "messageId": text_field(params, "messageId"),
        "rating": text_field(params, "rating"),
        "ifVersion": params.get("ifVersion").cloned().unwrap_or(Value::Null),
    });
    if let Some(note) = params.get("note") {
        request["note"] = note.clone();
    }
    if let Some(category) = params.get("category") {
        request["category"] = category.clone();
    }
    request
}

pub(super) fn queue_plan(params: &Value, action: Value) -> Plan {
    Plan::Unary {
        endpoint: "session/updateQueue".to_owned(),
        args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "itemId": text_field(params, "itemId"), "action": action } }),
    }
}

/// session/retry is an empty gateway prompt: the host records source kind
/// retry for empty content (session-controller prompt).
pub(super) fn retry_plan(params: &Value) -> Plan {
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
pub(super) fn prompt_or_command_plan(params: &Value) -> Plan {
    let session_id = text_field(params, "sessionId");
    let agent_preset = opt_str(params, "agentPreset");
    let blocks = params
        .get("contentBlocks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let first_text = blocks
        .iter()
        .find(|block| block.get("type").and_then(Value::as_str) == Some("text"));
    let first_text_value = first_text
        .and_then(|block| block.get("text"))
        .and_then(Value::as_str)
        .unwrap_or_default();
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
    Plan::Prompt {
        session_id,
        request_id,
        agent_preset,
        request,
    }
}

/// imConnector/create wire args: the Bridge shim nests the bot request
/// under `request` (the wire shape), assembled from flat params for direct
/// dispatchers. Optional `options`/`enabled` ride along only when the
/// caller supplied them, so the Host defaults apply otherwise.
pub(super) fn im_bot_create_args(params: &Value) -> Value {
    let fields = params
        .get("request")
        .filter(|value| value.is_object())
        .unwrap_or(params);
    let mut request = json!({
        "platform": text_field(fields, "platform"),
        "label": text_field(fields, "label"),
        "appId": text_field(fields, "appId"),
        "secret": text_field(fields, "secret"),
        "access": im_bot_access_view(fields.get("access").unwrap_or(&Value::Null)),
    });
    if let Some(options) = fields.get("options").filter(|value| value.is_object()) {
        request["options"] = options.clone();
    }
    if let Some(enabled) = fields.get("enabled").and_then(Value::as_bool) {
        request["enabled"] = json!(enabled);
    }
    json!({ "request": request })
}

/// imConnector/update wire args: id plus the patch as given, with any
/// supplied access normalized. Absent patch fields keep the stored value
/// host-side; an access without `dispatch` removes the dispatcher there.
pub(super) fn im_bot_update_args(params: &Value) -> Value {
    let mut patch = params
        .get("patch")
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let Some(access) = patch.get("access").cloned() {
        patch["access"] = im_bot_access_view(&access);
    }
    json!({ "id": text_field(params, "id"), "patch": patch })
}

/// imConnector/setSecret wire args: bot id plus the new secret.
pub(super) fn im_bot_set_secret_args(params: &Value) -> Value {
    json!({
        "id": text_field(params, "id"),
        "secret": text_field(params, "secret"),
    })
}

/// imConnector/removeBot wire args: the bot id only.
pub(super) fn im_bot_remove_args(params: &Value) -> Value {
    json!({ "id": text_field(params, "id") })
}

/// forgePanel thread-read wire args: the request URL, the head commit
/// fence, and the host-cache bypass flag, keyed flat per the generated
/// remote-client table (`forgePanel/reviewThreads`).
pub(super) fn forge_review_threads_args(params: &Value) -> Value {
    json!({
        "url": text_field(params, "url"),
        "headSha": text_field(params, "headSha"),
        "fresh": params.get("fresh").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// forgePanel thread-write wire args: URL plus the write as given (the
/// host validates headSha and the write kind itself).
pub(super) fn forge_review_thread_write_args(params: &Value) -> Value {
    json!({
        "url": text_field(params, "url"),
        "write": params.get("write").filter(|value| value.is_object()).cloned().unwrap_or_else(|| json!({})),
    })
}

/// forgePanel submit-review wire args: URL plus the request as given.
pub(super) fn forge_review_submit_args(params: &Value) -> Value {
    json!({
        "url": text_field(params, "url"),
        "request": params.get("request").filter(|value| value.is_object()).cloned().unwrap_or_else(|| json!({})),
    })
}

/// forgePanel/follow args: flat `{sessionId}` (generated table); `request` unwraps.
pub(super) fn forge_panel_follow_args(params: &Value) -> Value {
    let fields = params.get("request").unwrap_or(params);
    json!({ "sessionId": opt_str(fields, "sessionId").unwrap_or_default() })
}

/// imConnector/provision wire args: the Bridge shim nests the start
/// request under `request`, assembled from flat params for direct
/// dispatchers. Optional `options`/`enabled` ride along only when the
/// caller supplied them (the Host defaults apply otherwise, as in
/// `im_bot_create_args`); `admitOwner` defaults to true, the Web dialog
/// default (`useState(true)` in AddBotDialog).
pub(super) fn im_bot_provision_args(params: &Value) -> Value {
    let fields = params
        .get("request")
        .filter(|value| value.is_object())
        .unwrap_or(params);
    let mut request = json!({
        "platform": text_field(fields, "platform"),
        "label": text_field(fields, "label"),
        "access": im_bot_access_view(fields.get("access").unwrap_or(&Value::Null)),
        "admitOwner": fields.get("admitOwner").and_then(Value::as_bool).unwrap_or(true),
    });
    if let Some(options) = fields.get("options").filter(|value| value.is_object()) {
        request["options"] = options.clone();
    }
    if let Some(enabled) = fields.get("enabled").and_then(Value::as_bool) {
        request["enabled"] = json!(enabled);
    }
    json!({ "request": request })
}

/// ImBotAccessView wire form: admitted id arrays and the writable flag
/// (defaulting to true, the Web dialog default), plus the dispatcher
/// only when one is named. A non-object access reads as the open default.
pub(super) fn im_bot_access_view(access: &Value) -> Value {
    let mut view = json!({
        "chats": access.get("chats").and_then(Value::as_array).cloned().unwrap_or_default(),
        "users": access.get("users").and_then(Value::as_array).cloned().unwrap_or_default(),
        "writable": access.get("writable").and_then(Value::as_bool).unwrap_or(true),
    });
    if let Some(dispatch) = access.get("dispatch").filter(|value| value.is_object()) {
        view["dispatch"] = json!({
            "agentPreset": text_field(dispatch, "agentPreset"),
            "provider": text_field(dispatch, "provider"),
            "model": text_field(dispatch, "model"),
            "cwd": text_field(dispatch, "cwd"),
        });
    }
    view
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn create_args_assemble_flat_params_into_the_nested_request() {
        assert_eq!(
            im_bot_create_args(&json!({
                "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
                "access": { "chats": ["c1"], "users": [], "writable": false },
            })),
            json!({ "request": {
                "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
                "access": { "chats": ["c1"], "users": [], "writable": false },
            } })
        );
    }

    #[test]
    fn create_args_keep_supplied_optionals_and_drop_absent_ones() {
        let args = im_bot_create_args(&json!({
            "request": {
                "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "x",
                "options": { "platform": "feishu" }, "enabled": false,
                "access": {
                    "chats": [], "users": ["u1"], "writable": true,
                    "dispatch": { "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" },
                },
            },
        }));
        assert_eq!(args["request"]["options"], json!({ "platform": "feishu" }));
        assert_eq!(args["request"]["enabled"], json!(false));
        assert_eq!(
            args["request"]["access"]["dispatch"],
            json!({ "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" })
        );
        let bare = im_bot_create_args(&json!({ "request": { "platform": "qq" } }));
        assert!(bare["request"].get("options").is_none());
        assert!(bare["request"].get("enabled").is_none());
        assert_eq!(
            bare["request"]["access"],
            json!({ "chats": [], "users": [], "writable": true })
        );
    }

    #[test]
    fn update_args_pass_the_patch_through_with_access_normalized() {
        assert_eq!(
            im_bot_update_args(&json!({
                "id": "bot-1",
                "patch": { "label": "New", "access": { "users": ["u2"] } },
            })),
            json!({
                "id": "bot-1",
                "patch": {
                    "label": "New",
                    "access": { "chats": [], "users": ["u2"], "writable": true },
                },
            })
        );
        assert_eq!(
            im_bot_update_args(&json!({ "id": "bot-1" })),
            json!({ "id": "bot-1", "patch": {} })
        );
    }

    #[test]
    fn secret_and_remove_args_are_exact() {
        assert_eq!(
            im_bot_set_secret_args(&json!({ "id": "bot-1", "secret": "new-secret" })),
            json!({ "id": "bot-1", "secret": "new-secret" })
        );
        assert_eq!(
            im_bot_remove_args(&json!({ "id": "bot-1" })),
            json!({ "id": "bot-1" })
        );
    }

    #[test]
    fn forge_review_args_pin_the_flat_wire_shapes() {
        assert_eq!(
            forge_review_threads_args(&json!({
                "url": "https://github.com/o/r/pull/7", "headSha": "abc123", "fresh": true,
            })),
            json!({ "url": "https://github.com/o/r/pull/7", "headSha": "abc123", "fresh": true })
        );
        // fresh defaults to false (host cache serves) when omitted.
        assert_eq!(
            forge_review_threads_args(&json!({ "url": "u", "headSha": "h" }))["fresh"],
            json!(false)
        );
        assert_eq!(
            forge_review_thread_write_args(&json!({
                "url": "u",
                "write": { "headSha": "h", "kind": "reply", "thread": "t1", "body": "hi", "pending": false },
            })),
            json!({ "url": "u", "write": { "headSha": "h", "kind": "reply", "thread": "t1", "body": "hi", "pending": false } })
        );
        assert_eq!(
            forge_review_submit_args(&json!({
                "url": "u",
                "request": { "headSha": "h", "kind": "review", "event": "approve", "body": "", "comments": [] },
            })),
            json!({ "url": "u", "request": { "headSha": "h", "kind": "review", "event": "approve", "body": "", "comments": [] } })
        );
        assert_eq!(
            forge_review_thread_write_args(&json!({ "url": "u" })),
            json!({ "url": "u", "write": {} })
        );
    }

    #[test]
    fn forge_panel_follow_args_pin_flat_session_id() {
        // The generated table pins flat {sessionId} (no request wrap).
        let flat = json!({ "sessionId": "s1" });
        assert_eq!(forge_panel_follow_args(&flat), flat);
        assert_eq!(forge_panel_follow_args(&json!({ "request": flat })), flat);
        assert_eq!(
            forge_panel_follow_args(&json!({})),
            json!({ "sessionId": "" })
        );
    }

    #[test]
    fn maps_forge_panel_follow_to_a_stream_plan() {
        use super::super::{Plan, plan};
        let stream = Plan::Stream {
            endpoint: "forgePanel/follow".to_owned(),
            args: json!({ "sessionId": "s1" }),
            session_id: Some("s1".to_owned()),
        };
        assert_eq!(
            plan("forgePanel/follow", &json!({ "sessionId": "s1" })),
            stream
        );
        let nested = json!({ "request": { "sessionId": "s1" } });
        assert_eq!(plan("forgePanel/follow", &nested), stream);
    }

    #[test]
    fn maps_forge_review_threads_to_unary_endpoints() {
        use super::super::{Plan, plan};

        assert_eq!(
            plan(
                "forgePanel/reviewThreads",
                &json!({ "url": "u", "headSha": "h", "fresh": true })
            ),
            Plan::Unary {
                endpoint: "forgePanel/reviewThreads".to_owned(),
                args: json!({ "url": "u", "headSha": "h", "fresh": true }),
            }
        );
        assert_eq!(
            plan(
                "forgePanel/reviewThreadWrite",
                &json!({ "url": "u", "write": { "kind": "resolve" } })
            ),
            Plan::Unary {
                endpoint: "forgePanel/reviewThreadWrite".to_owned(),
                args: json!({ "url": "u", "write": { "kind": "resolve" } }),
            }
        );
        assert_eq!(
            plan(
                "forgePanel/reviewSubmit",
                &json!({ "url": "u", "request": { "kind": "review" } })
            ),
            Plan::Unary {
                endpoint: "forgePanel/reviewSubmit".to_owned(),
                args: json!({ "url": "u", "request": { "kind": "review" } }),
            }
        );
    }

    #[test]
    fn access_view_defaults_open_and_keeps_only_named_dispatch_fields() {
        assert_eq!(
            im_bot_access_view(&Value::Null),
            json!({ "chats": [], "users": [], "writable": true })
        );
        let view = im_bot_access_view(&json!({
            "chats": ["c"], "writable": false,
            "dispatch": { "agentPreset": "p", "extra": "dropped" },
        }));
        assert_eq!(
            view,
            json!({
                "chats": ["c"], "users": [], "writable": false,
                "dispatch": { "agentPreset": "p", "provider": "", "model": "", "cwd": "" },
            })
        );
    }

    #[test]
    fn provision_args_assemble_flat_params_into_the_nested_request() {
        assert_eq!(
            im_bot_provision_args(&json!({
                "platform": "lark", "label": "Ops",
                "access": { "chats": ["c1"], "users": [], "writable": false },
                "admitOwner": false,
            })),
            json!({ "request": {
                "platform": "lark", "label": "Ops",
                "access": { "chats": ["c1"], "users": [], "writable": false },
                "admitOwner": false,
            } })
        );
        // Absent optionals dropped; admitOwner defaults to the Web `true`.
        let bare = im_bot_provision_args(&json!({ "request": { "platform": "qq", "label": "S" } }));
        assert!(bare["request"].get("options").is_none());
        assert!(bare["request"].get("enabled").is_none());
        assert_eq!(bare["request"]["admitOwner"], json!(true));
        assert_eq!(
            bare["request"]["access"],
            json!({ "chats": [], "users": [], "writable": true })
        );
        let full = im_bot_provision_args(&json!({
            "request": {
                "platform": "lark", "label": "Ops", "options": { "platform": "feishu" },
                "enabled": true, "admitOwner": true,
                "access": { "chats": [], "users": ["u1"], "writable": true },
            },
        }));
        assert_eq!(full["request"]["options"], json!({ "platform": "feishu" }));
        assert_eq!(full["request"]["enabled"], json!(true));
    }

    #[test]
    fn provision_maps_to_a_stream_plan() {
        use super::super::{Plan, plan};

        assert_eq!(
            plan(
                "imConnector/provision",
                &json!({
                    "platform": "lark", "label": "Ops", "admitOwner": true,
                    "access": { "chats": [], "users": [], "writable": true },
                })
            ),
            Plan::Stream {
                endpoint: "imConnector/provision".to_owned(),
                args: json!({ "request": {
                    "platform": "lark", "label": "Ops",
                    "access": { "chats": [], "users": [], "writable": true },
                    "admitOwner": true,
                } }),
                session_id: None,
            }
        );
        // Empty params still plan a stream (the Host validates), never a fallback.
        assert!(matches!(
            plan("imConnector/provision", &json!({})),
            Plan::Stream { .. }
        ));
    }

    #[test]
    fn maps_im_connector_writes_to_unary_endpoints() {
        use super::super::{Plan, plan};

        let access = json!({
            "chats": ["c1"], "users": ["u1"], "writable": true,
            "dispatch": { "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" },
        });
        assert_eq!(
            plan(
                "imConnector/create",
                &json!({ "request": {
                    "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
                    "options": { "platform": "feishu" }, "enabled": true, "access": access,
                } })
            ),
            Plan::Unary {
                endpoint: "imConnector/create".to_owned(),
                args: json!({ "request": {
                    "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
                    "options": { "platform": "feishu" }, "enabled": true, "access": access,
                } })
            }
        );
        assert_eq!(
            plan(
                "imConnector/create",
                &json!({
                    "platform": "qq", "label": "Support", "appId": "app-b", "secret": "x",
                    "access": { "chats": [], "users": [], "writable": true },
                })
            ),
            Plan::Unary {
                endpoint: "imConnector/create".to_owned(),
                args: json!({ "request": {
                    "platform": "qq", "label": "Support", "appId": "app-b", "secret": "x",
                    "access": { "chats": [], "users": [], "writable": true },
                } })
            }
        );
        assert_eq!(
            plan(
                "imConnector/update",
                &json!({ "id": "bot-1", "patch": { "label": "New", "enabled": false } })
            ),
            Plan::Unary {
                endpoint: "imConnector/update".to_owned(),
                args: json!({ "id": "bot-1", "patch": { "label": "New", "enabled": false } })
            }
        );
        assert_eq!(
            plan(
                "imConnector/setSecret",
                &json!({ "id": "bot-1", "secret": "new-secret" })
            ),
            Plan::Unary {
                endpoint: "imConnector/setSecret".to_owned(),
                args: json!({ "id": "bot-1", "secret": "new-secret" })
            }
        );
        assert_eq!(
            plan("imConnector/removeBot", &json!({ "id": "bot-1" })),
            Plan::Unary {
                endpoint: "imConnector/removeBot".to_owned(),
                args: json!({ "id": "bot-1" })
            }
        );
    }
}
