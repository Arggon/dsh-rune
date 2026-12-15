use serde_json::{Value, json};

use super::mapping::*;

#[test]
fn maps_rename_fork_and_queue() {
    assert_eq!(
        plan(
            "session/rename",
            &json!({ "sessionId": "s1", "title": "New" })
        ),
        Plan::Unary {
            endpoint: "session/rename".to_owned(),
            args: json!({ "request": { "sessionId": "s1", "title": "New" } })
        }
    );
    assert_eq!(
        plan("session/fork", &json!({ "sessionId": "s1", "atSeq": 7 })),
        Plan::Unary {
            endpoint: "session/fork".to_owned(),
            args: json!({ "request": { "sessionId": "s1", "atSeq": 7 } })
        }
    );
    assert_eq!(
        plan(
            "session/queue/edit",
            &json!({ "sessionId": "s1", "itemId": "m1", "text": "again" })
        ),
        Plan::Unary {
            endpoint: "session/updateQueue".to_owned(),
            args: json!({ "request": { "sessionId": "s1", "itemId": "m1", "action": { "kind": "edit", "content": [{ "type": "text", "text": "again" }] } } })
        }
    );
    assert_eq!(
        plan(
            "session/queue/steer",
            &json!({ "sessionId": "s1", "itemId": "m1" })
        ),
        Plan::Unary {
            endpoint: "session/updateQueue".to_owned(),
            args: json!({ "request": { "sessionId": "s1", "itemId": "m1", "action": { "kind": "steer" } } })
        }
    );
    assert_eq!(
        plan("session/cancel", &json!({ "sessionId": "s1" })),
        Plan::Unary {
            endpoint: "session/cancel".to_owned(),
            args: json!({ "request": { "sessionId": "s1" } })
        }
    );
    assert_eq!(
        plan("permission/preset-set", &json!({ "sessionId": "s1", "preset": "read-only" })),
        Plan::Unary { endpoint: "permissionPresets/set".to_owned(), args: json!({ "request": { "sessionId": "s1", "preset": "read-only" } }) }
    );
}

#[test]
fn maps_session_list_and_upload() {
    assert_eq!(
        plan("session/list", &json!({})),
        Plan::Unary {
            endpoint: "session/list".to_owned(),
            args: json!({ "_request": {} })
        }
    );
    assert_eq!(
        plan(
            "files/upload",
            &json!({ "sessionId": "s1", "name": "a.txt", "data": "AA==" })
        ),
        Plan::Unary {
            endpoint: "fileUploads/upload".to_owned(),
            args: json!({ "agentId": "s1", "request": { "data": "AA==", "name": "a.txt" } })
        }
    );
}

#[test]
fn maps_plain_prompt_with_media_type_reshape() {
    let planned = plan(
        "session/query",
        &json!({
            "sessionId": "s1",
            "timeZone": "UTC",
            "contentBlocks": [
                { "type": "text", "text": "hello" },
                { "type": "image", "mimeType": "image/png", "data": "AA==", "name": "p.png" },
                { "type": "file", "receiptId": "r1" },
            ],
        }),
    );
    let Plan::Prompt {
        session_id,
        request,
        ..
    } = planned
    else {
        panic!("expected prompt plan, got {planned:?}")
    };
    assert_eq!(session_id, "s1");
    assert_eq!(request["mode"], "queue");
    assert_eq!(request["clientTimeZone"], "UTC");
    assert_eq!(
        request["content"][0],
        json!({ "type": "text", "text": "hello" })
    );
    assert_eq!(
        request["content"][1],
        json!({ "type": "image", "mediaType": "image/png", "data": "AA==", "name": "p.png" })
    );
    assert_eq!(
        request["content"][2],
        json!({ "type": "file", "receiptId": "r1" })
    );
    assert!(
        request["requestId"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    );
}

#[test]
fn maps_slash_line_to_command_plan() {
    let planned = plan(
        "session/query",
        &json!({
            "sessionId": "s1",
            "contentBlocks": [{ "type": "text", "text": "/compact" }],
        }),
    );
    assert_eq!(
        planned,
        Plan::Command {
            session_id: "s1".to_owned(),
            agent_preset: None,
            line: "/compact".to_owned(),
            attachments: json!([])
        }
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
    assert_eq!(
        plan("session/resume", &json!({ "sessionId": "s1" })),
        Plan::Resume {
            session_id: "s1".to_owned()
        }
    );
}

#[test]
fn leaves_unmapped_methods_unsupported() {
    assert_eq!(
        plan(
            "session/working-directory/get",
            &json!({ "sessionId": "s1" })
        ),
        Plan::Unary {
            endpoint: "session/workingDirectoryGet".to_owned(),
            args: json!({ "request": { "sessionId": "s1" } })
        }
    );
    assert_eq!(
        plan_with_context("skills/list", &json!({ "cwd": "/tmp" }), "", None),
        Plan::Unsupported
    );
    assert_eq!(plan("unknown/method", &json!({})), Plan::Unsupported);
}

#[test]
fn maps_closure_pack2_remote_methods() {
    assert_eq!(
        plan(
            "session/working-directory/set",
            &json!({ "sessionId": "s1", "path": "/x" })
        ),
        Plan::Unary {
            endpoint: "session/workingDirectorySet".to_owned(),
            args: json!({ "request": { "sessionId": "s1", "path": "/x" } })
        }
    );
    assert_eq!(
        plan(
            "presets/set-default",
            &json!({ "agentPreset": "x", "expectedRevision": 3 })
        ),
        Plan::Shaped {
            endpoint: "agentPresets/setDefault".to_owned(),
            args: json!({ "agentPreset": "x", "expectedRevision": 3 }),
            shape: Shape::PresetSelection
        }
    );
    assert_eq!(
        plan("presets/composition", &json!({ "agentPreset": "x" })),
        Plan::Shaped {
            endpoint: "agentPresets/composition".to_owned(),
            args: json!({ "agentPreset": "x" }),
            shape: Shape::PresetComposition
        }
    );
    assert_eq!(
        plan("presets/composition", &json!({})),
        Plan::Shaped {
            endpoint: "agentPresets/composition".to_owned(),
            args: json!({}),
            shape: Shape::PresetComposition
        }
    );
    assert_eq!(
        plan("connectors/authorize", &json!({ "name": "m" })),
        Plan::Shaped {
            endpoint: "mcpManager/startAuthorization".to_owned(),
            args: json!({ "name": "m" }),
            shape: Shape::ConnectorAuthorization
        }
    );
    assert_eq!(
        plan(
            "connectors/cancel-authorization",
            &json!({ "name": "m", "id": "a1" })
        ),
        Plan::Unary {
            endpoint: "mcpManager/cancelAuthorization".to_owned(),
            args: json!({ "name": "m", "id": "a1" })
        }
    );
    assert_eq!(
        plan("connectors/sign-out", &json!({ "name": "m" })),
        Plan::Unary {
            endpoint: "mcpManager/signOut".to_owned(),
            args: json!({ "name": "m" })
        }
    );
}

#[test]
fn maps_speech_and_session_status_methods() {
    assert_eq!(
        plan(
            "speech/transcribe",
            &json!({ "audioBase64": "AA==", "language": "en" })
        ),
        Plan::Unary {
            endpoint: "speech/transcribe".to_owned(),
            args: json!({ "request": { "audioBase64": "AA==", "language": "en" } })
        }
    );
    assert_eq!(
        plan("speech/catalog", &json!({})),
        Plan::Unary {
            endpoint: "speech/catalog".to_owned(),
            args: json!({})
        }
    );
    assert_eq!(
        plan("speech/prepare", &json!({ "providerId": "p1" })),
        Plan::Unary {
            endpoint: "speech/prepare".to_owned(),
            args: json!({ "providerId": "p1" })
        }
    );
    assert_eq!(
        plan(
            "session-status/mark",
            &json!({ "sessionId": "s1", "action": { "type": "unread" } })
        ),
        Plan::Unary {
            endpoint: "sessionStatus/mark".to_owned(),
            args: json!({ "sessionId": "s1", "action": { "type": "unread" } })
        }
    );
    assert_eq!(
        plan("session-status/list", &json!({})),
        Plan::WatchFirst {
            endpoint: "sessionStatus/follow".to_owned(),
            args: json!({}),
            shape: Shape::SessionStatusList
        }
    );
}

#[test]
fn skills_list_cwd_form_uses_active_remote_session() {
    assert_eq!(
        plan_with_context("skills/list", &json!({ "cwd": "/local" }), "", Some("s9")),
        Plan::Unary {
            endpoint: "skills/list".to_owned(),
            args: json!({ "request": { "sessionId": "s9" } })
        }
    );
    assert_eq!(
        plan_with_context(
            "skills/get",
            &json!({ "name": "review", "cwd": "/local" }),
            "",
            Some("s9")
        ),
        Plan::Unary {
            endpoint: "skills/get".to_owned(),
            args: json!({ "request": { "sessionId": "s9", "name": "review" } })
        }
    );
}

#[test]
fn maps_admin_unary_and_shaped_methods() {
    assert_eq!(
        plan("plugins/list", &json!({})),
        Plan::Shaped {
            endpoint: "pluginManager/listPlugins".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "plugins" }
        }
    );
    assert_eq!(
        plan("connectors/list", &json!({})),
        Plan::WatchFirst {
            endpoint: "mcpManager/watch".to_owned(),
            args: json!({}),
            shape: Shape::ConnectorList
        }
    );
    assert_eq!(
        plan("credentials/set", &json!({ "ref": "k", "value": "v" })),
        Plan::Unary {
            endpoint: "credentials/set".to_owned(),
            args: json!({ "ref": "k", "value": "v" })
        }
    );
    assert_eq!(
        plan(
            "market/search",
            &json!({ "url": "u", "text": "", "offset": 0, "limit": 10 })
        ),
        Plan::Unary {
            endpoint: "pluginMarket/search".to_owned(),
            args: json!({ "url": "u", "query": { "sort": { "kind": "index" }, "offset": 0, "limit": 10 } })
        }
    );
    assert_eq!(
        plan(
            "schedule/edit",
            &json!({ "id": "t1", "action": "delete", "expectedUpdatedAt": "2027-01-01" })
        ),
        Plan::Unary {
            endpoint: "schedule/edit".to_owned(),
            args: json!({ "request": { "id": "t1", "action": "delete", "expectedUpdatedAt": "2027-01-01" } })
        }
    );
    assert_eq!(
        plan("commands/list", &json!({ "sessionId": "s1" })),
        Plan::Shaped {
            endpoint: "commands/list".to_owned(),
            args: json!({ "agentId": "s1" }),
            shape: Shape::CommandList
        }
    );
    assert_eq!(
        plan("skills/list", &json!({ "cwd": "/tmp" })),
        Plan::Unsupported
    );
    assert_eq!(
        plan("skills/get", &json!({ "name": "review", "cwd": "/tmp" })),
        Plan::Unsupported
    );
    assert_eq!(
        plan("skills/list", &json!({ "sessionId": "s1" })),
        Plan::Unary {
            endpoint: "skills/list".to_owned(),
            args: json!({ "request": { "sessionId": "s1" } })
        }
    );
}

#[test]
fn maps_product_analytics_policy_and_report() {
    assert_eq!(
        plan("productAnalytics/enabled", &json!({})),
        Plan::Shaped {
            endpoint: "productAnalytics/enabled".to_owned(),
            args: json!({}),
            shape: Shape::Wrap { key: "enabled" }
        }
    );
    assert_eq!(
        plan(
            "productAnalytics/report",
            &json!({ "event": { "eventName": "desktop_app_launch", "attributes": {}, "timestamp": 1 } })
        ),
        Plan::Unary {
            endpoint: "productAnalytics/report".to_owned(),
            args: json!({ "event": { "eventName": "desktop_app_launch", "attributes": {}, "timestamp": 1 } })
        }
    );
}

#[test]
fn account_sign_in_echoes_origin_and_desktop_source() {
    let planned = plan_with_origin(
        "account/sign-in",
        &json!({ "locale": "en", "timezoneOffsetSeconds": -18000 }),
        "http://127.0.0.1:9",
    );
    let Plan::Unary { endpoint, args } = planned else {
        panic!("expected unary, got {planned:?}")
    };
    assert_eq!(endpoint, "account/startSignIn");
    assert_eq!(args["callbackOrigin"], "http://127.0.0.1:9");
    assert_eq!(args["loginSource"], "desktop");
    assert_eq!(args["client"]["timezoneOffsetSeconds"], -18000);
}

#[test]
fn apply_shape_reshape_cases() {
    assert_eq!(
        apply_shape(Shape::Wrap { key: "plugins" }, json!([1])),
        json!({ "plugins": [1] })
    );
    assert_eq!(
        apply_shape(Shape::Wrap { key: "plugins" }, json!({ "plugins": [] })),
        json!({ "plugins": [] })
    );
    assert_eq!(
        apply_shape(Shape::CommandList, json!([{ "name": "compact" }])),
        json!({ "commands": [{ "name": "compact" }] })
    );
    assert_eq!(
        apply_shape(Shape::PresetSelection, json!("base")),
        json!({ "agentPreset": "base" })
    );
    assert_eq!(
        apply_shape(Shape::AccountProfile, Value::Null),
        json!({ "status": "unavailable" })
    );
    assert_eq!(
        apply_shape(Shape::AccountProfile, json!({ "name": "Ada" })),
        json!({ "status": "ready", "value": { "name": "Ada" } })
    );
    assert_eq!(
        apply_shape(
            Shape::AccountBalance,
            json!({ "wallets": [{ "currency": "USD", "balance": "1" }] })
        ),
        json!({ "status": "ready", "value": [{ "currency": "USD", "balance": "1" }], "bonusWallets": [] })
    );
    assert_eq!(
        apply_shape(Shape::FeedbackValue, json!({ "items": [] })),
        json!({ "value": { "items": [] } })
    );
    assert_eq!(
        apply_shape(
            Shape::ConnectorList,
            json!([{ "name": "m", "configured": true, "status": "connected", "authorization": { "phase": "waiting-browser", "authorizationUrl": "http://x" } }])
        ),
        json!({ "connectors": [{ "name": "m", "configured": true, "state": "connected", "authorization": { "phase": "waiting-browser", "url": "http://x" } }] })
    );
    assert_eq!(
        apply_shape(
            Shape::PluginChange,
            json!({ "application": "applied", "target": "pkg" })
        ),
        json!({ "application": "applied", "target": "pkg", "bundle": "pkg" })
    );
    assert_eq!(
        apply_shape(
            Shape::ConnectorAuthorization,
            json!({ "id": "a1", "phase": "waiting-browser", "authorizationUrl": "http://x", "lastError": "boom" })
        ),
        json!({ "id": "a1", "phase": "waiting-browser", "url": "http://x", "error": "boom" })
    );
    assert_eq!(
        apply_shape(
            Shape::PresetComposition,
            json!([{ "id": "min", "isDefault": false, "rows": [{ "entryId": "e1", "moduleName": "mod", "enabled": true, "fiberState": 2 }] }])
        ),
        json!({ "presets": [{ "id": "min", "isDefault": false, "rows": [{ "entryId": "e1", "moduleName": "mod", "enabled": true, "fiberState": "ACTIVE" }] }] })
    );
    assert_eq!(
        apply_shape(
            Shape::SessionStatusList,
            json!({ "type": "baseline", "items": [{ "sessionId": "s1" }] })
        ),
        json!({ "items": [{ "sessionId": "s1" }] })
    );
    assert_eq!(
        plan("session/context-pressure", &json!({ "sessionId": "s1" })),
        Plan::Shaped {
            endpoint: "session/projections".to_owned(),
            args: json!({ "request": { "sessionId": "s1" } }),
            shape: Shape::ContextPressure
        }
    );
    assert_eq!(
        apply_shape(
            Shape::ContextPressure,
            json!({ "kind": "sequenced", "asOfSeq": 9, "values": { "contextPressure": { "pressureTokens": 125, "contextWindow": 64000 } } })
        ),
        json!({ "pressureTokens": 125, "contextWindow": 64000 })
    );
    assert_eq!(apply_shape(Shape::ContextPressure, Value::Null), json!({}));
}
#[test]
fn maps_plugin_inspect_wait_and_cancel_install() {
    assert_eq!(
        plan(
            "plugins/inspect",
            &json!({ "spec": "pkg-a", "registry": null })
        ),
        Plan::Shaped {
            endpoint: "pluginManager/inspect".to_owned(),
            args: json!({ "spec": "pkg-a", "options": { "registry": null } }),
            shape: Shape::Wrap { key: "inspection" }
        }
    );
    assert_eq!(
        plan(
            "plugins/install",
            &json!({ "spec": "pkg-a", "enabled": false, "requestId": "req-1", "approvedBuilds": ["esbuild"], "registry": "https://registry.test/", "saveExact": true })
        ),
        Plan::Shaped {
            endpoint: "pluginManager/installBundle".to_owned(),
            args: json!({ "spec": "pkg-a", "options": { "enabled": false, "requestId": "req-1", "approvedBuilds": ["esbuild"], "registry": "https://registry.test/", "saveExact": true } }),
            shape: Shape::PluginChange
        }
    );
    assert_eq!(
        plan("plugins/wait-install", &json!({ "requestId": "req-1" })),
        Plan::Shaped {
            endpoint: "pluginManager/waitForInstall".to_owned(),
            args: json!({ "requestId": "req-1" }),
            shape: Shape::PluginInstallWait
        }
    );
    assert_eq!(
        plan("plugins/cancel-install", &json!({ "requestId": "req-1" })),
        Plan::Unary {
            endpoint: "pluginManager/cancelInstall".to_owned(),
            args: json!({ "requestId": "req-1" })
        }
    );
    assert_eq!(
        apply_shape(Shape::PluginInstallWait, Value::Null),
        json!({ "result": null })
    );
    assert_eq!(
        apply_shape(
            Shape::PluginInstallWait,
            json!({ "application": "applied", "target": "pkg-a" })
        ),
        json!({ "result": { "application": "applied", "target": "pkg-a", "bundle": "pkg-a" } })
    );
}

#[test]
fn maps_cot_translation_limits_and_translate() {
    assert_eq!(
        plan("cotTranslation/limits", &json!({})),
        Plan::Unary {
            endpoint: "cotTranslation/limits".to_owned(),
            args: json!({})
        }
    );
    assert_eq!(
        plan(
            "cotTranslation/translate",
            &json!({ "request": { "text": "think hard", "targetLanguage": "es", "provider": "bing", "sessionId": "s1" } })
        ),
        Plan::Unary {
            endpoint: "cotTranslation/translate".to_owned(),
            args: json!({ "request": { "text": "think hard", "targetLanguage": "es", "provider": "bing", "sessionId": "s1" } })
        }
    );
    assert_eq!(
        plan(
            "cotTranslation/translate",
            &json!({ "text": "think hard", "targetLanguage": "es", "sourceLanguage": "en", "sessionId": "s1" })
        ),
        Plan::Unary {
            endpoint: "cotTranslation/translate".to_owned(),
            args: json!({ "request": { "text": "think hard", "targetLanguage": "es", "sourceLanguage": "en", "sessionId": "s1" } })
        }
    );
}

#[test]
fn maps_sidechat_fork() {
    assert_eq!(
        plan("sidechat/fork", &json!({ "sessionId": "s1" })),
        Plan::Unary {
            endpoint: "sidechat/fork".to_owned(),
            args: json!({ "request": { "sessionId": "s1" } })
        }
    );
}

#[test]
fn maps_environment_option_endpoints() {
    assert_eq!(
        plan("environmentOption/state", &json!({ "sessionId": "s1" })),
        Plan::Unary {
            endpoint: "environmentOption/state".to_owned(),
            args: json!({ "sessionId": "s1" })
        }
    );
    assert_eq!(
        plan(
            "environmentOption/listDirectories",
            &json!({ "handle": "ssh-box", "path": "/srv/app" })
        ),
        Plan::Unary {
            endpoint: "environmentOption/listDirectories".to_owned(),
            args: json!({ "handle": "ssh-box", "path": "/srv/app" })
        }
    );
    assert_eq!(
        plan(
            "environmentOption/setSelection",
            &json!({ "sessionId": "s1", "handle": "ssh-box", "cwd": "/srv/app" })
        ),
        Plan::Unary {
            endpoint: "environmentOption/setSelection".to_owned(),
            args: json!({ "sessionId": "s1", "handle": "ssh-box", "cwd": "/srv/app" })
        }
    );
    assert_eq!(
        plan(
            "environmentOption/clearSelection",
            &json!({ "sessionId": "s1" })
        ),
        Plan::Unary {
            endpoint: "environmentOption/clearSelection".to_owned(),
            args: json!({ "sessionId": "s1" })
        }
    );
}

#[test]
fn leaves_partial_namespace_methods_unsupported() {
    assert_eq!(
        plan("cotTranslation/unknown", &json!({})),
        Plan::Unsupported
    );
    assert_eq!(plan("sidechat/list", &json!({})), Plan::Unsupported);
    assert_eq!(
        plan("cot-translation/limits", &json!({})),
        Plan::Unsupported
    );
}

#[test]
fn maps_read_aloud_plan_and_configure() {
    assert_eq!(
        plan(
            "readAloud/plan",
            &json!({ "sessionId": "s1", "messageId": "m1" })
        ),
        Plan::Unary {
            endpoint: "readAloud/plan".to_owned(),
            args: json!({ "target": { "sessionId": "s1", "messageId": "m1" } })
        }
    );
    assert_eq!(
        plan("readAloud/configure", &json!({ "voice": "tide" })),
        Plan::Unary {
            endpoint: "readAloud/configure".to_owned(),
            args: json!({ "selection": { "voice": "tide" } })
        }
    );
}

#[test]
fn maps_claude_code_mods_watch_and_press() {
    assert_eq!(
        plan("claudeCodeMods/watchBand", &json!({ "agentId": "s1" })),
        Plan::Stream {
            endpoint: "claudeCodeMods/watchBand".to_owned(),
            args: json!({ "agentId": "s1" }),
            session_id: Some("s1".to_owned()),
        }
    );
    assert_eq!(
        plan(
            "claudeCodeMods/pressBand",
            &json!({ "sessionId": "s1", "generation": 7, "actionId": "a1" })
        ),
        Plan::Unary {
            endpoint: "claudeCodeMods/pressBand".to_owned(),
            args: json!({ "agentId": "s1", "generation": 7, "actionId": "a1" }),
        }
    );
    assert_eq!(
        plan("claudeCodeMods/unknown", &json!({})),
        Plan::Unsupported
    );
}

#[test]
fn maps_read_aloud_synthesize_and_sample_streams() {
    assert_eq!(
        plan(
            "readAloud/synthesize",
            &json!({
                "sessionId": "s1", "messageId": "m1", "seq": 42, "voice": "stella",
                "start": 120, "end": 300,
            })
        ),
        Plan::Stream {
            endpoint: "readAloud/synthesize".to_owned(),
            args: json!({
                "request": {
                    "sessionId": "s1", "messageId": "m1", "seq": 42, "voice": "stella",
                    "start": 120, "end": 300,
                }
            }),
            session_id: Some("s1".to_owned()),
        }
    );
    assert_eq!(
        plan(
            "readAloud/sample",
            &json!({ "voice": "tide", "language": "en" })
        ),
        Plan::Stream {
            endpoint: "readAloud/sample".to_owned(),
            args: json!({ "request": { "voice": "tide", "language": "en" } }),
            session_id: None,
        }
    );
    assert_eq!(plan("readAloud/unknown", &json!({})), Plan::Unsupported);
    assert_eq!(
        plan("readAloud/cancel", &json!({ "id": 7 })),
        Plan::Unsupported
    );
}

#[test]
fn maps_im_connector_watch_first_and_check() {
    assert_eq!(
        plan("imConnector/watch", &json!({})),
        Plan::WatchFirst {
            endpoint: "imConnector/watch".to_owned(),
            args: json!({}),
            shape: Shape::Passthrough
        }
    );
    assert_eq!(
        plan("imConnector/check", &json!({ "id": "bot-1" })),
        Plan::Unary {
            endpoint: "imConnector/check".to_owned(),
            args: json!({ "id": "bot-1" })
        }
    );
    assert!(matches!(
        plan("imConnector/provision", &json!({})),
        Plan::Stream { .. }
    ));
    assert_eq!(
        apply_shape(
            Shape::Passthrough,
            json!({ "platforms": ["lark"], "bots": [] })
        ),
        json!({ "platforms": ["lark"], "bots": [] })
    );
}

#[test]
fn maps_read_aloud_follow_watch_first() {
    match plan("readAloud/follow", &json!({})) {
        Plan::WatchFirst {
            endpoint,
            args,
            shape,
        } => {
            assert_eq!(endpoint, "readAloud/follow");
            assert_eq!(args, json!({}));
            assert_eq!(shape, Shape::Passthrough);
        }
        other => panic!("expected WatchFirst, got {other:?}"),
    }
}

#[test]
fn maps_deepseek_chat_import_limits_unary_empty_args() {
    assert_eq!(
        plan("deepseekChatImport/limits", &json!({})),
        Plan::Unary {
            endpoint: "deepseekChatImport/limits".to_owned(),
            args: json!({})
        }
    );
}
