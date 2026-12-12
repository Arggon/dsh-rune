//! Provision stream types, frame parsing (`ImProvisionFrame`: notice
//! frames replace earlier ones; the final frame is `created`), and the
//! App start/cancel/fold methods for the create dialog.

use rune::Tx;
use serde_json::Value;

use super::App;
use super::builders::{ImBotProvisionFields, build_provision_request};
use super::{ImBot, dispatch_problem_message, im_bot_error_message, parse_im_bot, text_field};

/// One `notice` frame of a provision stream.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImBotProvisionNotice {
    pub message: String,
    pub url: Option<String>,
    pub code: Option<String>,
}

impl ImBotProvisionNotice {
    /// Whether the notice carries a page the client may offer to open:
    /// http/https only (mirrors the Host `isOpenablePage` refusal loosely;
    /// the Host already aborts unsafe pages host-side).
    pub(crate) fn openable_url(&self) -> Option<&str> {
        self.url.as_deref().filter(|url| {
            let lower = url.trim().to_ascii_lowercase();
            lower.starts_with("http://") || lower.starts_with("https://")
        })
    }
}

/// Provision stream fold state. `Pending` holds the Bridge request id
/// (the cancel target) and the latest notice; `Done`/`Failed` carry the
/// created bot id / typed error copy for the dialog's success line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum ImBotProvisionState {
    #[default]
    Idle,
    Pending {
        id: u64,
        notice: Option<ImBotProvisionNotice>,
    },
    Done {
        bot_id: String,
    },
    Failed {
        error: String,
    },
}

/// One parsed provision frame, in stream arrival order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ImBotProvisionFrame {
    Notice(ImBotProvisionNotice),
    Created(Box<ImBot>),
    /// Unknown kind, tolerated and ignored (never wedges the run).
    Ignored,
}

/// Parse one provision stream frame. A `created` frame without a bot id
/// reads as `Ignored`: the stream then ends without a creation, which
/// the fold reports as a typed failure.
pub(crate) fn parse_provision_frame(value: &Value) -> ImBotProvisionFrame {
    match value.get("kind").and_then(Value::as_str) {
        Some("notice") => ImBotProvisionFrame::Notice(ImBotProvisionNotice {
            message: text_field(value, "message"),
            url: value
                .get("url")
                .and_then(Value::as_str)
                .filter(|url| !url.is_empty())
                .map(str::to_string),
            code: value
                .get("code")
                .and_then(Value::as_str)
                .filter(|code| !code.is_empty())
                .map(str::to_string),
        }),
        Some("created") => match value.get("bot").and_then(parse_im_bot) {
            Some(bot) => ImBotProvisionFrame::Created(Box::new(bot)),
            None => ImBotProvisionFrame::Ignored,
        },
        _ => ImBotProvisionFrame::Ignored,
    }
}

impl App {
    /// Start the provision stream from the create draft (platform, label,
    /// access, admitOwner; the Host provisions the credentials itself, so
    /// no secret field is sent). Frames fold in `fold_im_bots_response`.
    pub(crate) fn start_im_bot_provision(&mut self, tx: &mut Tx) {
        if !matches!(self.im_bots.provision, ImBotProvisionState::Idle) {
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
        let platform = if self.im_bots.platforms.is_empty() {
            draft.platform_edit.text.trim()
        } else {
            draft.platform.trim()
        };
        if platform.is_empty() || draft.label.text.trim().is_empty() {
            self.im_bots.draft.error =
                Some(crate::t!("extensions.bots.provision_required_fields").to_string());
            return;
        }
        let request = build_provision_request(&ImBotProvisionFields {
            platform,
            label: draft.label.text.trim(),
            options: None,
            enabled: Some(draft.enabled),
            access: &self.draft_access(&dispatch),
            admit_owner: draft.admit_owner,
        });
        let id = bridge.im_connector_provision(&request);
        self.im_bots.provision = ImBotProvisionState::Pending { id, notice: None };
        tx.instant();
    }

    /// Cancel the in-flight provision stream (generic stream cancel by
    /// Bridge id) and return the state to Idle. Frames already in flight
    /// are dropped by the id check in the fold.
    pub(crate) fn cancel_im_bot_provision(&mut self, tx: &mut Tx) {
        let pending = std::mem::take(&mut self.im_bots.provision);
        if let ImBotProvisionState::Pending { id, .. } = pending
            && let Some(bridge) = &self.bridge
        {
            bridge.read_aloud_cancel(id);
        }
        self.im_bots.provision = ImBotProvisionState::Idle;
        tx.instant();
    }

    /// Fold one provision stream outcome: notice frames replace the
    /// current notice, the `created` frame ends the run (dialog closes,
    /// watch refreshes — single source), stream end without `created`
    /// and typed errors land the Failed state (the Host aborts the run
    /// on any refusal; a cancel already cleared the pending id).
    pub(crate) fn fold_im_bot_provision_frame(
        &mut self,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) {
        match result {
            Ok(value) => {
                if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                    self.im_bots.provision = ImBotProvisionState::Failed {
                        error: crate::t!("extensions.bots.provision_ended").to_string(),
                    };
                    tx.instant();
                    return;
                }
                match parse_provision_frame(&value) {
                    ImBotProvisionFrame::Notice(notice) => {
                        if let ImBotProvisionState::Pending { notice: slot, .. } =
                            &mut self.im_bots.provision
                        {
                            *slot = Some(notice);
                        }
                    }
                    ImBotProvisionFrame::Created(bot) => {
                        self.im_bots.provision = ImBotProvisionState::Done { bot_id: bot.id };
                        self.overlay = crate::app::Overlay::None;
                        self.refresh_im_bots();
                    }
                    ImBotProvisionFrame::Ignored => {}
                }
            }
            Err(error) => {
                self.im_bots.provision = ImBotProvisionState::Failed {
                    error: im_bot_error_message(&error),
                };
            }
        }
        tx.instant();
    }
}
