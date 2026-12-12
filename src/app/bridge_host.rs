//! Host and panel responses to runtime requests.

use super::App;

impl App {
    /// Fetch Host-shared session reading records when none is in flight.
    pub fn fetch_session_status(&mut self) {
        if self.session_status_request.is_none()
            && let Some(bridge) = &self.bridge
        {
            self.session_status_request = Some(bridge.session_status_list());
        }
    }

    /// Fetch the active session's Host context pressure when none is in flight.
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

    /// Push one local manual unread toggle to the Host reading records.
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

    /// Acknowledge the Host-known completed turns after opening a session.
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
