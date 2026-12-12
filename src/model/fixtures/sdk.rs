use super::*;

/// Sample live SDK plugin rows for the Plugins scene.
pub fn sdk_plugins() -> Vec<crate::host_state::SdkPlugin> {
    vec![
        crate::host_state::SdkPlugin {
            id: "include:agent".into(),
            module: "@deepseek-ai/dsh-agent".into(),
            enabled: true,
            phase: "active".into(),
            read_only: None,
            diagnostic: None,
        },
        crate::host_state::SdkPlugin {
            id: "include:plugin-manager".into(),
            module: "@deepseek-ai/dsh-plugin-manager".into(),
            enabled: true,
            phase: "active".into(),
            read_only: Some("management-required".into()),
            diagnostic: None,
        },
        crate::host_state::SdkPlugin {
            id: "include:office-kit".into(),
            module: "@deepseek-ai/dsh-office-kit".into(),
            enabled: false,
            phase: "none".into(),
            read_only: None,
            diagnostic: None,
        },
    ]
}

/// Sample live SDK connector rows for the Plugins scene.
pub fn sdk_connectors() -> Vec<crate::host_state::SdkConnector> {
    vec![
        crate::host_state::SdkConnector {
            name: "github".into(),
            configured: true,
            state: "connected".into(),
            detail: None,
            authorization: None,
            url: None,
        },
        crate::host_state::SdkConnector {
            name: "linear".into(),
            configured: true,
            state: "waiting-authorization".into(),
            detail: Some("no usable grant".into()),
            authorization: Some("waiting-browser".into()),
            url: Some("https://mcp.linear.app/authorize".into()),
        },
        crate::host_state::SdkConnector {
            name: "notes".into(),
            configured: true,
            state: "disabled".into(),
            detail: None,
            authorization: None,
            url: None,
        },
    ]
}

/// Sample live bundle rows for the Plugins scene.
pub fn sdk_bundles() -> Vec<crate::host_state::SdkBundle> {
    vec![
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-base".into(),
            enabled: true,
            installed: true,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("Core agent, session, and provider services".into()),
            removable: false,
            optional: false,
        },
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-sdk-app".into(),
            enabled: true,
            installed: true,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("SDK JSON-RPC app and server".into()),
            removable: false,
            optional: false,
        },
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-web".into(),
            enabled: false,
            installed: false,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("Browser host and web client".into()),
            removable: true,
            optional: true,
        },
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-headless".into(),
            enabled: true,
            installed: true,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("Headless host and client".into()),
            removable: true,
            optional: true,
        },
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-subagent-codex".into(),
            enabled: false,
            installed: false,
            version: None,
            description: Some("Codex subagent support".into()),
            removable: true,
            optional: true,
        },
    ]
}

/// Sample agent preset roster for the Models settings scene.
pub fn sdk_presets() -> Vec<crate::host_state::SdkPreset> {
    vec![
        crate::host_state::SdkPreset {
            id: "standard".into(),
            is_default: true,
            name: Some("Standard".into()),
            description: Some("General coding and research".into()),
            broken: None,
        },
        crate::host_state::SdkPreset {
            id: "ptc".into(),
            is_default: false,
            name: Some("Programmatic tool calling".into()),
            description: Some("Compose tools from JavaScript".into()),
            broken: None,
        },
        crate::host_state::SdkPreset {
            id: "minimal".into(),
            is_default: false,
            name: Some("Minimal".into()),
            description: Some("Smallest useful composition".into()),
            broken: None,
        },
    ]
}

/// Sample subagent model selection namespace for the Models settings scene.
pub fn subagent_namespace() -> crate::settings_form::SettingsNamespace {
    crate::settings_form::SettingsNamespace {
        ns: crate::settings_form::SUBAGENT_MODEL_SELECTION_NS.into(),
        revision: 3,
        value: json!({
            "enabled": true,
            "allowedModels": [{"provider": "deepseek-official", "model": "deepseek-v4-pro"}],
            "defaultModel": {"provider": "deepseek-official", "model": "deepseek-v4-pro"}
        }),
        base: json!({"enabled": true, "allowedModels": [{"provider": "deepseek-official", "model": "deepseek-v4-pro"}], "defaultModel": {"provider": "deepseek-official", "model": "deepseek-v4-pro"}}),
        user: None,
        secrets: vec![],
        schema: json!({}),
    }
}

/// Sample permission namespace for the permission dropdown scene.
pub fn permission_namespace() -> crate::settings_form::SettingsNamespace {
    let presets = json!({
        "read-only": {"sandbox": "read-only", "approval": "ask"},
        "workspace-write": {"sandbox": "workspace-write", "approval": "ask"},
        "danger-full-access": {"sandbox": "danger-full-access", "approval": "never"}
    });
    crate::settings_form::SettingsNamespace {
        ns: crate::settings_form::PERMISSION_NS.into(),
        revision: 5,
        value: json!({"defaultPreset": "workspace-write", "presets": presets}),
        base: json!({"defaultPreset": "read-only", "presets": presets}),
        user: Some(json!({"defaultPreset": "workspace-write"})),
        secrets: vec![],
        schema: json!({}),
    }
}
/// Sample preset document for the composition editor scene.
pub fn preset_document() -> crate::host_state::SdkPresetDocument {
    crate::host_state::SdkPresetDocument {
        agent_preset: "minimal".into(),
        content: "- id: persona\n  name: '@deepseek-ai/dsh-persona'\n  config:\n    prefix: You are a helpful software engineer assistant.\n- id: tool-fs\n  name: '@deepseek-ai/dsh-tool-fs'\n".into(),
        name: Some("Minimal".into()),
        description: Some("Smallest useful composition".into()),
    }
}

/// Sample preset composition rows for the composition editor scene.
pub fn preset_composition() -> Vec<crate::host_state::SdkPresetComposition> {
    vec![crate::host_state::SdkPresetComposition {
        id: "minimal".into(),
        name: Some("Minimal".into()),
        description: Some("Smallest useful composition".into()),
        is_default: false,
        broken: None,
        rows: vec![
            crate::host_state::presets::SdkPresetCompositionRow {
                entry_id: Some("persona".into()),
                module_name: "@deepseek-ai/dsh-persona".into(),
                enabled: crate::host_state::PresetRowEnabled::Enabled,
                condition: None,
                fiber_state: Some("ACTIVE".into()),
            },
            crate::host_state::presets::SdkPresetCompositionRow {
                entry_id: Some("tool-fs".into()),
                module_name: "@deepseek-ai/dsh-tool-fs".into(),
                enabled: crate::host_state::PresetRowEnabled::Conditional,
                condition: Some("process.platform === 'win32'".into()),
                fiber_state: None,
            },
        ],
    }]
}
fn general_row(
    ns: &str,
    value: serde_json::Value,
    user: serde_json::Value,
) -> crate::settings_form::SettingsNamespace {
    crate::settings_form::SettingsNamespace {
        ns: ns.into(),
        revision: 7,
        base: value.clone(),
        value,
        user: Some(user),
        secrets: vec![],
        schema: json!({}),
    }
}

/// Sample General-preference namespaces for the settings scene.
pub fn general_namespaces() -> Vec<crate::settings_form::SettingsNamespace> {
    vec![
        general_row(
            "ui-settings",
            json!({"enabled": true}),
            json!({"enabled": true}),
        ),
        general_row(
            "action-cards",
            json!({"enabled": true}),
            json!({"enabled": true}),
        ),
        general_row(
            "ui-chat",
            json!({"transcriptView": "detailed", "collapseTiming": "completion", "foldedReplies": "all", "performanceUsage": "compact", "linkOpening": "new-tab"}),
            json!({"performanceUsage": "compact", "linkOpening": "new-tab"}),
        ),
        general_row(
            "ui-conversation",
            json!({"busyEnter": "queue"}),
            json!({"busyEnter": "steer"}),
        ),
    ]
}

/// Sample settings namespaces for the configuration scene.
pub fn settings_namespaces() -> Vec<crate::settings_form::SettingsNamespace> {
    vec![
        crate::settings_form::SettingsNamespace {
            ns: "ui-settings".into(),
            revision: 4,
            value: json!({"mode": "one", "showLineNumbers": true}),
            base: json!({"mode": "two", "showLineNumbers": false}),
            user: Some(json!({"mode": "one", "showLineNumbers": true})),
            secrets: vec![crate::settings_form::SecretSlot {
                path: vec!["apiKey".into()],
                set: true,
            }],
            schema: json!({
                "uid": 1,
                "refs": {
                    "1": {
                        "type": "object",
                        "dict": {
                            "mode": {
                                "type": "union",
                                "list": [
                                    {"type": "const", "value": "one"},
                                    {"type": "const", "value": "two"}
                                ],
                                "meta": {"description": "Theme profile"}
                            },
                            "showLineNumbers": {
                                "type": "boolean",
                                "meta": {"description": "Show line numbers in code blocks"}
                            },
                            "apiKey": {
                                "type": "string",
                                "meta": {"role": "secret", "description": "Provider key"}
                            }
                        }
                    },
                    "9": {
                        "type": "string",
                        "meta": {"role": "credential-ref", "default": "DEEPSEEK_API_KEY"}
                    }
                }
            }),
        },
        crate::settings_form::SettingsNamespace {
            ns: "agent".into(),
            revision: 2,
            value: json!({"maxTurns": 12}),
            base: json!({"maxTurns": 8}),
            user: Some(json!({"maxTurns": 12})),
            secrets: vec![],
            schema: json!({
                "uid": 3,
                "refs": {
                    "3": {
                        "type": "object",
                        "dict": {
                            "maxTurns": {
                                "type": "number",
                                "meta": {"description": "Maximum agent turns"}
                            }
                        }
                    }
                }
            }),
        },
        crate::settings_form::SettingsNamespace {
            ns: "shell".into(),
            revision: 1,
            value: json!({"timeoutMs": 120000}),
            base: json!({"timeoutMs": 60000}),
            user: Some(json!({"timeoutMs": 120000})),
            secrets: vec![],
            schema: json!({
                "uid": 2,
                "refs": {
                    "2": {
                        "type": "object",
                        "dict": {
                            "timeoutMs": {
                                "type": "number",
                                "meta": {"description": "Command timeout in milliseconds"}
                            }
                        }
                    }
                }
            }),
        },
    ]
}
