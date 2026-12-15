use rune::{TextEdit, Tx};

use super::types::*;

use super::App;

impl App {
    pub fn request_feedback(&mut self) {
        if self.feedback_list_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.feedback_list_request = Some(bridge.feedback_list(&self.session.id));
        }
    }

    pub fn request_skills(&mut self) {
        if self.skills_request.is_some() || self.skills.is_some() {
            return;
        }
        let cwd = if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        };
        if let Some(bridge) = &self.bridge {
            self.skills_request = Some(bridge.skills_list(&cwd));
        }
    }

    pub fn refresh_skills(&mut self) {
        self.skills = None;
        self.skills_request = None;
        self.request_skills();
    }

    pub fn rate_message(&mut self, message_id: &str, rating: &str, tx: &mut Tx) {
        if self.bridge.is_none() {
            self.notify(crate::t!("notify.feedback_needs_runtime"), tx);
            return;
        }
        let existing = self.feedback.get(message_id);
        if existing.is_some_and(|item| item.rating == rating) {
            let version = existing.unwrap().version.clone();
            if let Some(bridge) = &self.bridge {
                self.feedback_action_request =
                    Some(bridge.feedback_delete(&self.session.id, message_id, &version));
            }
            return;
        }
        self.feedback_target = Some((message_id.to_string(), rating.to_string()));
        self.feedback_note = TextEdit::new("");
        self.feedback_category = None;
        self.overlay = Overlay::Feedback {
            rating: rating.to_string(),
        };
        tx.focus("feedback-note", true);
    }

    pub fn submit_feedback(&mut self, details: bool) {
        let Some((message_id, rating)) = self.feedback_target.clone() else {
            return;
        };
        let note = if details {
            let note = self.feedback_note.text.trim().to_string();
            (!note.is_empty()).then_some(note)
        } else {
            None
        };
        let category = if details {
            self.feedback_category.clone()
        } else {
            None
        };
        let version = self
            .feedback
            .get(&message_id)
            .map(|item| item.version.clone());
        if let Some(bridge) = &self.bridge {
            self.feedback_action_request = Some(bridge.feedback_put(
                &self.session.id,
                &message_id,
                &rating,
                version.as_deref(),
                note.as_deref(),
                category.as_deref(),
            ));
        }
        self.overlay = Overlay::None;
    }
}
