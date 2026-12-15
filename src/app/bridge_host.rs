use rune::Tx;
use serde_json::Value;

use super::App;

impl App {
    pub fn fetch_session_status(&mut self) {
        if self.session_status_request.is_none()
            && let Some(bridge) = &self.bridge
        {
            self.session_status_request = Some(bridge.session_status_list());
        }
    }

    pub fn fetch_context_pressure(&mut self) {
        if self.context_pressure_request.is_none()
            && !self.session.id.is_empty()
            && let Some(bridge) = &self.bridge
        {
            let session_id = self.session.id.clone();
            self.context_pressure_request =
                Some((bridge.session_context_pressure(&session_id), session_id));
        }
    }

    pub fn push_session_status_mark(&self, session_id: &str, marked_unread: bool) {
        let through_turn = self
            .host_completed_turns
            .get(session_id)
            .copied()
            .unwrap_or(0);
        let action = if marked_unread {
            serde_json::json!({ "type": "unread" })
        } else {
            serde_json::json!({ "type": "read", "throughTurn": through_turn })
        };
        if let Some(bridge) = &self.bridge {
            let _ = bridge.session_status_mark(session_id, &action);
        }
    }

    pub(super) fn fold_chat_import_responses(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        let result = match crate::app::actions::chat_import::fold_chat_import_limits_response(
            self, id, result, tx,
        ) {
            Ok(()) => return Ok(()),
            Err(unhandled) => unhandled,
        };
        crate::app::actions::chat_import::fold_chat_import_upload_response(self, id, result, tx)
    }

    pub fn push_session_status_ack(&self, session_id: &str) {
        let through_turn = self
            .host_completed_turns
            .get(session_id)
            .copied()
            .unwrap_or(0);
        let action = serde_json::json!({ "type": "acknowledge", "throughTurn": through_turn });
        if let Some(bridge) = &self.bridge {
            let _ = bridge.session_status_mark(session_id, &action);
        }
    }
}

#[cfg(test)]
mod tests;
