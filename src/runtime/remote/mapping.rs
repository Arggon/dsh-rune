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
//! schedule, account, feedback, presets, connectors, commands, action
//! cards, cotTranslation, sidechat, and imConnector, with result reshaping
//! in apply_shape.
//! Anything unmapped is
//! typed-unsupported, never a silent local fallback.
//! DeepSeek chat import limits (deepseekChatImport/limits) rides the same
//! unary arm; the raw archive upload itself is not a gateway envelope and
//! travels the plain POST in rpc.rs.

use serde_json::{Value, json};

use crate::runtime::protocol::{opt_str, str_or};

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
    /// One gateway stream whose items arrive as successive unary results
    /// under the Bridge request id (readAloud/synthesize, readAloud/sample).
    /// Each item becomes `Event::Response { id, Ok(value) }`, `End` becomes
    /// the terminal `Ok({streamEnded: true})` marker, and `Error` becomes
    /// the terminal `Err`. The app folds frames in arrival order; stop
    /// cancels by dispatching `readAloud/cancel` with this id (see dispatch).
    Stream {
        /// Stream endpoint to open.
        endpoint: String,
        /// Wire args object for the open frame.
        args: Value,
        /// Session scope for the stream resource, when session-scoped.
        session_id: Option<String>,
    },
    /// No gateway equivalent in remote mode: the backend answers a typed
    /// remoteUnsupported error for this method.
    Unsupported,
}

/// SDK-shaped result synthesis for gateway values that differ by wrapper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Shape {
    /// Wrap a bare value as {key: value} unless already wrapped.
    Wrap { key: &'static str },
    /// bare array -> {commands: [...]}
    CommandList,
    /// watch rows -> {connectors: [{name, configured, state, authorization{phase,url}}]}
    ConnectorList,
    /// gateway mutation result -> ensure bundle mirrors target for toasts.
    PluginChange,
    /// waitForInstall result (change or null) -> {result} with the PluginChange mirror.
    PluginInstallWait,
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
    /// imConnector snapshot passes through untouched (the wire shape is the
    /// SDK-shaped value the Bots view parses).
    Passthrough,
}

/// Reshape one successful gateway result into the value the corresponding
/// Bridge response handler parses. Unknown shapes pass through untouched.
pub(super) fn apply_shape(shape: Shape, value: Value) -> Value {
    match shape {
        Shape::Passthrough => value,
        Shape::Wrap { key } => {
            if value
                .as_object()
                .is_some_and(|object| object.contains_key(key))
            {
                value
            } else {
                json!({ key: value })
            }
        }
        Shape::CommandList => {
            if value.is_array() {
                json!({ "commands": value })
            } else {
                value
            }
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
        Shape::PluginInstallWait => {
            if value.is_null() {
                json!({ "result": null })
            } else {
                json!({ "result": apply_shape(Shape::PluginChange, value) })
            }
        }
        Shape::PresetSelection => {
            if let Some(text) = value.as_str() {
                json!({ "agentPreset": text })
            } else {
                value
            }
        }
        Shape::AccountProfile => {
            if value.is_null() {
                json!({ "status": "unavailable" })
            } else {
                json!({ "status": "ready", "value": value })
            }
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
            } else if value
                .as_object()
                .is_some_and(|object| object.contains_key("notifications"))
            {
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
            const FIBER_STATES: [&str; 6] = [
                "PENDING",
                "LOADING",
                "ACTIVE",
                "FAILED",
                "DISPOSED",
                "UNLOADING",
            ];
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
    str_or(params, key, "").to_string()
}

/// Translate one Bridge method plus SDK params into a gateway plan.
#[cfg(test)]
pub(super) fn plan(method: &str, params: &Value) -> Plan {
    plan_with_origin(method, params, "")
}

/// Like plan, with the host origin for endpoints that must echo it back
/// (account sign-in callbackOrigin).
#[cfg(test)]
pub(super) fn plan_with_origin(method: &str, params: &Value, origin: &str) -> Plan {
    plan_with_context(method, params, origin, None)
}

/// Like plan_with_origin, with the active remote session for cwd-form
/// session-scoped adaptations (skills/list derives its workspace host-side
/// from the session; the local cwd param is ignored in remote mode).
pub(super) fn plan_with_context(
    method: &str,
    params: &Value,
    origin: &str,
    active_session: Option<&str>,
) -> Plan {
    match method {
        "session/query" => prompt_or_command_plan(params),
        "session/resume" => Plan::Resume {
            session_id: text_field(params, "sessionId"),
        },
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
            Plan::Unary {
                endpoint: "session/fork".to_owned(),
                args: json!({ "request": request }),
            }
        }
        "session/working-directory/set" => Plan::Unary {
            endpoint: "session/workingDirectorySet".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "path": text_field(params, "path") } }),
        },
        "session/working-directory/get" => Plan::Unary {
            endpoint: "session/workingDirectoryGet".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }),
        },
        "session/retry" => retry_plan(params),
        "session/cancel" => Plan::Unary {
            endpoint: "session/cancel".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }),
        },
        "session/queue/edit" => queue_plan(
            params,
            json!({ "kind": "edit", "content": [{ "type": "text", "text": text_field(params, "text") }] }),
        ),
        "session/queue/remove" => queue_plan(params, json!({ "kind": "remove" })),
        "session/queue/steer" => queue_plan(params, json!({ "kind": "steer" })),
        "files/upload" => Plan::Unary {
            endpoint: "fileUploads/upload".to_owned(),
            args: json!({
                "agentId": text_field(params, "sessionId"),
                "request": { "data": text_field(params, "data"), "name": text_field(params, "name") },
            }),
        },
        "plugins/list" => Plan::Shaped {
            endpoint: "pluginManager/listPlugins".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "plugins" },
        },
        "plugins/set-enabled" => Plan::Shaped {
            endpoint: "pluginManager/setPluginEnabled".to_owned(),
            args: json!({ "id": text_field(params, "id"), "enabled": params.get("enabled").and_then(Value::as_bool).unwrap_or(false) }),
            shape: Shape::PluginChange,
        },
        "connectors/list" => Plan::WatchFirst {
            endpoint: "mcpManager/watch".to_owned(),
            args: json!({}),
            shape: Shape::ConnectorList,
        },
        "plugins/bundles" => Plan::Shaped {
            endpoint: "pluginManager/listBundles".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "bundles" },
        },
        "plugins/install" => Plan::Shaped {
            endpoint: "pluginManager/installBundle".to_owned(),
            args: json!({ "spec": text_field(params, "spec"), "options": plugin_install_options(params) }),
            shape: Shape::PluginChange,
        },
        "plugins/inspect" => Plan::Shaped {
            endpoint: "pluginManager/inspect".to_owned(),
            args: json!({ "spec": text_field(params, "spec"), "options": plugin_inspect_options(params) }),
            shape: Shape::Wrap { key: "inspection" },
        },
        "plugins/wait-install" => Plan::Shaped {
            endpoint: "pluginManager/waitForInstall".to_owned(),
            args: json!({ "requestId": text_field(params, "requestId") }),
            shape: Shape::PluginInstallWait,
        },
        "plugins/cancel-install" => Plan::Unary {
            endpoint: "pluginManager/cancelInstall".to_owned(),
            args: json!({ "requestId": text_field(params, "requestId") }),
        },
        "plugins/remove" => Plan::Shaped {
            endpoint: "pluginManager/removeBundle".to_owned(),
            args: json!({ "name": text_field(params, "name") }),
            shape: Shape::PluginChange,
        },
        "plugins/set-bundle-enabled" => Plan::Shaped {
            endpoint: "pluginManager/setBundleEnabled".to_owned(),
            args: json!({ "name": text_field(params, "name"), "enabled": params.get("enabled").and_then(Value::as_bool).unwrap_or(false) }),
            shape: Shape::PluginChange,
        },
        "connectors/restart" => Plan::Unary {
            endpoint: "mcpManager/restart".to_owned(),
            args: json!({ "name": text_field(params, "name") }),
        },
        "connectors/authorize" => Plan::Shaped {
            endpoint: "mcpManager/startAuthorization".to_owned(),
            args: json!({ "name": text_field(params, "name") }),
            shape: Shape::ConnectorAuthorization,
        },
        "connectors/cancel-authorization" => Plan::Unary {
            endpoint: "mcpManager/cancelAuthorization".to_owned(),
            args: json!({ "name": text_field(params, "name"), "id": text_field(params, "id") }),
        },
        "connectors/sign-out" => Plan::Unary {
            endpoint: "mcpManager/signOut".to_owned(),
            args: json!({ "name": text_field(params, "name") }),
        },
        "presets/list" => Plan::Unary {
            endpoint: "agentPresets/list".to_owned(),
            args: json!({}),
        },
        "presets/select" => Plan::Shaped {
            endpoint: "agentPresets/select".to_owned(),
            args: json!({ "agentId": text_field(params, "sessionId"), "agentPreset": text_field(params, "agentPreset") }),
            shape: Shape::PresetSelection,
        },
        "presets/read" => Plan::Unary {
            endpoint: "agentPresets/read".to_owned(),
            args: json!({ "agentPreset": text_field(params, "agentPreset") }),
        },
        "presets/composition" => Plan::Shaped {
            endpoint: "agentPresets/composition".to_owned(),
            args: preset_composition_args(params),
            shape: Shape::PresetComposition,
        },
        "presets/set-default" => Plan::Shaped {
            endpoint: "agentPresets/setDefault".to_owned(),
            args: preset_set_default_args(params),
            shape: Shape::PresetSelection,
        },
        "settings/describe" => Plan::Unary {
            endpoint: "settings/describe".to_owned(),
            args: json!({}),
        },
        "productAnalytics/enabled" => Plan::Shaped {
            endpoint: "productAnalytics/enabled".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "enabled" },
        },
        "productAnalytics/report" => Plan::Unary {
            endpoint: "productAnalytics/report".to_owned(),
            args: json!({ "event": params.get("event").cloned().unwrap_or_else(|| json!({})) }),
        },
        "settings/mutate" => Plan::Unary {
            endpoint: "settings/mutate".to_owned(),
            args: params.clone(),
        },
        "credentials/describe" => Plan::Shaped {
            endpoint: "credentials/describe".to_owned(),
            args: json!({ "refs": params.get("refs").cloned().unwrap_or_else(|| json!([])) }),
            shape: Shape::Wrap { key: "credentials" },
        },
        "credentials/set" => Plan::Unary {
            endpoint: "credentials/set".to_owned(),
            args: json!({ "ref": text_field(params, "ref"), "value": text_field(params, "value") }),
        },
        "credentials/unset" => Plan::Unary {
            endpoint: "credentials/unset".to_owned(),
            args: json!({ "ref": text_field(params, "ref") }),
        },
        "market/list-indexes" => Plan::Shaped {
            endpoint: "pluginMarket/listIndexes".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "indexes" },
        },
        "market/set-indexes" => Plan::Unary {
            endpoint: "pluginMarket/setIndexes".to_owned(),
            args: json!({ "urls": params.get("urls").cloned().unwrap_or_else(|| json!([])) }),
        },
        "market/search" => Plan::Unary {
            endpoint: "pluginMarket/search".to_owned(),
            args: json!({ "url": text_field(params, "url"), "query": market_query(params) }),
        },
        "market/read-detail" => Plan::Unary {
            endpoint: "pluginMarket/readEntryDetail".to_owned(),
            args: json!({ "url": text_field(params, "url"), "name": text_field(params, "name"), "version": text_field(params, "version"), "language": text_field(params, "language") }),
        },
        "action-cards/act" => Plan::Unary {
            endpoint: "actionCards/act".to_owned(),
            args: json!({ "agentId": text_field(params, "sessionId"), "cardId": text_field(params, "cardId"), "verb": text_field(params, "verb") }),
        },
        "schedule/catalog" => Plan::Shaped {
            endpoint: "schedule/catalog".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "tasks" },
        },
        "schedule/edit" => Plan::Unary {
            endpoint: "schedule/edit".to_owned(),
            args: json!({ "request": schedule_edit_request(params) }),
        },
        "schedule/run" => Plan::Unary {
            endpoint: "schedule/run".to_owned(),
            args: json!({ "request": { "id": text_field(params, "id") } }),
        },
        "account/state" => Plan::Unary {
            endpoint: "account/getState".to_owned(),
            args: json!({}),
        },
        "account/profile" => Plan::Shaped {
            endpoint: "account/getProfile".to_owned(),
            args: json!({ "client": account_client(params) }),
            shape: Shape::AccountProfile,
        },
        "account/balance" => Plan::Shaped {
            endpoint: "account/getBalance".to_owned(),
            args: json!({ "client": account_client(params) }),
            shape: Shape::AccountBalance,
        },
        "account/sign-out" => Plan::Unary {
            endpoint: "account/signOut".to_owned(),
            args: json!({ "client": account_client(params) }),
        },
        "account/sign-in" => Plan::Unary {
            endpoint: "account/startSignIn".to_owned(),
            args: json!({ "client": account_client(params), "callbackOrigin": origin, "loginSource": "desktop" }),
        },
        "account/cancel-sign-in" => Plan::Unary {
            endpoint: "account/cancelSignIn".to_owned(),
            args: json!({ "attemptId": text_field(params, "attemptId") }),
        },
        "account/notifications" => Plan::Shaped {
            endpoint: "account/getNotifications".to_owned(),
            args: json!({ "client": account_client(params) }),
            shape: Shape::AccountNotifications,
        },
        "account/notification-event" => Plan::Unary {
            endpoint: "account/reportNotificationEvent".to_owned(),
            args: json!({ "id": text_field(params, "id"), "event": text_field(params, "event"), "client": account_client(params) }),
        },
        "commands/list" => Plan::Shaped {
            endpoint: "commands/list".to_owned(),
            args: json!({ "agentId": text_field(params, "sessionId") }),
            shape: Shape::CommandList,
        },
        "speech/transcribe" => Plan::Unary {
            endpoint: "speech/transcribe".to_owned(),
            args: json!({ "request": speech_transcribe_request(params) }),
        },
        "speech/catalog" => Plan::Unary {
            endpoint: "speech/catalog".to_owned(),
            args: json!({}),
        },
        "speech/configure" => Plan::Unary {
            endpoint: "speech/configure".to_owned(),
            args: json!({ "patch": params.get("patch").cloned().unwrap_or_else(|| json!({})) }),
        },
        "speech/prepare" => Plan::Unary {
            endpoint: "speech/prepare".to_owned(),
            args: speech_prepare_args(params),
        },
        "speech/cancel-preparation" => Plan::Unary {
            endpoint: "speech/cancelPreparation".to_owned(),
            args: json!({ "providerId": text_field(params, "providerId") }),
        },
        "session-status/list" => Plan::WatchFirst {
            endpoint: "sessionStatus/follow".to_owned(),
            args: json!({}),
            shape: Shape::SessionStatusList,
        },
        "session/context-pressure" => Plan::Shaped {
            endpoint: "session/projections".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }),
            shape: Shape::ContextPressure,
        },
        "session-status/mark" => Plan::Unary {
            endpoint: "sessionStatus/mark".to_owned(),
            args: json!({ "sessionId": text_field(params, "sessionId"), "action": params.get("action").cloned().unwrap_or(Value::Null) }),
        },
        "skills/list" | "skills/get" => {
            match opt_str(params, "sessionId").or_else(|| active_session.map(str::to_owned)) {
                Some(session_id) => {
                    let mut request = json!({ "sessionId": session_id });
                    if method == "skills/get" {
                        request["name"] = json!(text_field(params, "name"));
                    }
                    Plan::Unary {
                        endpoint: method.to_owned(),
                        args: json!({ "request": request }),
                    }
                }
                None => Plan::Unsupported,
            }
        }
        "feedback/list" => Plan::Shaped {
            endpoint: "messageFeedback/list".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }),
            shape: Shape::FeedbackValue,
        },
        "feedback/put" => Plan::Unary {
            endpoint: "messageFeedback/put".to_owned(),
            args: json!({ "request": feedback_put_request(params) }),
        },
        "feedback/delete" => Plan::Unary {
            endpoint: "messageFeedback/delete".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "messageId": text_field(params, "messageId"), "ifVersion": params.get("ifVersion").cloned().unwrap_or(Value::Null) } }),
        },
        "cotTranslation/limits" => Plan::Unary {
            endpoint: "cotTranslation/limits".to_owned(),
            args: json!({}),
        },
        "cotTranslation/translate" => Plan::Unary {
            endpoint: "cotTranslation/translate".to_owned(),
            args: cot_translation_args(params),
        },
        // DeepSeek chat import limits: the generated table is
        // deepseekChatImport/limits with empty args and a bare
        // {maxUploadBytes} result (the browser checks file size against
        // it before uploading; owner-only on the host).
        "deepseekChatImport/limits" => Plan::Unary {
            endpoint: "deepseekChatImport/limits".to_owned(),
            args: json!({}),
        },
        "sidechat/fork" => Plan::Unary {
            endpoint: "sidechat/fork".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId") } }),
        },
        "readAloud/plan" => Plan::Unary {
            endpoint: "readAloud/plan".to_owned(),
            args: json!({ "target": { "sessionId": text_field(params, "sessionId"), "messageId": text_field(params, "messageId") } }),
        },
        "readAloud/configure" => Plan::Unary {
            endpoint: "readAloud/configure".to_owned(),
            args: json!({ "selection": { "voice": text_field(params, "voice") } }),
        },
        "readAloud/follow" => Plan::WatchFirst {
            endpoint: "readAloud/follow".to_owned(),
            args: json!({}),
            shape: Shape::Passthrough,
        },
        "readAloud/synthesize" => read_aloud_synthesize_plan(params),
        "readAloud/sample" => Plan::Stream {
            endpoint: "readAloud/sample".to_owned(),
            args: sample_args(params),
            session_id: None,
        },
        // readAloud/cancel is intercepted in dispatch (it cancels a local
        // stream sink, not a gateway unary); the arm documents the method.
        "readAloud/cancel" => Plan::Unsupported,
        // Claude Code mods band: watchBand is a live snapshot stream (Plan::Stream,
        // same successive-Response shape as readAloud); pressBand is unary. Flat
        // Typert args keyed by agentId (= SessionId); cancellation reuses the
        // readAloud/cancel intercept in dispatch (no backend fork).
        "claudeCodeMods/watchBand" => Plan::Stream {
            endpoint: "claudeCodeMods/watchBand".to_owned(),
            args: claude_code_mods_watch_args(params),
            session_id: opt_str(params, "agentId").or_else(|| opt_str(params, "sessionId")),
        },
        "claudeCodeMods/pressBand" => Plan::Unary {
            endpoint: "claudeCodeMods/pressBand".to_owned(),
            args: claude_code_mods_press_args(params),
        },
        "environmentOption/state" => Plan::Unary {
            endpoint: "environmentOption/state".to_owned(),
            args: json!({ "sessionId": text_field(params, "sessionId") }),
        },
        "environmentOption/listDirectories" => Plan::Unary {
            endpoint: "environmentOption/listDirectories".to_owned(),
            args: environment_listing_args(params),
        },
        "environmentOption/setSelection" => Plan::Unary {
            endpoint: "environmentOption/setSelection".to_owned(),
            args: environment_set_selection_args(params),
        },
        "environmentOption/clearSelection" => Plan::Unary {
            endpoint: "environmentOption/clearSelection".to_owned(),
            args: json!({ "sessionId": text_field(params, "sessionId") }),
        },
        // IM bots: watch is a snapshot stream whose first yield is the full
        // ImConnectorSnapshot (changed=true on open), so WatchFirst +
        // re-dispatch on Refresh fits; check is unary with flat {id} args
        // per the generated remote-client table.
        "imConnector/watch" => Plan::WatchFirst {
            endpoint: "imConnector/watch".to_owned(),
            args: json!({}),
            shape: Shape::Passthrough,
        },
        "imConnector/check" => Plan::Unary {
            endpoint: "imConnector/check".to_owned(),
            args: json!({ "id": text_field(params, "id") }),
        },
        // IM bot writes (unary): the wire args are keyed by the generated
        // remote-client table — create nests the request, update carries
        // {id, patch}. provision is a Plan::Stream (readAloud shape): its
        // notice/created frames arrive as successive Event::Responses
        // under the Bridge id, and cancellation rides the generic
        // readAloud/cancel intercept in dispatch (no backend fork).
        "imConnector/provision" => Plan::Stream {
            endpoint: "imConnector/provision".to_owned(),
            args: im_bot_provision_args(params),
            session_id: None,
        },
        "imConnector/create" => Plan::Unary {
            endpoint: "imConnector/create".to_owned(),
            args: im_bot_create_args(params),
        },
        "imConnector/update" => Plan::Unary {
            endpoint: "imConnector/update".to_owned(),
            args: im_bot_update_args(params),
        },
        "imConnector/setSecret" => Plan::Unary {
            endpoint: "imConnector/setSecret".to_owned(),
            args: im_bot_set_secret_args(params),
        },
        "imConnector/removeBot" => Plan::Unary {
            endpoint: "imConnector/removeBot".to_owned(),
            args: im_bot_remove_args(params),
        },
        // Forge review threads (review-page twins, all unary per the
        // generated remote-client table): thread list keyed flat by
        // {url, headSha, fresh}; thread write and submit carry their
        // nested write/request. The session-scoped twins
        // (changeRequestReview etc.) need a track binding + polled
        // snapshot the CLI list never establishes, so these serve any
        // provider-known URL; a cold host snapshot answers a typed
        // stale/review failure and the app degrades to the CLI path.
        "forgePanel/reviewThreads" => Plan::Unary {
            endpoint: "forgePanel/reviewThreads".to_owned(),
            args: forge_review_threads_args(params),
        },
        "forgePanel/reviewThreadWrite" => Plan::Unary {
            endpoint: "forgePanel/reviewThreadWrite".to_owned(),
            args: forge_review_thread_write_args(params),
        },
        "forgePanel/reviewSubmit" => Plan::Unary {
            endpoint: "forgePanel/reviewSubmit".to_owned(),
            args: forge_review_submit_args(params),
        },
        _ => Plan::Unsupported,
    }
}

mod plans;

use self::plans::{
    account_client, claude_code_mods_press_args, claude_code_mods_watch_args, cot_translation_args,
    environment_listing_args, environment_set_selection_args, feedback_put_request,
    forge_review_submit_args, forge_review_thread_write_args, forge_review_threads_args,
    im_bot_create_args, im_bot_provision_args, im_bot_remove_args, im_bot_set_secret_args,
    im_bot_update_args, market_query, plugin_inspect_options, plugin_install_options,
    preset_composition_args, preset_set_default_args, prompt_or_command_plan, queue_plan,
    read_aloud_synthesize_plan, retry_plan, sample_args, schedule_edit_request,
    speech_prepare_args, speech_transcribe_request,
};
