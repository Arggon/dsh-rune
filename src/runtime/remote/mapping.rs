//! Bridge method -> gateway endpoint plans for session-scoped methods.
//!
//! Pure translation: SDK-shaped params become gateway wire args keyed by the
//! endpoint's TypertRemoteMap parameter names (generated remote-client
//! tables under packages/*/lib). Result reshaping happens in backend.rs
//! where the SDK-shaped result the UI parses is synthesized.
//!
//! Session scope: session/query (prompt and native commands), resume via
//! follow, rename, fork, retry, queue mutations, files/upload, and
//! session/list. Admin scope: plugins, market, settings, credentials,
//! schedule, account, feedback, presets, connectors, commands, and action
//! cards, with result reshaping in apply_shape. Anything unmapped is
//! typed-unsupported, never a silent local fallback.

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
    /// One unary gateway call whose result needs reshaping into the
    /// SDK-shaped value the UI parses (see apply_shape).
    Shaped {
        /// TypertRemoteMap endpoint.
        endpoint: String,
        /// Wire args object keyed by endpoint parameter names.
        args: Value,
        /// Result reshape to apply on success.
        shape: Shape,
    },
    /// Take the first item of a gateway stream as a unary result
    /// (connectors/list has no unary remote; mcpManager/watch opens with
    /// the full managed-server list).
    WatchFirst {
        /// Stream endpoint to open.
        endpoint: String,
        /// Wire args object for the open frame.
        args: Value,
        /// Result reshape to apply to the first item.
        shape: Shape,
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

/// SDK-shaped result synthesis for gateway values that differ by wrapper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shape {
    /// Wrap a bare value as {key: value} unless already wrapped.
    Wrap{key: &'static str},
    /// bare array -> {commands: [...]}
    CommandList,
    /// watch rows -> {connectors: [{name, configured, state, authorization{phase,url}}]}
    ConnectorList,
    /// gateway mutation result -> ensure bundle mirrors target for toasts.
    PluginChange,
    /// preset selection string -> {agentPreset}.
    PresetSelection,
    /// account profile object|null -> {status, value?} envelope.
    AccountProfile,
    /// account balance object|null -> {status, value, bonusWallets} envelope.
    AccountBalance,
    /// account notification batch|null -> {notifications: [...]}.
    AccountNotifications,
    /// feedback list -> {value: {...}} (the SDK result wrapper).
    FeedbackValue,
    /// OAuth attempt view -> {id, phase, url?, error?} (the SDK connector authorization).
    ConnectorAuthorization,
    /// preset composition rows -> {presets: [...]} with fiber-state names (the SDK composition wire form).
    PresetComposition,
    /// sessionStatus baseline frame -> {items: [...]} (the SDK session-status list).
    SessionStatusList,
    /// session projections value -> the contextPressure entry (the SDK session/context-pressure result).
    ContextPressure,
}

/// Reshape one successful gateway result into the value the corresponding
/// Bridge response handler parses. Unknown shapes pass through untouched.
pub(super) fn apply_shape(shape: Shape, value: Value) -> Value {
    match shape {
        Shape::Wrap { key } => {
            if value.as_object().is_some_and(|object| object.contains_key(key)) {
                value
            } else {
                json!({ key: value })
            }
        }
        Shape::CommandList => {
            if value.is_array() { json!({ "commands": value }) } else { value }
        }
        Shape::ConnectorList => {
            let rows = value.as_array().cloned().unwrap_or_default();
            let connectors: Vec<Value> = rows
                .iter()
                .map(|row| {
                    let authorization = row.get("authorization").map(|auth| {
                        json!({
                            "phase": auth.get("phase").cloned().unwrap_or(Value::Null),
                            "url": auth.get("authorizationUrl").cloned().or_else(|| auth.get("url").cloned()).unwrap_or(Value::Null),
                        })
                    });
                    let mut shaped = json!({
                        "name": row.get("name").cloned().unwrap_or(Value::Null),
                        "configured": row.get("configured").cloned().unwrap_or_else(|| json!(true)),
                        "state": row.get("state").cloned().or_else(|| row.get("status").cloned()).unwrap_or_else(|| json!("unknown")),
                    });
                    if let Some(authorization) = authorization {
                        shaped["authorization"] = authorization;
                    }
                    shaped
                })
                .collect();
            json!({ "connectors": connectors })
        }
        Shape::PluginChange => {
            let mut value = value;
            let target = value.get("target").cloned();
            if let (Some(object), Some(target)) = (value.as_object_mut(), target) {
                object.entry("bundle".to_string()).or_insert(target);
            }
            value
        }
        Shape::PresetSelection => {
            if let Some(text) = value.as_str() { json!({ "agentPreset": text }) } else { value }
        }
        Shape::AccountProfile => {
            if value.is_null() { json!({ "status": "unavailable" }) } else { json!({ "status": "ready", "value": value }) }
        }
        Shape::AccountBalance => {
            if value.is_null() {
                json!({ "status": "unavailable" })
            } else {
                json!({
                    "status": "ready",
                    "value": value.get("wallets").cloned().unwrap_or_else(|| json!([])),
                    "bonusWallets": value.get("bonusWallets").cloned().unwrap_or_else(|| json!([])),
                })
            }
        }
        Shape::AccountNotifications => {
            if value.is_null() {
                json!({ "notifications": [] })
            } else if value.as_object().is_some_and(|object| object.contains_key("notifications")) {
                value
            } else {
                json!({ "notifications": value })
            }
        }
        Shape::ConnectorAuthorization => {
            let mut authorization = json!({
                "id": value.get("id").cloned().unwrap_or(Value::Null),
                "phase": value.get("phase").cloned().unwrap_or(Value::Null),
            });
            if let Some(url) = value.get("authorizationUrl").or_else(|| value.get("url")) {
                authorization["url"] = url.clone();
            }
            if let Some(error) = value.get("lastError").or_else(|| value.get("error")) {
                authorization["error"] = error.clone();
            }
            authorization
        }
        Shape::PresetComposition => {
            const FIBER_STATES: [&str; 6] = ["PENDING", "LOADING", "ACTIVE", "FAILED", "DISPOSED", "UNLOADING"];
            let rows = value.as_array().cloned().unwrap_or_default();
            let presets: Vec<Value> = rows
                .iter()
                .map(|row| {
                    let mut preset = json!({
                        "id": row.get("id").cloned().unwrap_or(Value::Null),
                        "isDefault": row.get("isDefault").cloned().unwrap_or_else(|| json!(false)),
                    });
                    for key in ["name", "description", "broken"] {
                        if let Some(field) = row.get(key) {
                            preset[key] = field.clone();
                        }
                    }
                    let composition_rows: Vec<Value> = row
                        .get("rows")
                        .and_then(Value::as_array)
                        .map(|entries| {
                            entries
                                .iter()
                                .map(|entry| {
                                    let mut shaped = json!({
                                        "entryId": entry.get("entryId").cloned().unwrap_or(Value::Null),
                                        "moduleName": entry.get("moduleName").cloned().unwrap_or(Value::Null),
                                        "enabled": entry.get("enabled").cloned().unwrap_or(Value::Null),
                                    });
                                    if let Some(condition) = entry.get("condition") {
                                        shaped["condition"] = condition.clone();
                                    }
                                    if let Some(state) = entry.get("fiberState") {
                                        if let Some(index) = state.as_u64() {
                                            if let Some(name) = FIBER_STATES.get(index as usize) {
                                                shaped["fiberState"] = json!(name);
                                            }
                                        } else {
                                            shaped["fiberState"] = state.clone();
                                        }
                                    }
                                    shaped
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    preset["rows"] = Value::Array(composition_rows);
                    preset
                })
                .collect();
            json!({ "presets": presets })
        }
        Shape::SessionStatusList => {
            let items = value.get("items").cloned().unwrap_or_else(|| json!([]));
            json!({ "items": items })
        }
        Shape::FeedbackValue => json!({ "value": value }),
        Shape::ContextPressure => value
            .get("values")
            .and_then(|values| values.get("contextPressure"))
            .cloned()
            .unwrap_or_else(|| json!({})),
    }
}

fn text_field(params: &Value, key: &str) -> String {
    params.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn opt_text_field(params: &Value, key: &str) -> Option<String> {
    params.get(key).and_then(Value::as_str).filter(|text| !text.is_empty()).map(ToOwned::to_owned)
}

/// Translate one Bridge method plus SDK params into a gateway plan.
pub(super) fn plan(method: &str, params: &Value) -> Plan {
    plan_with_origin(method, params, "")
}

/// Like plan, with the host origin for endpoints that must echo it back
/// (account sign-in callbackOrigin).
pub(super) fn plan_with_origin(method: &str, params: &Value, origin: &str) -> Plan {
    plan_with_context(method, params, origin, None)
}

/// Like plan_with_origin, with the active remote session for cwd-form
/// session-scoped adaptations (skills/list derives its workspace host-side
/// from the session; the local cwd param is ignored in remote mode).
pub(super) fn plan_with_context(method: &str, params: &Value, origin: &str, active_session: Option<&str>) -> Plan {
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
        "session/working-directory/set" => Plan::Unary { endpoint: "session/workingDirectorySet".to_owned(), args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "path": text_field(params, "path") } }) },
        "session/working-directory/get" => Plan::Unary { endpoint: "session/workingDirectoryGet".to_owned(), args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }) },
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
        "plugins/list" => Plan::Shaped { endpoint: "pluginManager/listPlugins".to_owned(), args: json!({}), shape: Shape::Wrap { key: "plugins" } },
        "plugins/set-enabled" => Plan::Shaped { endpoint: "pluginManager/setPluginEnabled".to_owned(), args: json!({ "id": text_field(params, "id"), "enabled": params.get("enabled").and_then(Value::as_bool).unwrap_or(false) }), shape: Shape::PluginChange },
        "connectors/list" => Plan::WatchFirst { endpoint: "mcpManager/watch".to_owned(), args: json!({}), shape: Shape::ConnectorList },
        "plugins/bundles" => Plan::Shaped { endpoint: "pluginManager/listBundles".to_owned(), args: json!({}), shape: Shape::Wrap { key: "bundles" } },
        "plugins/install" => Plan::Shaped { endpoint: "pluginManager/installBundle".to_owned(), args: json!({ "spec": text_field(params, "spec"), "options": { "enabled": params.get("enabled").and_then(Value::as_bool).unwrap_or(true) } }), shape: Shape::PluginChange },
        "plugins/remove" => Plan::Shaped { endpoint: "pluginManager/removeBundle".to_owned(), args: json!({ "name": text_field(params, "name") }), shape: Shape::PluginChange },
        "plugins/set-bundle-enabled" => Plan::Shaped { endpoint: "pluginManager/setBundleEnabled".to_owned(), args: json!({ "name": text_field(params, "name"), "enabled": params.get("enabled").and_then(Value::as_bool).unwrap_or(false) }), shape: Shape::PluginChange },
        "connectors/restart" => Plan::Unary { endpoint: "mcpManager/restart".to_owned(), args: json!({ "name": text_field(params, "name") }) },
        "connectors/authorize" => Plan::Shaped { endpoint: "mcpManager/startAuthorization".to_owned(), args: json!({ "name": text_field(params, "name") }), shape: Shape::ConnectorAuthorization },
        "connectors/cancel-authorization" => Plan::Unary { endpoint: "mcpManager/cancelAuthorization".to_owned(), args: json!({ "name": text_field(params, "name"), "id": text_field(params, "id") }) },
        "connectors/sign-out" => Plan::Unary { endpoint: "mcpManager/signOut".to_owned(), args: json!({ "name": text_field(params, "name") }) },
        "presets/list" => Plan::Unary { endpoint: "agentPresets/list".to_owned(), args: json!({}) },
        "presets/select" => Plan::Shaped { endpoint: "agentPresets/select".to_owned(), args: json!({ "agentId": text_field(params, "sessionId"), "agentPreset": text_field(params, "agentPreset") }), shape: Shape::PresetSelection },
        "presets/read" => Plan::Unary { endpoint: "agentPresets/read".to_owned(), args: json!({ "agentPreset": text_field(params, "agentPreset") }) },
        "presets/composition" => Plan::Shaped { endpoint: "agentPresets/composition".to_owned(), args: preset_composition_args(params), shape: Shape::PresetComposition },
        "presets/set-default" => Plan::Shaped { endpoint: "agentPresets/setDefault".to_owned(), args: preset_set_default_args(params), shape: Shape::PresetSelection },
        "settings/describe" => Plan::Unary { endpoint: "settings/describe".to_owned(), args: json!({}) },
        "productAnalytics/enabled" => Plan::Shaped { endpoint: "productAnalytics/enabled".to_owned(), args: json!({}), shape: Shape::Wrap { key: "enabled" } },
        "productAnalytics/report" => Plan::Unary { endpoint: "productAnalytics/report".to_owned(), args: json!({ "event": params.get("event").cloned().unwrap_or_else(|| json!({})) }) },
        "settings/mutate" => Plan::Unary { endpoint: "settings/mutate".to_owned(), args: params.clone() },
        "credentials/describe" => Plan::Shaped { endpoint: "credentials/describe".to_owned(), args: json!({ "refs": params.get("refs").cloned().unwrap_or_else(|| json!([])) }), shape: Shape::Wrap { key: "credentials" } },
        "credentials/set" => Plan::Unary { endpoint: "credentials/set".to_owned(), args: json!({ "ref": text_field(params, "ref"), "value": text_field(params, "value") }) },
        "credentials/unset" => Plan::Unary { endpoint: "credentials/unset".to_owned(), args: json!({ "ref": text_field(params, "ref") }) },
        "market/list-indexes" => Plan::Shaped { endpoint: "pluginMarket/listIndexes".to_owned(), args: json!({}), shape: Shape::Wrap { key: "indexes" } },
        "market/set-indexes" => Plan::Unary { endpoint: "pluginMarket/setIndexes".to_owned(), args: json!({ "urls": params.get("urls").cloned().unwrap_or_else(|| json!([])) }) },
        "market/search" => Plan::Unary { endpoint: "pluginMarket/search".to_owned(), args: json!({ "url": text_field(params, "url"), "query": market_query(params) }) },
        "market/read-detail" => Plan::Unary { endpoint: "pluginMarket/readEntryDetail".to_owned(), args: json!({ "url": text_field(params, "url"), "name": text_field(params, "name"), "version": text_field(params, "version"), "language": text_field(params, "language") }) },
        "action-cards/act" => Plan::Unary { endpoint: "actionCards/act".to_owned(), args: json!({ "agentId": text_field(params, "sessionId"), "cardId": text_field(params, "cardId"), "verb": text_field(params, "verb") }) },
        "schedule/catalog" => Plan::Shaped { endpoint: "schedule/catalog".to_owned(), args: json!({}), shape: Shape::Wrap { key: "tasks" } },
        "schedule/edit" => Plan::Unary { endpoint: "schedule/edit".to_owned(), args: json!({ "request": schedule_edit_request(params) }) },
        "schedule/run" => Plan::Unary { endpoint: "schedule/run".to_owned(), args: json!({ "request": { "id": text_field(params, "id") } }) },
        "account/state" => Plan::Unary { endpoint: "account/getState".to_owned(), args: json!({}) },
        "account/profile" => Plan::Shaped { endpoint: "account/getProfile".to_owned(), args: json!({ "client": account_client(params) }), shape: Shape::AccountProfile },
        "account/balance" => Plan::Shaped { endpoint: "account/getBalance".to_owned(), args: json!({ "client": account_client(params) }), shape: Shape::AccountBalance },
        "account/sign-out" => Plan::Unary { endpoint: "account/signOut".to_owned(), args: json!({ "client": account_client(params) }) },
        "account/sign-in" => Plan::Unary { endpoint: "account/startSignIn".to_owned(), args: json!({ "client": account_client(params), "callbackOrigin": origin, "loginSource": "desktop" }) },
        "account/cancel-sign-in" => Plan::Unary { endpoint: "account/cancelSignIn".to_owned(), args: json!({ "attemptId": text_field(params, "attemptId") }) },
        "account/notifications" => Plan::Shaped { endpoint: "account/getNotifications".to_owned(), args: json!({ "client": account_client(params) }), shape: Shape::AccountNotifications },
        "account/notification-event" => Plan::Unary { endpoint: "account/reportNotificationEvent".to_owned(), args: json!({ "id": text_field(params, "id"), "event": text_field(params, "event"), "client": account_client(params) }) },
        "commands/list" => Plan::Shaped { endpoint: "commands/list".to_owned(), args: json!({ "agentId": text_field(params, "sessionId") }), shape: Shape::CommandList },
        "speech/transcribe" => Plan::Unary { endpoint: "speech/transcribe".to_owned(), args: json!({ "request": speech_transcribe_request(params) }) },
        "speech/catalog" => Plan::Unary { endpoint: "speech/catalog".to_owned(), args: json!({}) },
        "speech/configure" => Plan::Unary { endpoint: "speech/configure".to_owned(), args: json!({ "patch": params.get("patch").cloned().unwrap_or_else(|| json!({})) }) },
        "speech/prepare" => Plan::Unary { endpoint: "speech/prepare".to_owned(), args: speech_prepare_args(params) },
        "speech/cancel-preparation" => Plan::Unary { endpoint: "speech/cancelPreparation".to_owned(), args: json!({ "providerId": text_field(params, "providerId") }) },
        "session-status/list" => Plan::WatchFirst { endpoint: "sessionStatus/follow".to_owned(), args: json!({}), shape: Shape::SessionStatusList },
        "session/context-pressure" => Plan::Shaped { endpoint: "session/projections".to_owned(), args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }), shape: Shape::ContextPressure },
        "session-status/mark" => Plan::Unary { endpoint: "sessionStatus/mark".to_owned(), args: json!({ "sessionId": text_field(params, "sessionId"), "action": params.get("action").cloned().unwrap_or(Value::Null) }) },
        "skills/list" | "skills/get" => match opt_text_field(params, "sessionId").or_else(|| active_session.map(str::to_owned)) {
            Some(session_id) => {
                let mut request = json!({ "sessionId": session_id });
                if method == "skills/get" { request["name"] = json!(text_field(params, "name")); }
                Plan::Unary { endpoint: method.to_owned(), args: json!({ "request": request }) }
            }
            None => Plan::Unsupported,
        },
        "feedback/list" => Plan::Shaped { endpoint: "messageFeedback/list".to_owned(), args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }), shape: Shape::FeedbackValue },
        "feedback/put" => Plan::Unary { endpoint: "messageFeedback/put".to_owned(), args: json!({ "request": feedback_put_request(params) }) },
        "feedback/delete" => Plan::Unary { endpoint: "messageFeedback/delete".to_owned(), args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "messageId": text_field(params, "messageId"), "ifVersion": params.get("ifVersion").cloned().unwrap_or(Value::Null) } }) },
        _ => Plan::Unsupported,
    }
}

/// agentPresets/composition wire args: the preset identity only when named.
fn preset_composition_args(params: &Value) -> Value {
    match opt_text_field(params, "agentPreset") {
        Some(agent_preset) => json!({ "agentPreset": agent_preset }),
        None => json!({}),
    }
}

/// agentPresets/setDefault wire args, forwarding the revision fence when supplied.
fn preset_set_default_args(params: &Value) -> Value {
    let mut args = json!({ "agentPreset": text_field(params, "agentPreset") });
    if let Some(revision) = params.get("expectedRevision") {
        args["expectedRevision"] = revision.clone();
    }
    args
}

/// speech/transcribe gateway request: canonical WAV base64 with optional selection hints.
fn speech_transcribe_request(params: &Value) -> Value {
    let mut request = json!({ "audioBase64": text_field(params, "audioBase64") });
    for key in ["providerId", "language"] {
        if let Some(value) = opt_text_field(params, key) {
            request[key] = json!(value);
        }
    }
    request
}

/// speech/prepare gateway args: provider identity plus optional preparation options.
fn speech_prepare_args(params: &Value) -> Value {
    let mut args = json!({ "providerId": text_field(params, "providerId") });
    if let Some(options) = params.get("options") {
        args["options"] = options.clone();
    }
    args
}

/// AccountClientMetadata from a Bridge account params object.
fn account_client(params: &Value) -> Value {
    json!({
        "version": env!("CARGO_PKG_VERSION"),
        "locale": text_field(params, "locale"),
        "timezoneOffsetSeconds": params.get("timezoneOffsetSeconds").and_then(Value::as_i64).unwrap_or(0),
    })
}

/// MarketQuery with the SDK server's sort choice: index order for empty
/// text, relevance ranking otherwise (sdk server market search).
fn market_query(params: &Value) -> Value {
    let text = text_field(params, "text");
    let mut query = json!({
        "sort": if text.trim().is_empty() { json!({ "kind": "index" }) } else { json!({ "kind": "relevance" }) },
        "offset": params.get("offset").and_then(Value::as_u64).unwrap_or(0),
        "limit": params.get("limit").and_then(Value::as_u64).unwrap_or(20),
    });
    if !text.is_empty() { query["text"] = json!(text); }
    if let Some(category) = params.get("category").and_then(Value::as_str).filter(|text| !text.is_empty()) {
        query["category"] = json!(category);
    }
    query
}

/// ScheduleEditRequest: id and action always; patch only for update;
/// expectedUpdatedAt only when the caller supplied one.
fn schedule_edit_request(params: &Value) -> Value {
    let mut request = json!({ "id": text_field(params, "id"), "action": text_field(params, "action") });
    if let Some(patch) = params.get("patch") { request["patch"] = patch.clone(); }
    if let Some(expected) = params.get("expectedUpdatedAt") { request["expectedUpdatedAt"] = expected.clone(); }
    request
}

/// MessageFeedbackPutRequest with optional note/category preserved.
fn feedback_put_request(params: &Value) -> Value {
    let mut request = json!({
        "sessionId": text_field(params, "sessionId"),
        "messageId": text_field(params, "messageId"),
        "rating": text_field(params, "rating"),
        "ifVersion": params.get("ifVersion").cloned().unwrap_or(Value::Null),
    });
    if let Some(note) = params.get("note") { request["note"] = note.clone(); }
    if let Some(category) = params.get("category") { request["category"] = category.clone(); }
    request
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
        assert_eq!(plan("session/working-directory/get", &json!({ "sessionId": "s1" })), Plan::Unary { endpoint: "session/workingDirectoryGet".to_owned(), args: json!({ "request": { "sessionId": "s1" } }) });
        assert_eq!(plan_with_context("skills/list", &json!({ "cwd": "/tmp" }), "", None), Plan::Unsupported);
        assert_eq!(plan("unknown/method", &json!({})), Plan::Unsupported);
    }

    #[test]
    fn maps_closure_pack2_remote_methods() {
        assert_eq!(
            plan("session/working-directory/set", &json!({ "sessionId": "s1", "path": "/x" })),
            Plan::Unary { endpoint: "session/workingDirectorySet".to_owned(), args: json!({ "request": { "sessionId": "s1", "path": "/x" } }) }
        );
        assert_eq!(
            plan("presets/set-default", &json!({ "agentPreset": "x", "expectedRevision": 3 })),
            Plan::Shaped { endpoint: "agentPresets/setDefault".to_owned(), args: json!({ "agentPreset": "x", "expectedRevision": 3 }), shape: Shape::PresetSelection }
        );
        assert_eq!(
            plan("presets/composition", &json!({ "agentPreset": "x" })),
            Plan::Shaped { endpoint: "agentPresets/composition".to_owned(), args: json!({ "agentPreset": "x" }), shape: Shape::PresetComposition }
        );
        assert_eq!(plan("presets/composition", &json!({})), Plan::Shaped { endpoint: "agentPresets/composition".to_owned(), args: json!({}), shape: Shape::PresetComposition });
        assert_eq!(
            plan("connectors/authorize", &json!({ "name": "m" })),
            Plan::Shaped { endpoint: "mcpManager/startAuthorization".to_owned(), args: json!({ "name": "m" }), shape: Shape::ConnectorAuthorization }
        );
        assert_eq!(
            plan("connectors/cancel-authorization", &json!({ "name": "m", "id": "a1" })),
            Plan::Unary { endpoint: "mcpManager/cancelAuthorization".to_owned(), args: json!({ "name": "m", "id": "a1" }) }
        );
        assert_eq!(
            plan("connectors/sign-out", &json!({ "name": "m" })),
            Plan::Unary { endpoint: "mcpManager/signOut".to_owned(), args: json!({ "name": "m" }) }
        );
    }

    #[test]
    fn maps_speech_and_session_status_methods() {
        assert_eq!(
            plan("speech/transcribe", &json!({ "audioBase64": "AA==", "language": "en" })),
            Plan::Unary { endpoint: "speech/transcribe".to_owned(), args: json!({ "request": { "audioBase64": "AA==", "language": "en" } }) }
        );
        assert_eq!(plan("speech/catalog", &json!({})), Plan::Unary { endpoint: "speech/catalog".to_owned(), args: json!({}) });
        assert_eq!(
            plan("speech/prepare", &json!({ "providerId": "p1" })),
            Plan::Unary { endpoint: "speech/prepare".to_owned(), args: json!({ "providerId": "p1" }) }
        );
        assert_eq!(
            plan("session-status/mark", &json!({ "sessionId": "s1", "action": { "type": "unread" } })),
            Plan::Unary { endpoint: "sessionStatus/mark".to_owned(), args: json!({ "sessionId": "s1", "action": { "type": "unread" } }) }
        );
        assert_eq!(
            plan("session-status/list", &json!({})),
            Plan::WatchFirst { endpoint: "sessionStatus/follow".to_owned(), args: json!({}), shape: Shape::SessionStatusList }
        );
    }

    #[test]
    fn skills_list_cwd_form_uses_active_remote_session() {
        assert_eq!(
            plan_with_context("skills/list", &json!({ "cwd": "/local" }), "", Some("s9")),
            Plan::Unary { endpoint: "skills/list".to_owned(), args: json!({ "request": { "sessionId": "s9" } }) }
        );
        assert_eq!(
            plan_with_context("skills/get", &json!({ "name": "review", "cwd": "/local" }), "", Some("s9")),
            Plan::Unary { endpoint: "skills/get".to_owned(), args: json!({ "request": { "sessionId": "s9", "name": "review" } }) }
        );
    }

    #[test]
    fn maps_admin_unary_and_shaped_methods() {
        assert_eq!(
            plan("plugins/list", &json!({})),
            Plan::Shaped { endpoint: "pluginManager/listPlugins".to_owned(), args: json!({}), shape: Shape::Wrap { key: "plugins" } }
        );
        assert_eq!(
            plan("connectors/list", &json!({})),
            Plan::WatchFirst { endpoint: "mcpManager/watch".to_owned(), args: json!({}), shape: Shape::ConnectorList }
        );
        assert_eq!(
            plan("credentials/set", &json!({ "ref": "k", "value": "v" })),
            Plan::Unary { endpoint: "credentials/set".to_owned(), args: json!({ "ref": "k", "value": "v" }) }
        );
        assert_eq!(
            plan("market/search", &json!({ "url": "u", "text": "", "offset": 0, "limit": 10 })),
            Plan::Unary { endpoint: "pluginMarket/search".to_owned(), args: json!({ "url": "u", "query": { "sort": { "kind": "index" }, "offset": 0, "limit": 10 } }) }
        );
        assert_eq!(
            plan("schedule/edit", &json!({ "id": "t1", "action": "delete", "expectedUpdatedAt": "2027-01-01" })),
            Plan::Unary { endpoint: "schedule/edit".to_owned(), args: json!({ "request": { "id": "t1", "action": "delete", "expectedUpdatedAt": "2027-01-01" } }) }
        );
        assert_eq!(
            plan("commands/list", &json!({ "sessionId": "s1" })),
            Plan::Shaped { endpoint: "commands/list".to_owned(), args: json!({ "agentId": "s1" }), shape: Shape::CommandList }
        );
        assert_eq!(plan("skills/list", &json!({ "cwd": "/tmp" })), Plan::Unsupported);
        assert_eq!(plan("skills/get", &json!({ "name": "review", "cwd": "/tmp" })), Plan::Unsupported);
        assert_eq!(
            plan("skills/list", &json!({ "sessionId": "s1" })),
            Plan::Unary { endpoint: "skills/list".to_owned(), args: json!({ "request": { "sessionId": "s1" } }) }
        );
    }

    #[test]
    fn maps_product_analytics_policy_and_report() {
        assert_eq!(
            plan("productAnalytics/enabled", &json!({})),
            Plan::Shaped { endpoint: "productAnalytics/enabled".to_owned(), args: json!({}), shape: Shape::Wrap { key: "enabled" } }
        );
        assert_eq!(
            plan("productAnalytics/report", &json!({ "event": { "eventName": "desktop_app_launch", "attributes": {}, "timestamp": 1 } })),
            Plan::Unary { endpoint: "productAnalytics/report".to_owned(), args: json!({ "event": { "eventName": "desktop_app_launch", "attributes": {}, "timestamp": 1 } }) }
        );
    }

    #[test]
    fn account_sign_in_echoes_origin_and_desktop_source() {
        let planned = plan_with_origin("account/sign-in", &json!({ "locale": "en", "timezoneOffsetSeconds": -18000 }), "http://127.0.0.1:9");
        let Plan::Unary { endpoint, args } = planned else { panic!("expected unary, got {planned:?}") };
        assert_eq!(endpoint, "account/startSignIn");
        assert_eq!(args["callbackOrigin"], "http://127.0.0.1:9");
        assert_eq!(args["loginSource"], "desktop");
        assert_eq!(args["client"]["timezoneOffsetSeconds"], -18000);
    }

    #[test]
    fn apply_shape_reshape_cases() {
        assert_eq!(apply_shape(Shape::Wrap { key: "plugins" }, json!([1])), json!({ "plugins": [1] }));
        assert_eq!(apply_shape(Shape::Wrap { key: "plugins" }, json!({ "plugins": [] })), json!({ "plugins": [] }));
        assert_eq!(apply_shape(Shape::CommandList, json!([{ "name": "compact" }])), json!({ "commands": [{ "name": "compact" }] }));
        assert_eq!(apply_shape(Shape::PresetSelection, json!("base")), json!({ "agentPreset": "base" }));
        assert_eq!(apply_shape(Shape::AccountProfile, Value::Null), json!({ "status": "unavailable" }));
        assert_eq!(apply_shape(Shape::AccountProfile, json!({ "name": "Ada" })), json!({ "status": "ready", "value": { "name": "Ada" } }));
        assert_eq!(
            apply_shape(Shape::AccountBalance, json!({ "wallets": [{ "currency": "USD", "balance": "1" }] })),
            json!({ "status": "ready", "value": [{ "currency": "USD", "balance": "1" }], "bonusWallets": [] })
        );
        assert_eq!(apply_shape(Shape::FeedbackValue, json!({ "items": [] })), json!({ "value": { "items": [] } }));
        assert_eq!(
            apply_shape(Shape::ConnectorList, json!([{ "name": "m", "configured": true, "status": "connected", "authorization": { "phase": "waiting-browser", "authorizationUrl": "http://x" } }])),
            json!({ "connectors": [{ "name": "m", "configured": true, "state": "connected", "authorization": { "phase": "waiting-browser", "url": "http://x" } }] })
        );
        assert_eq!(
            apply_shape(Shape::PluginChange, json!({ "application": "applied", "target": "pkg" })),
            json!({ "application": "applied", "target": "pkg", "bundle": "pkg" })
        );
        assert_eq!(
            apply_shape(Shape::ConnectorAuthorization, json!({ "id": "a1", "phase": "waiting-browser", "authorizationUrl": "http://x", "lastError": "boom" })),
            json!({ "id": "a1", "phase": "waiting-browser", "url": "http://x", "error": "boom" })
        );
        assert_eq!(
            apply_shape(Shape::PresetComposition, json!([{ "id": "min", "isDefault": false, "rows": [{ "entryId": "e1", "moduleName": "mod", "enabled": true, "fiberState": 2 }] }])),
            json!({ "presets": [{ "id": "min", "isDefault": false, "rows": [{ "entryId": "e1", "moduleName": "mod", "enabled": true, "fiberState": "ACTIVE" }] }] })
        );
        assert_eq!(
            apply_shape(Shape::SessionStatusList, json!({ "type": "baseline", "items": [{ "sessionId": "s1" }] })),
            json!({ "items": [{ "sessionId": "s1" }] })
        );
        assert_eq!(
            plan("session/context-pressure", &json!({ "sessionId": "s1" })),
            Plan::Shaped { endpoint: "session/projections".to_owned(), args: json!({ "request": { "sessionId": "s1" } }), shape: Shape::ContextPressure }
        );
        assert_eq!(
            apply_shape(Shape::ContextPressure, json!({ "kind": "sequenced", "asOfSeq": 9, "values": { "contextPressure": { "pressureTokens": 125, "contextWindow": 64000 } } })),
            json!({ "pressureTokens": 125, "contextWindow": 64000 })
        );
        assert_eq!(apply_shape(Shape::ContextPressure, Value::Null), json!({}));
    }
}
