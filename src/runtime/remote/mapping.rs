use serde_json::{Value, json};

use crate::runtime::protocol::{opt_str, str_or};

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Plan {
    Unary {
        endpoint: String,
        args: Value,
    },
    Shaped {
        endpoint: String,
        args: Value,
        shape: Shape,
    },
    WatchFirst {
        endpoint: String,
        args: Value,
        shape: Shape,
    },
    Prompt {
        session_id: String,
        request_id: String,
        agent_preset: Option<String>,
        request: Value,
    },
    Command {
        session_id: String,
        agent_preset: Option<String>,
        line: String,
        attachments: Value,
    },
    Resume {
        session_id: String,
    },
    Stream {
        endpoint: String,
        args: Value,
        session_id: Option<String>,
    },
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shape {
    Wrap { key: &'static str },
    CommandList,
    ConnectorList,
    PluginChange,
    PluginInstallWait,
    PresetSelection,
    AccountProfile,
    AccountBalance,
    AccountNotifications,
    FeedbackValue,
    ConnectorAuthorization,
    PresetComposition,
    SessionStatusList,
    ContextPressure,
    Passthrough,
}

fn text_field(params: &Value, key: &str) -> String {
    str_or(params, key, "").to_string()
}

#[cfg(test)]
pub(super) fn plan(method: &str, params: &Value) -> Plan {
    plan_with_origin(method, params, "")
}

#[cfg(test)]
pub(super) fn plan_with_origin(method: &str, params: &Value, origin: &str) -> Plan {
    plan_with_context(method, params, origin, None)
}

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
        "permission/preset-set" => Plan::Unary {
            endpoint: "permissionPresets/set".to_owned(),
            args: json!({ "request": { "sessionId": text_field(params, "sessionId"), "preset": text_field(params, "preset") } }),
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
        "readAloud/cancel" => Plan::Unsupported,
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
        "imConnector/watch" => Plan::WatchFirst {
            endpoint: "imConnector/watch".to_owned(),
            args: json!({}),
            shape: Shape::Passthrough,
        },
        "imConnector/check" => Plan::Unary {
            endpoint: "imConnector/check".to_owned(),
            args: json!({ "id": text_field(params, "id") }),
        },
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
        "forgePanel/track" => Plan::Unary {
            endpoint: "forgePanel/track".to_owned(),
            args: forge_track_args(params),
        },
        "forgePanel/changeRequestReview" => Plan::Unary {
            endpoint: "forgePanel/changeRequestReview".to_owned(),
            args: forge_change_review_args(params),
        },
        "forgePanel/changeRequestReviewWrite" => Plan::Unary {
            endpoint: "forgePanel/changeRequestReviewWrite".to_owned(),
            args: forge_change_review_write_args(params),
        },
        "worktrees/createRemote" => Plan::Unary {
            endpoint: "worktrees/createRemote".to_owned(),
            args: worktree_create_args(params),
        },
        "worktrees/enterRemote" => Plan::Unary {
            endpoint: "worktrees/enterRemote".to_owned(),
            args: worktree_enter_args(params),
        },
        "worktrees/restoreRemote" => Plan::Unary {
            endpoint: "worktrees/restoreRemote".to_owned(),
            args: worktree_restore_args(params),
        },
        "worktrees/exitRemote" => Plan::Unary {
            endpoint: "worktrees/exitRemote".to_owned(),
            args: worktree_exit_args(params),
        },
        "forgePanel/follow" => Plan::Stream {
            endpoint: "forgePanel/follow".to_owned(),
            args: forge_panel_follow_args(params),
            session_id: opt_str(params, "sessionId").or_else(|| {
                params
                    .get("request")
                    .and_then(|request| opt_str(request, "sessionId"))
            }),
        },
        _ => Plan::Unsupported,
    }
}

mod plans;
mod shape;

use self::plans::*;
pub(crate) use self::shape::apply_shape;
