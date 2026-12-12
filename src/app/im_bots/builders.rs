//! Pure request builders and typed-error copy for the IM bot writes.

use serde_json::{Value, json};

use super::{ImBot, ImBotAccess, ImBotDispatchProblem, ImBotOptions};

/// One create submission's fields (`ImBotCreateRequest`).
pub(crate) struct ImBotCreateFields<'a> {
    pub platform: &'a str,
    pub label: &'a str,
    pub app_id: &'a str,
    pub secret: &'a str,
    pub options: Option<&'a ImBotOptions>,
    pub enabled: Option<bool>,
    pub access: &'a ImBotAccess,
}

/// Build the `imConnector/create` request object. `options` and
/// `enabled` ride along only when supplied (Web sends `enabled` only
/// when toggled; the Host defaults it to true).
pub(crate) fn build_create_request(fields: &ImBotCreateFields<'_>) -> Value {
    let mut request = json!({
        "platform": fields.platform,
        "label": fields.label,
        "appId": fields.app_id,
        "secret": fields.secret,
        "access": fields.access.to_view(),
    });
    if let Some(options) = fields.options {
        request["options"] = options_to_json(options);
    }
    if let Some(enabled) = fields.enabled {
        request["enabled"] = json!(enabled);
    }
    request
}

/// One provision submission's fields (`ImProvisionStart`): the Host
/// provisions the platform credentials itself, so no secret is sent.
pub(crate) struct ImBotProvisionFields<'a> {
    pub platform: &'a str,
    pub label: &'a str,
    pub options: Option<&'a ImBotOptions>,
    pub enabled: Option<bool>,
    pub access: &'a ImBotAccess,
    pub admit_owner: bool,
}

/// Build the `imConnector/provision` start request object. Like create,
/// `options` and `enabled` ride along only when supplied; `admitOwner`
/// is always sent (the Web dialog defaults it to true).
pub(crate) fn build_provision_request(fields: &ImBotProvisionFields<'_>) -> Value {
    let mut request = json!({
        "platform": fields.platform,
        "label": fields.label,
        "access": fields.access.to_view(),
        "admitOwner": fields.admit_owner,
    });
    if let Some(options) = fields.options {
        request["options"] = options_to_json(options);
    }
    if let Some(enabled) = fields.enabled {
        request["enabled"] = json!(enabled);
    }
    request
}

/// The editable snapshot of the draft compared against a stored bot.
pub(crate) struct ImBotEditedFields {
    pub label: String,
    pub enabled: bool,
    pub access: ImBotAccess,
}

/// Build the `imConnector/update` patch from the fields that changed
/// (`ImBotUpdateRequest`): label, enabled, and access when it differs;
/// `Value::Null` when nothing changed. Platform, appId, and options are
/// fixed at creation and never patched from this dialog.
pub(crate) fn build_update_patch(bot: &ImBot, edited: &ImBotEditedFields) -> Value {
    let mut patch = serde_json::Map::new();
    if edited.label != bot.label {
        patch.insert("label".to_string(), json!(edited.label));
    }
    if edited.enabled != bot.enabled {
        patch.insert("enabled".to_string(), json!(edited.enabled));
    }
    if edited.access != bot.access {
        patch.insert("access".to_string(), edited.access.to_view());
    }
    if patch.is_empty() {
        Value::Null
    } else {
        Value::Object(patch)
    }
}

fn options_to_json(options: &ImBotOptions) -> Value {
    let rows: serde_json::Map<String, Value> = options
        .iter()
        .map(|(key, value)| (key.clone(), value.to_json()))
        .collect();
    Value::Object(rows)
}

/// Split a comma/newline id list into trimmed, non-empty entries.
pub(crate) fn parse_id_list(text: &str) -> Vec<String> {
    text.split([',', '\n', '\r'])
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn dispatch_problem_message(problem: ImBotDispatchProblem) -> String {
    match problem {
        ImBotDispatchProblem::Incomplete => {
            crate::t!("extensions.bots.dispatch_incomplete").to_string()
        }
        ImBotDispatchProblem::RelativeCwd => {
            crate::t!("extensions.bots.dispatch_cwd_relative").to_string()
        }
    }
}

/// Localized line for a typed `imConnector/*` failure. The gateway error
/// carries `data.remoteCode`; unknown codes fall back to the wire message.
pub(crate) fn im_bot_error_message(error: &crate::runtime::RpcError) -> String {
    let code = error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .and_then(Value::as_str)
        .unwrap_or("");
    match code {
        "imConnector/configuration" => {
            crate::t!("extensions.bots.error_configuration", error = error.message)
        }
        "imConnector/conflict" => {
            crate::t!("extensions.bots.error_conflict", error = error.message)
        }
        "imConnector/not-found" => {
            crate::t!("extensions.bots.error_not_found", error = error.message)
        }
        "imConnector/unavailable" => {
            crate::t!("extensions.bots.error_unavailable", error = error.message)
        }
        "imConnector/provision-failed" => {
            crate::t!(
                "extensions.bots.error_provision_failed",
                error = error.message
            )
        }
        _ => error.message.clone(),
    }
}
