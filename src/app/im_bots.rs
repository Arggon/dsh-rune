//! IM bots: `imConnector/watch` snapshot and per-bot `imConnector/check`
//! readiness, the credential write slice (create, update, setSecret,
//! removeBot), and the `imConnector/provision` QR/link stream (notice
//! frames, then the final `created` frame), folded into app state for
//! the Extensions Bots tab.
//!
//! The wire shapes mirror `client-ui-im-connector/src/types.ts`: a watch
//! item is `{platforms, bots}` and each bot carries `id, platform, label,
//! appId, enabled, options, access{chats,users,writable,dispatch?},
//! state{kind,...}`; readiness is a discriminated
//! `{kind: ready|incomplete|unknown}`. Parsing tolerates missing optional
//! fields and keeps unknown state kinds visible as `Unknown` rather than
//! dropping the row. A bot's secret never enters this state: the draft
//! holds it only while the dialog is open and is cleared on submit.

use std::collections::BTreeMap;

use rune::{TextEdit, Tx};
use serde_json::{Value, json};

use super::App;

mod builders;
mod provision;

pub(crate) use self::builders::{
    ImBotCreateFields, ImBotEditedFields, build_create_request, build_update_patch,
    dispatch_problem_message, im_bot_error_message, parse_id_list,
};
pub(crate) use self::provision::ImBotProvisionState;

/// Platform options of one bot, restricted to the scalar values the page
/// reads and writes (`ImBotOptions`).
pub(crate) type ImBotOptions = BTreeMap<String, ImBotOptionValue>;

/// One scalar platform option value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ImBotOptionValue {
    Text(String),
    Number(f64),
    Flag(bool),
}

impl ImBotOptionValue {
    fn to_json(&self) -> Value {
        match self {
            ImBotOptionValue::Text(text) => json!(text),
            ImBotOptionValue::Number(number) => json!(number),
            ImBotOptionValue::Flag(flag) => json!(flag),
        }
    }
}

/// Run state of one IM bot, as reported by the connector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImBotState {
    Stopped,
    Unavailable,
    Conflict,
    Starting,
    Running {
        status: String,
    },
    Failed {
        error: String,
    },
    /// A state kind this build does not know; kept visible, never dropped.
    Unknown {
        kind: String,
    },
}

/// The dispatcher session of a bot's messages (`ImBotDispatchView`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImBotDispatch {
    pub agent_preset: String,
    pub provider: String,
    pub model: String,
    pub cwd: String,
}

impl ImBotDispatch {
    fn trimmed(&self) -> ImBotDispatch {
        ImBotDispatch {
            agent_preset: self.agent_preset.trim().to_string(),
            provider: self.provider.trim().to_string(),
            model: self.model.trim().to_string(),
            cwd: self.cwd.trim().to_string(),
        }
    }

    fn is_empty(&self) -> bool {
        let trimmed = self.trimmed();
        trimmed.agent_preset.is_empty()
            && trimmed.provider.is_empty()
            && trimmed.model.is_empty()
            && trimmed.cwd.is_empty()
    }

    /// Why this draft cannot be saved, mirroring Web `dispatchProblem`:
    /// a partially filled dispatcher, or a relative working directory.
    pub(crate) fn problem(&self) -> Option<ImBotDispatchProblem> {
        if self.is_empty() {
            return None;
        }
        let trimmed = self.trimmed();
        if trimmed.agent_preset.is_empty()
            || trimmed.provider.is_empty()
            || trimmed.model.is_empty()
            || trimmed.cwd.is_empty()
        {
            return Some(ImBotDispatchProblem::Incomplete);
        }
        if is_absolute_path(&trimmed.cwd) {
            None
        } else {
            Some(ImBotDispatchProblem::RelativeCwd)
        }
    }

    fn to_view(&self) -> Value {
        let trimmed = self.trimmed();
        json!({
            "agentPreset": trimmed.agent_preset,
            "provider": trimmed.provider,
            "model": trimmed.model,
            "cwd": trimmed.cwd,
        })
    }
}

/// Why a dispatcher draft cannot be saved (Web `DispatchProblem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImBotDispatchProblem {
    Incomplete,
    RelativeCwd,
}

/// Whether a path is absolute on a POSIX or Windows Host (Web
/// `isAbsolutePath`): `/…`, `C:\…`, `C:/…`, or `\\…`.
pub(crate) fn is_absolute_path(path: &str) -> bool {
    if path.starts_with('/') || path.starts_with("\\\\") {
        return true;
    }
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

/// Which chats and senders a bot admits, and where its messages go
/// (`ImBotAccessView`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImBotAccess {
    pub chats: Vec<String>,
    pub users: Vec<String>,
    pub writable: bool,
    pub dispatch: Option<ImBotDispatch>,
}

impl Default for ImBotAccess {
    fn default() -> Self {
        ImBotAccess {
            chats: Vec::new(),
            users: Vec::new(),
            writable: true,
            dispatch: None,
        }
    }
}

impl ImBotAccess {
    fn to_view(&self) -> Value {
        let mut view = json!({
            "chats": self.chats,
            "users": self.users,
            "writable": self.writable,
        });
        if let Some(dispatch) = &self.dispatch {
            view["dispatch"] = dispatch.to_view();
        }
        view
    }
}

/// One stored bot as the Bots tab reads it (secret never leaves the Host).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ImBot {
    pub id: String,
    pub platform: String,
    pub label: String,
    pub app_id: String,
    pub enabled: bool,
    pub options: ImBotOptions,
    pub access: ImBotAccess,
    pub state: ImBotState,
}

/// One readiness issue reported by a platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ImBotIssue {
    pub code: String,
    pub message: String,
    pub items: Vec<String>,
    pub url: Option<String>,
}

/// Readiness of one bot's platform application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImBotReadiness {
    Ready,
    Incomplete { issues: Vec<ImBotIssue> },
    Unknown { error: String },
}

/// Bots-tab load state. `Unavailable` is the typed namespace-absent state:
/// the watch dispatch failed (bundle not mounted) and the tab shows the
/// unavailable notice instead of hanging.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ImBotsStatus {
    #[default]
    Idle,
    Loading,
    Ready,
    Unavailable,
}

/// IM bots state owned by the App.
#[derive(Clone, Debug, Default)]
pub(crate) struct ImBotsState {
    pub status: ImBotsStatus,
    pub platforms: Vec<String>,
    pub bots: Vec<ImBot>,
    pub watch_request: Option<u64>,
    pub check_requests: BTreeMap<u64, String>,
    pub readiness: BTreeMap<String, ImBotReadiness>,
    /// In-flight write request id and the pending follow-up, when any.
    pub write_request: Option<u64>,
    pub write_pending: Option<ImBotWritePending>,
    /// Two-step remove arm: the bot id the armed Remove button names.
    pub confirm_remove: Option<String>,
    /// Bot dialog draft, while the dialog is open.
    pub draft: ImBotDraft,
    /// In-flight provision stream state (create dialog only).
    pub provision: ImBotProvisionState,
}

/// What a successful write should do next in the draft flow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ImBotWritePending {
    /// A setSecret landed; send the queued update patch next.
    UpdateAfterSecret { id: String, patch: Value },
}

/// The bot dialog's editable fields (create mode or one stored bot).
///
/// The secret field is the only secret in Rune state, and only while the
/// dialog is open: submit clones it into the request and clears the
/// field before the request leaves, mirroring the credential editor's
/// write-only handling in `panels.rs`.
#[derive(Clone, Debug, Default)]
pub(crate) struct ImBotDraft {
    pub mode: ImBotDraftMode,
    pub platform: String,
    /// Typed platform entry used when no platform is registered yet.
    pub platform_edit: TextEdit,
    pub label: TextEdit,
    pub app_id: TextEdit,
    pub secret: TextEdit,
    pub enabled: bool,
    pub chats: TextEdit,
    pub users: TextEdit,
    pub writable: bool,
    /// Provision-only toggle (create mode): admit the person who
    /// completes the platform flow. Web default is true.
    pub admit_owner: bool,
    pub dispatch_preset: TextEdit,
    pub dispatch_provider: TextEdit,
    pub dispatch_model: TextEdit,
    pub dispatch_cwd: TextEdit,
    pub attempted: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum ImBotDraftMode {
    #[default]
    Create,
    Edit {
        id: String,
    },
}

fn text_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn parse_bot_state(value: &Value) -> ImBotState {
    match value.get("kind").and_then(Value::as_str) {
        Some("stopped") => ImBotState::Stopped,
        Some("unavailable") => ImBotState::Unavailable,
        Some("conflict") => ImBotState::Conflict,
        Some("starting") => ImBotState::Starting,
        Some("running") => ImBotState::Running {
            status: text_field(value, "status"),
        },
        Some("failed") => ImBotState::Failed {
            error: text_field(value, "error"),
        },
        Some(kind) => ImBotState::Unknown {
            kind: kind.to_string(),
        },
        None => ImBotState::Unknown {
            kind: String::new(),
        },
    }
}

fn parse_string_rows(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_im_options(value: &Value) -> ImBotOptions {
    let mut options = ImBotOptions::new();
    if let Some(rows) = value.as_object() {
        for (key, entry) in rows {
            let parsed = match entry {
                Value::String(text) => Some(ImBotOptionValue::Text(text.clone())),
                Value::Number(number) => number.as_f64().map(ImBotOptionValue::Number),
                Value::Bool(flag) => Some(ImBotOptionValue::Flag(*flag)),
                _ => None,
            };
            if let Some(parsed) = parsed {
                options.insert(key.clone(), parsed);
            }
        }
    }
    options
}

fn parse_im_access(value: &Value) -> ImBotAccess {
    let empty = serde_json::Map::new();
    let access = value.as_object().unwrap_or(&empty);
    let dispatch = access.get("dispatch").and_then(|row| {
        let trimmed = ImBotDispatch {
            agent_preset: text_field(row, "agentPreset"),
            provider: text_field(row, "provider"),
            model: text_field(row, "model"),
            cwd: text_field(row, "cwd"),
        }
        .trimmed();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    });
    ImBotAccess {
        chats: access
            .get("chats")
            .map(parse_string_rows)
            .unwrap_or_default(),
        users: access
            .get("users")
            .map(parse_string_rows)
            .unwrap_or_default(),
        writable: access
            .get("writable")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        dispatch,
    }
}

/// Parse one `ImBotView` from a watch snapshot or a create/update result.
pub(crate) fn parse_im_bot(value: &Value) -> Option<ImBot> {
    let id = value.get("id")?.as_str()?.to_string();
    let empty = Value::Object(Default::default());
    Some(ImBot {
        id,
        platform: text_field(value, "platform"),
        label: text_field(value, "label"),
        app_id: text_field(value, "appId"),
        enabled: value
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        options: value
            .get("options")
            .map(parse_im_options)
            .unwrap_or_default(),
        access: value.get("access").map(parse_im_access).unwrap_or_default(),
        state: parse_bot_state(value.get("state").unwrap_or(&empty)),
    })
}

/// Parse one `imConnector/watch` snapshot item. Rows without an `id` are
/// skipped; every other missing field falls back to empty/false.
pub(crate) fn parse_im_snapshot(value: &Value) -> (Vec<String>, Vec<ImBot>) {
    let platforms: Vec<String> = value
        .get("platforms")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let bots: Vec<ImBot> = value
        .get("bots")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(parse_im_bot).collect())
        .unwrap_or_default();
    (platforms, bots)
}

/// Parse one `imConnector/check` readiness result.
pub(crate) fn parse_im_readiness(value: &Value) -> ImBotReadiness {
    match value.get("kind").and_then(Value::as_str) {
        Some("ready") => ImBotReadiness::Ready,
        Some("incomplete") => ImBotReadiness::Incomplete {
            issues: value
                .get("issues")
                .and_then(Value::as_array)
                .map(|rows| {
                    rows.iter()
                        .map(|issue| ImBotIssue {
                            code: text_field(issue, "code"),
                            message: text_field(issue, "message"),
                            items: issue
                                .get("items")
                                .and_then(Value::as_array)
                                .map(|items| {
                                    items
                                        .iter()
                                        .filter_map(Value::as_str)
                                        .map(str::to_string)
                                        .collect()
                                })
                                .unwrap_or_default(),
                            url: issue
                                .get("url")
                                .and_then(Value::as_str)
                                .filter(|url| !url.is_empty())
                                .map(str::to_string),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        },
        _ => ImBotReadiness::Unknown {
            error: text_field(value, "error"),
        },
    }
}

impl App {
    /// Fetch the IM snapshot unless one is already in flight. A missing
    /// bridge or a not-ready runtime leaves the tab in its typed empty
    /// state; the failure fold is what lands `Unavailable`.
    pub(crate) fn request_im_bots(&mut self) {
        if self.im_bots.watch_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        if !self.phase.is_ready() {
            return;
        }
        self.im_bots.watch_request = Some(bridge.im_connector_watch());
        self.im_bots.status = ImBotsStatus::Loading;
    }

    /// Re-dispatch the watch (manual refresh = re-open the snapshot stream
    /// and take its first item).
    pub(crate) fn refresh_im_bots(&mut self) {
        self.im_bots.watch_request = None;
        self.im_bots.status = ImBotsStatus::Idle;
        self.request_im_bots();
    }

    /// Ask the platform whether one bot's application is ready.
    pub(crate) fn check_im_bot(&mut self, bot_id: &str, tx: &mut Tx) {
        if self.im_bots.check_requests.values().any(|id| id == bot_id) {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        };
        let request = bridge.im_connector_check(bot_id);
        self.im_bots
            .check_requests
            .insert(request, bot_id.to_string());
        tx.instant();
    }

    /// Open the create dialog with Web defaults: the first registered
    /// platform, enabled, writable, no dispatcher (messages ignored until
    /// one is set, per Web `DispatchFields`).
    pub(crate) fn open_im_bot_create(&mut self, tx: &mut Tx) {
        self.im_bots.provision = ImBotProvisionState::Idle;
        self.im_bots.draft = ImBotDraft {
            mode: ImBotDraftMode::Create,
            platform: self.im_bots.platforms.first().cloned().unwrap_or_default(),
            enabled: true,
            writable: true,
            admit_owner: true,
            ..Default::default()
        };
        self.overlay = crate::app::Overlay::ImBot;
        tx.focus("im-bot-label", true);
    }

    /// Open the edit dialog for one stored bot: fields prefill from its
    /// view and the secret stays blank ("leave blank to keep").
    pub(crate) fn open_im_bot_edit(&mut self, bot_id: &str, tx: &mut Tx) {
        let Some(bot) = self.im_bots.bots.iter().find(|bot| bot.id == bot_id) else {
            return;
        };
        let draft_from = |text: &str| TextEdit::new(text.to_string());
        let dispatch = bot.access.dispatch.clone().unwrap_or_default();
        self.im_bots.draft = ImBotDraft {
            mode: ImBotDraftMode::Edit { id: bot.id.clone() },
            platform: bot.platform.clone(),
            label: draft_from(&bot.label),
            app_id: draft_from(&bot.app_id),
            enabled: bot.enabled,
            chats: draft_from(&bot.access.chats.join("\n")),
            users: draft_from(&bot.access.users.join("\n")),
            writable: bot.access.writable,
            dispatch_preset: draft_from(&dispatch.agent_preset),
            dispatch_provider: draft_from(&dispatch.provider),
            dispatch_model: draft_from(&dispatch.model),
            dispatch_cwd: draft_from(&dispatch.cwd),
            ..Default::default()
        };
        self.overlay = crate::app::Overlay::ImBot;
        tx.focus("im-bot-label", true);
    }

    /// Validate the draft and dispatch the write (create, update, and —
    /// when the secret field is non-empty in edit mode — setSecret first,
    /// with the patch queued behind it). The draft secret is consumed
    /// into the request and cleared before the request leaves.
    pub(crate) fn submit_im_bot(&mut self, tx: &mut Tx) {
        if self.im_bots.write_request.is_some() {
            return;
        }
        self.im_bots.draft.attempted = true;
        self.im_bots.draft.error = None;
        let Some(bridge) = &self.bridge else {
            self.im_bots.draft.error = Some(crate::t!("notify.runtime_not_ready").to_string());
            return;
        };
        let draft = &self.im_bots.draft;
        let dispatch = self.draft_dispatch();
        if let Some(problem) = dispatch.problem() {
            self.im_bots.draft.error = Some(dispatch_problem_message(problem));
            return;
        }
        let secret = draft.secret.text.trim().to_string();
        match &draft.mode {
            ImBotDraftMode::Create => {
                let platform = if self.im_bots.platforms.is_empty() {
                    draft.platform_edit.text.trim()
                } else {
                    draft.platform.trim()
                };
                if platform.is_empty()
                    || draft.label.text.trim().is_empty()
                    || draft.app_id.text.trim().is_empty()
                    || secret.is_empty()
                {
                    self.im_bots.draft.error =
                        Some(crate::t!("extensions.bots.required_fields").to_string());
                    return;
                }
                let request = build_create_request(&ImBotCreateFields {
                    platform,
                    label: draft.label.text.trim(),
                    app_id: draft.app_id.text.trim(),
                    secret: &secret,
                    options: None,
                    enabled: Some(draft.enabled),
                    access: &self.draft_access(&dispatch),
                });
                self.im_bots.draft.secret.replace_text("");
                let id = bridge.im_connector_create(&request);
                self.im_bots.write_request = Some(id);
            }
            ImBotDraftMode::Edit { id } => {
                let bot = match self.im_bots.bots.iter().find(|bot| &bot.id == id) {
                    Some(bot) => bot.clone(),
                    None => return,
                };
                let patch = build_update_patch(&bot, &draft_fields_snapshot(self, &dispatch));
                if !secret.is_empty() {
                    let bot_id = id.clone();
                    let request = bridge.im_connector_set_secret(&bot_id, &secret);
                    self.im_bots.draft.secret.replace_text("");
                    self.im_bots.write_request = Some(request);
                    self.im_bots.write_pending =
                        Some(ImBotWritePending::UpdateAfterSecret { id: bot_id, patch });
                } else if patch.is_null() {
                    self.overlay = crate::app::Overlay::None;
                } else {
                    let request = bridge.im_connector_update(id, &patch);
                    self.im_bots.write_request = Some(request);
                }
            }
        }
        tx.instant();
    }

    /// Dispatch `imConnector/removeBot` for the armed bot (two-step arm
    /// on the card, mirroring the connector rows).
    pub(crate) fn remove_im_bot(&mut self, bot_id: &str, tx: &mut Tx) {
        if self.im_bots.write_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        };
        self.im_bots.confirm_remove = None;
        let request = bridge.im_connector_remove_bot(bot_id);
        self.im_bots.write_request = Some(request);
        tx.instant();
    }

    fn draft_dispatch(&self) -> ImBotDispatch {
        let draft = &self.im_bots.draft;
        ImBotDispatch {
            agent_preset: draft.dispatch_preset.text.clone(),
            provider: draft.dispatch_provider.text.clone(),
            model: draft.dispatch_model.text.clone(),
            cwd: draft.dispatch_cwd.text.clone(),
        }
    }

    fn draft_access(&self, dispatch: &ImBotDispatch) -> ImBotAccess {
        let draft = &self.im_bots.draft;
        ImBotAccess {
            chats: parse_id_list(&draft.chats.text),
            users: parse_id_list(&draft.users.text),
            writable: draft.writable,
            dispatch: if dispatch.is_empty() {
                None
            } else {
                Some(dispatch.trimmed())
            },
        }
    }

    /// Fold one `imConnector/*` response. Returns `Err(result)` untouched
    /// when the id belongs to neither the watch nor any check.
    pub(crate) fn fold_im_bots_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.im_bots.watch_request {
            self.im_bots.watch_request = None;
            match result {
                Ok(value) => {
                    let (platforms, bots) = parse_im_snapshot(&value);
                    self.im_bots.platforms = platforms;
                    self.im_bots.bots = bots;
                    self.im_bots.status = ImBotsStatus::Ready;
                }
                Err(_) => {
                    self.im_bots.status = ImBotsStatus::Unavailable;
                }
            }
            tx.instant();
            return Ok(());
        }
        if let Some(bot_id) = self.im_bots.check_requests.remove(&id) {
            let readiness = match result {
                Ok(value) => parse_im_readiness(&value),
                Err(error) => ImBotReadiness::Unknown {
                    error: error.to_string(),
                },
            };
            self.im_bots.readiness.insert(bot_id, readiness);
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.im_bots.write_request {
            self.im_bots.write_request = None;
            match result {
                Ok(value) => self.fold_im_bot_write_ok(value, tx),
                Err(error) => {
                    let pending = self.im_bots.write_pending.take();
                    if matches!(pending, Some(ImBotWritePending::UpdateAfterSecret { .. })) {
                        self.im_bots.draft.error = Some(im_bot_error_message(&error));
                    } else {
                        self.notify(im_bot_error_message(&error), tx);
                    }
                }
            }
            tx.instant();
            return Ok(());
        }
        if let ImBotProvisionState::Pending { id: pending_id, .. } = self.im_bots.provision
            && id == pending_id
        {
            self.fold_im_bot_provision_frame(result, tx);
            return Ok(());
        }
        Err(result)
    }

    fn fold_im_bot_write_ok(&mut self, value: Value, _tx: &mut Tx) {
        if let Some(ImBotWritePending::UpdateAfterSecret { id, patch }) =
            self.im_bots.write_pending.take()
        {
            if patch.is_null() {
                self.im_bots.draft.error = None;
                self.overlay = crate::app::Overlay::None;
                self.refresh_im_bots();
            } else if let Some(bridge) = &self.bridge {
                let request = bridge.im_connector_update(&id, &patch);
                self.im_bots.write_request = Some(request);
            }
            return;
        }
        if let Some(bot) = parse_im_bot(&value) {
            if let Some(existing) = self
                .im_bots
                .bots
                .iter_mut()
                .find(|existing| existing.id == bot.id)
            {
                *existing = bot.clone();
            } else {
                self.im_bots.bots.push(bot);
            }
        }
        self.im_bots.draft.error = None;
        self.overlay = crate::app::Overlay::None;
        self.refresh_im_bots();
    }
}

fn draft_fields_snapshot(app: &App, dispatch: &ImBotDispatch) -> ImBotEditedFields {
    ImBotEditedFields {
        label: app.im_bots.draft.label.text.trim().to_string(),
        enabled: app.im_bots.draft.enabled,
        access: app.draft_access(dispatch),
    }
}

#[cfg(test)]
mod tests;
