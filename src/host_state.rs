//! Host-management records returned by the SDK `plugins/*` and `connectors/*` methods.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::runtime::{bool_or, opt_str, req_str, rows_req, str_or};

/// One live loader entry returned by `plugins/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPlugin {
    /// Loader entry identity used by `plugins/set-enabled`.
    pub id: String,
    /// Module specifier, matching the profile package name.
    pub module: String,
    /// Effective enablement.
    pub enabled: bool,
    /// Root fiber phase.
    pub phase: String,
    /// Why the entry cannot be patched, when reported.
    pub read_only: Option<String>,
    /// Startup diagnostic, when reported.
    pub diagnostic: Option<String>,
}

/// One managed MCP server returned by `connectors/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkConnector {
    /// Server key.
    pub name: String,
    /// Whether the entry still exists.
    pub configured: bool,
    /// Runtime connection state.
    pub state: String,
    /// Diagnostic detail, when reported.
    pub detail: Option<String>,
    /// Authorization phase, when an OAuth attempt exists.
    pub authorization: Option<String>,
    /// Authorization page, when waiting for the browser.
    pub url: Option<String>,
}

/// One bundle returned by `plugins/bundles`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkBundle {
    /// Package name.
    pub name: String,
    /// Whether the bundle's patch layer is selected.
    pub enabled: bool,
    /// Whether the profile declares the dependency.
    pub installed: bool,
    /// Manifest version, when reported.
    pub version: Option<String>,
    /// Package description, when reported.
    pub description: Option<String>,
    /// Whether removal is available.
    pub removable: bool,
    /// Whether the installation offers it as an optional bundle.
    pub optional: bool,
}

/// One agent preset returned by `presets/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPreset {
    /// Stable preset id.
    pub id: String,
    /// Whether a session naming no preset composes this one.
    pub is_default: bool,
    /// Published display name.
    pub name: Option<String>,
    /// One-sentence description.
    pub description: Option<String>,
    /// Why the preset cannot compose a session.
    pub broken: Option<String>,
}

pub(crate) mod jobs;
pub(crate) mod part2;
pub(crate) mod presets;
pub use self::jobs::{JobObservation, merge_jobs, parse_job_observe, parse_jobs_list};
pub use self::part2::{
    OfficialConnector, RecommendationDetails, SkillDetail, parse_official_catalog,
    parse_recommendation_details, parse_schedule_create, parse_skill_detail,
};
pub use self::presets::{
    PresetRowEnabled, SdkPresetComposition, SdkPresetDocument, parse_preset_composition,
    parse_preset_document,
};

/// Display label for one preset identity, falling back to the id itself.
pub fn preset_label(id: &str) -> String {
    match id {
        "standard" => "Standard",
        "ptc" => "Programmatic tool calling",
        "minimal" => "Minimal",
        "cordis" => "Cordis",
        _ => id,
    }
    .to_string()
}

/// One scheduled task returned by `schedule/catalog`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkScheduleTask {
    /// Durable task identity.
    pub id: String,
    /// Stored title.
    pub title: String,
    /// Instruction delivered on each occurrence.
    pub prompt: String,
    /// Delivery state.
    pub status: String,
    /// Timing kind.
    pub kind: String,
    /// Next occurrence as a canonical UTC instant.
    pub scheduled_at: Option<String>,
    /// Destination kind.
    pub target: Option<String>,
    /// Latest stored change.
    pub updated_at: Option<String>,
}

/// DeepSeek account status returned by `account/state`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountState {
    /// `signed-out` or `credential-stored`.
    pub status: String,
    /// Billing usage page.
    pub usage_url: String,
    /// Top-up page.
    pub top_up_url: String,
    /// Latest sign-in attempt phase, when one exists.
    pub attempt: Option<String>,
    /// Attempt identity for cancellation.
    pub attempt_id: Option<String>,
    /// Browser authorization page.
    pub attempt_url: Option<String>,
}

/// Account profile fields returned by `account/profile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountProfile {
    /// Display name.
    pub name: Option<String>,
    /// Masked contact.
    pub contact: Option<String>,
    /// Avatar URL.
    pub avatar: Option<String>,
}

/// Wallet balances returned by `account/balance`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountBalance {
    /// Recharge wallet labels.
    pub wallets: Vec<String>,
    /// Bonus wallet labels.
    pub bonus: Vec<String>,
}

/// One account notification action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountNotificationAction {
    /// Button label.
    pub label: String,
    /// `account` for the account route, `dismiss` to dismiss.
    pub target: String,
}

/// One unconsumed account notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountNotification {
    /// Stable notification id.
    pub id: String,
    /// Headline.
    pub title: String,
    /// Plain-text body.
    pub body: String,
    /// Server-provided actions.
    pub actions: Vec<AccountNotificationAction>,
}

/// One slash command returned by `commands/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInfo {
    /// Command name without the slash.
    pub name: String,
    /// Human-readable summary.
    pub description: String,
    /// Input hint, when the command takes free-form input.
    pub hint: Option<String>,
}

/// One message-feedback item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedbackItem {
    /// Message identity.
    pub message_id: String,
    /// `positive` or `negative`.
    pub rating: String,
    /// Compare-and-set token.
    pub version: String,
}

/// One available skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillInfo {
    /// Kebab-case identifier.
    pub name: String,
    /// Routing description.
    pub description: String,
    /// Extra routing guidance.
    pub when_to_use: Option<String>,
    /// Discovery source label.
    pub source: String,
    /// Owning provider.
    pub provider: String,
    /// Whether model-facing catalogs include it.
    pub model_invocable: bool,
    /// Whether user-facing catalogs include it.
    pub user_invocable: bool,
}

/// One credential reference's presence and write status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialStatus {
    /// Whether the reference currently resolves.
    pub configured: bool,
    /// Whether the provider can write it.
    pub writable: bool,
    /// Supplying layer, when configured.
    pub source: Option<String>,
    /// Provider-masked preview.
    pub masked: Option<String>,
}

/// Parse the `plugins/list` result.
pub fn parse_plugins(value: &Value) -> Result<Vec<SdkPlugin>, String> {
    let rows = rows_req(value, "plugins", "plugins/list returned no plugins array")?;
    let mut plugins = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = req_str(row, "id") else {
            continue;
        };
        let Some(module) = req_str(row, "moduleName") else {
            continue;
        };
        plugins.push(SdkPlugin {
            id,
            module,
            enabled: bool_or(row, "enabled", false),
            phase: str_or(row, "phase", "unknown").to_string(),
            read_only: opt_str(row, "readOnlyReason"),
            diagnostic: opt_str(row, "diagnostic"),
        });
    }
    Ok(plugins)
}

/// Parse the `connectors/list` result.
pub fn parse_connectors(value: &Value) -> Result<Vec<SdkConnector>, String> {
    let rows = rows_req(
        value,
        "connectors",
        "connectors/list returned no connectors array",
    )?;
    let mut connectors = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(name) = req_str(row, "name") else {
            continue;
        };
        let authorization = row.get("authorization");
        connectors.push(SdkConnector {
            name,
            configured: bool_or(row, "configured", true),
            state: str_or(row, "state", "unknown").to_string(),
            detail: opt_str(row, "detail"),
            authorization: authorization.and_then(|auth| opt_str(auth, "phase")),
            url: authorization.and_then(|auth| opt_str(auth, "url")),
        });
    }
    Ok(connectors)
}

/// Parse the `plugins/bundles` result.
pub fn parse_bundles(value: &Value) -> Result<Vec<SdkBundle>, String> {
    let rows = rows_req(
        value,
        "bundles",
        "plugins/bundles returned no bundles array",
    )?;
    let mut bundles = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(name) = req_str(row, "name") else {
            continue;
        };
        bundles.push(SdkBundle {
            name,
            enabled: bool_or(row, "enabled", false),
            installed: bool_or(row, "installed", false),
            version: opt_str(row, "version"),
            description: opt_str(row, "description"),
            removable: bool_or(row, "removable", false),
            optional: bool_or(row, "optional", false),
        });
    }
    Ok(bundles)
}

/// Parse the `presets/list` result.
pub fn parse_presets(value: &Value) -> Result<Vec<SdkPreset>, String> {
    let rows = rows_req(value, "presets", "presets/list returned no presets array")?;
    let mut presets = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = row.get("id").and_then(Value::as_str) else {
            continue;
        };
        presets.push(SdkPreset {
            id: id.to_string(),
            is_default: row
                .get("isDefault")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            name: row.get("name").and_then(Value::as_str).map(str::to_string),
            description: row
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string),
            broken: row
                .get("broken")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    Ok(presets)
}

/// Parse the `presets/select` or `presets/set-default` result: the committed preset id.
pub fn parse_preset_selection(value: &Value) -> Result<String, String> {
    req_str(value, "agentPreset")
        .ok_or_else(|| "preset selection returned no agentPreset".to_string())
}

/// Parse the `schedule/catalog` result.
pub fn parse_schedule(value: &Value) -> Result<Vec<SdkScheduleTask>, String> {
    let rows = rows_req(value, "tasks", "schedule/catalog returned no tasks array")?;
    let mut tasks = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = req_str(row, "id") else {
            continue;
        };
        tasks.push(SdkScheduleTask {
            id,
            title: str_or(row, "title", "").to_string(),
            prompt: str_or(row, "prompt", "").to_string(),
            status: str_or(row, "status", "ended").to_string(),
            kind: str_or(row, "kind", "unknown").to_string(),
            scheduled_at: opt_str(row, "scheduledAt"),
            target: opt_str(row, "target"),
            updated_at: opt_str(row, "updatedAt"),
        });
    }
    Ok(tasks)
}

/// Parse the `account/state` result.
pub fn parse_account_state(value: &Value) -> Option<AccountState> {
    let status = req_str(value, "status")?;
    let links = value.get("links")?;
    Some(AccountState {
        status,
        usage_url: req_str(links, "usageUrl")?,
        top_up_url: req_str(links, "topUpUrl")?,
        attempt: value
            .get("attempt")
            .and_then(|attempt| opt_str(attempt, "phase")),
        attempt_id: value
            .get("attempt")
            .and_then(|attempt| opt_str(attempt, "id")),
        attempt_url: value
            .get("attempt")
            .and_then(|attempt| opt_str(attempt, "authorizeUrl")),
    })
}

/// Parse the `account/profile` result.
pub fn parse_account_profile(value: &Value) -> Option<AccountProfile> {
    if value.get("status").and_then(Value::as_str) != Some("ready") {
        return None;
    }
    let value = value.get("value")?;
    Some(AccountProfile {
        name: opt_str(value, "name"),
        contact: opt_str(value, "contact"),
        avatar: opt_str(value, "avatarUrl"),
    })
}

/// Parse the `account/balance` result.
pub fn parse_account_balance(value: &Value) -> Option<AccountBalance> {
    fn wallets(value: Option<&Value>) -> Vec<String> {
        value
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        let currency = req_str(row, "currency")?;
                        let balance = req_str(row, "balance")?;
                        let amount = balance
                            .parse::<f64>()
                            .map(|amount| format!("{amount:.2}"))
                            .unwrap_or_else(|_| balance.to_string());
                        Some(format!("{currency} {amount}"))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    if value.get("status").and_then(Value::as_str) != Some("ready") {
        return None;
    }
    let wallets_value = value.get("value")?;
    Some(AccountBalance {
        wallets: wallets(Some(wallets_value)),
        bonus: wallets(value.get("bonusWallets")),
    })
}

/// Parse the `account/notifications` result.
pub fn parse_account_notifications(value: &Value) -> Vec<AccountNotification> {
    value
        .get("notifications")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    let id = req_str(row, "id")?;
                    let title = req_str(row, "title")?;
                    let body = str_or(row, "body", "");
                    let actions = row
                        .get("actions")
                        .and_then(Value::as_array)
                        .map(|rows| {
                            rows.iter()
                                .filter_map(|action| {
                                    Some(AccountNotificationAction {
                                        label: req_str(action, "label")?,
                                        target: action
                                            .get("target")
                                            .map(|target| {
                                                str_or(target, "type", "dismiss").to_string()
                                            })
                                            .unwrap_or_else(|| "dismiss".to_string()),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(AccountNotification {
                        id,
                        title,
                        body: body.to_string(),
                        actions,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse the `commands/list` result.
pub fn parse_commands(value: &Value) -> Vec<CommandInfo> {
    value
        .get("commands")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some(CommandInfo {
                        name: req_str(row, "name")?,
                        description: str_or(row, "description", "").to_string(),
                        hint: row.get("input").and_then(|input| opt_str(input, "hint")),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse a `feedback/list` result.
pub fn parse_feedback_list(value: &Value) -> Vec<FeedbackItem> {
    value
        .get("value")
        .and_then(|value| value.get("items"))
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(parse_feedback_item).collect())
        .unwrap_or_default()
}

/// Parse a `feedback/put` result.
pub fn parse_feedback_item(value: &Value) -> Option<FeedbackItem> {
    let item = value.get("value").unwrap_or(value);
    Some(FeedbackItem {
        message_id: req_str(item, "messageId")?,
        rating: req_str(item, "rating")?,
        version: req_str(item, "version")?,
    })
}

/// Parse the `skills/list` result.
pub fn parse_skills(value: &Value) -> Vec<SkillInfo> {
    value
        .get("skills")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some(SkillInfo {
                        name: req_str(row, "name")?,
                        description: str_or(row, "description", "").to_string(),
                        when_to_use: opt_str(row, "whenToUse"),
                        source: str_or(row, "source", "unknown").to_string(),
                        provider: str_or(row, "provider", "").to_string(),
                        model_invocable: bool_or(row, "modelInvocable", false),
                        user_invocable: bool_or(row, "userInvocable", false),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Parse a `credentials/describe` result.
pub fn parse_credentials(value: &Value) -> BTreeMap<String, CredentialStatus> {
    value
        .get("credentials")
        .and_then(Value::as_object)
        .map(|rows| {
            rows.iter()
                .map(|(reference, row)| {
                    (
                        reference.clone(),
                        CredentialStatus {
                            configured: bool_or(row, "configured", false),
                            writable: bool_or(row, "writable", false),
                            source: opt_str(row, "source"),
                            masked: opt_str(row, "masked"),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_plugin_rows() {
        let value = json!({"plugins": [
            {"id": "include:core", "moduleName": "@deepseek-ai/dsh-agent", "enabled": true, "phase": "active"},
            {"id": "x", "moduleName": "@deepseek-ai/x", "enabled": false, "phase": "failed",
             "readOnlyReason": "unaddressable", "diagnostic": "boom"}
        ]});
        let plugins = parse_plugins(&value).unwrap();
        assert_eq!(plugins.len(), 2);
        assert_eq!(plugins[0].phase, "active");
        assert_eq!(plugins[1].read_only.as_deref(), Some("unaddressable"));
        assert_eq!(plugins[1].diagnostic.as_deref(), Some("boom"));
    }

    #[test]
    fn parses_connector_authorization() {
        let value = json!({"connectors": [
            {"name": "github", "configured": true, "state": "connected"},
            {"name": "linear", "configured": true, "state": "waiting-authorization",
             "detail": "no grant", "authorization": {"phase": "waiting-browser", "url": "https://example.test/auth"}}
        ]});
        let connectors = parse_connectors(&value).unwrap();
        assert_eq!(connectors[0].state, "connected");
        assert_eq!(
            connectors[1].authorization.as_deref(),
            Some("waiting-browser")
        );
        assert_eq!(
            connectors[1].url.as_deref(),
            Some("https://example.test/auth")
        );
    }

    #[test]
    fn rejects_missing_arrays() {
        assert!(parse_plugins(&json!({})).is_err());
        assert!(parse_connectors(&json!({})).is_err());
        assert!(parse_bundles(&json!({})).is_err());
        assert!(parse_presets(&json!({})).is_err());
        assert!(parse_preset_selection(&json!({})).is_err());
        assert_eq!(preset_label("standard"), "Standard");
        assert_eq!(preset_label("custom-x"), "custom-x");
    }

    #[test]
    fn parses_bundle_rows() {
        let value = json!({"bundles": [
            {"name": "@deepseek-ai/dsh-web", "enabled": true, "installed": true,
             "version": "0.2.3", "description": "Web bundle", "removable": true, "optional": false},
            {"name": "@deepseek-ai/dsh-optional", "enabled": false, "installed": false,
             "removable": true, "optional": true}
        ]});
        let bundles = parse_bundles(&value).unwrap();
        assert_eq!(bundles.len(), 2);
        assert_eq!(bundles[0].version.as_deref(), Some("0.2.3"));
        assert!(bundles[1].optional);
        assert!(!bundles[1].installed);
    }

    #[test]
    fn parses_preset_rows() {
        let value = json!({"presets": [
            {"id": "standard", "isDefault": true, "name": "Standard"},
            {"id": "broken", "isDefault": false, "broken": "missing plugin"}
        ]});
        let presets = parse_presets(&value).unwrap();
        assert_eq!(presets.len(), 2);
        assert!(presets[0].is_default);
        assert_eq!(presets[1].broken.as_deref(), Some("missing plugin"));
    }

    #[test]
    fn parses_schedule_rows() {
        let value = json!({"tasks": [
            {"id": "t1", "title": "Daily", "prompt": "summarize", "status": "active",
             "kind": "daily", "scheduledAt": "2026-01-01T09:00:00Z", "target": "session",
             "updatedAt": "2025-12-31T00:00:00Z"},
            {"id": "t2", "title": "Old", "prompt": "x", "status": "ended", "kind": "at"}
        ]});
        let tasks = parse_schedule(&value).unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].target.as_deref(), Some("session"));
        assert_eq!(tasks[0].updated_at.as_deref(), Some("2025-12-31T00:00:00Z"));
        assert_eq!(tasks[1].status, "ended");
    }

    #[test]
    fn parses_account_wire_projection() {
        let state = json!({"status": "credential-stored",
            "links": {"usageUrl": "https://x/usage", "topUpUrl": "https://x/top"},
            "attempt": {"id": "a1", "phase": "waiting-browser"}});
        let state = parse_account_state(&state).unwrap();
        assert_eq!(state.status, "credential-stored");
        assert_eq!(state.attempt.as_deref(), Some("waiting-browser"));

        let profile =
            json!({"status": "ready", "value": {"id": null, "name": "Ada", "contact": "a***"}});
        let profile = parse_account_profile(&profile).unwrap();
        assert_eq!(profile.name.as_deref(), Some("Ada"));
        assert!(parse_account_profile(&json!({"status": "failed"})).is_none());

        let balance = json!({"status": "ready",
            "value": [{"currency": "USD", "balance": "1.20"}],
            "bonusWallets": [{"currency": "USD", "balance": "0.30"}]});
        let balance = parse_account_balance(&balance).unwrap();
        assert_eq!(balance.wallets, ["USD 1.20"]);
        assert_eq!(balance.bonus, ["USD 0.30"]);
    }

    #[test]
    fn parses_command_inventory() {
        let value = json!({"commands": [
            {"name": "compact", "description": "Compact context", "input": {"hint": "[instructions]"}},
            {"name": "goal", "description": "Set a goal"}
        ]});
        let commands = parse_commands(&value);
        assert_eq!(commands.len(), 2);
        assert_eq!(commands[0].hint.as_deref(), Some("[instructions]"));
        assert!(commands[1].hint.is_none());
    }
}
