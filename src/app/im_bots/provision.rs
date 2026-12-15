use rune::Tx;
use serde_json::Value;

use super::App;
use super::builders::{ImBotProvisionFields, build_provision_request};
use super::{ImBot, dispatch_problem_message, im_bot_error_message, parse_im_bot, text_field};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ImBotProvisionNotice {
    pub message: String,
    pub url: Option<String>,
    pub code: Option<String>,
}

impl ImBotProvisionNotice {
    pub(crate) fn openable_url(&self) -> Option<&str> {
        self.url.as_deref().filter(|url| {
            let lower = url.trim().to_ascii_lowercase();
            lower.starts_with("http://") || lower.starts_with("https://")
        })
    }
}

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

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ImBotProvisionFrame {
    Notice(ImBotProvisionNotice),
    Created(Box<ImBot>),
    Ignored,
}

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
