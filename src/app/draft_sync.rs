use super::App;

impl App {
    pub(super) fn adopt_unowned_preset_draft(&mut self, key: &str) -> bool {
        if !self.draft_owner.is_empty() || key.is_empty() || self.draft.text.is_empty() {
            return false;
        }
        self.draft_owner = key.to_string();
        self.draft_seen = self.draft.text.clone();
        self.session_state.drafts.insert(key.to_string(), self.draft_seen.clone());
        self.session_state.save();
        true
    }
}
