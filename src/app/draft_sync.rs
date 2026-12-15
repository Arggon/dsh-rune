use rune::{TextEdit, Tx};

use super::App;

impl App {
    pub(super) fn adopt_unowned_preset_draft(&mut self, key: &str) -> bool {
        if !self.draft_owner.is_empty() || key.is_empty() || self.draft.text.is_empty() {
            return false;
        }
        self.draft_owner = key.to_string();
        self.draft_seen = self.draft.text.clone();
        self.session_state
            .drafts
            .insert(key.to_string(), self.draft_seen.clone());
        self.session_state.save();
        true
    }
}

impl App {
    pub fn remove_draft_quote(&mut self, index: usize, tx: &mut Tx) {
        let Some(quote) = self.draft_quotes.get(index).cloned() else {
            return;
        };
        if quote.matches(&self.draft.text)
            && let (Some(start), Some(end)) = (
                crate::model::byte_at_unit(&self.draft.text, quote.offset),
                crate::model::byte_at_unit(&self.draft.text, quote.end()),
            )
        {
            let mut text = self.draft.text.clone();
            text.replace_range(start..end, "");
            self.draft = TextEdit::new(text);
        }
        self.draft_quotes.remove(index);
        let len = i64::from(quote.length);
        for later in self.draft_quotes.iter_mut().skip(index) {
            if later.offset >= quote.offset {
                later.offset = (i64::from(later.offset) - len).max(0) as u32;
            }
        }
        self.persist_draft_quotes();
        tx.focus("composer", true);
    }

    pub fn live_draft_quotes(&self) -> Vec<crate::model::DraftQuote> {
        crate::model::valid_quotes(&self.draft.text, &self.draft_quotes)
    }

    pub(super) fn persist_draft_quotes(&mut self) {
        let key = if self.draft_owner.is_empty() {
            self.session.id.clone()
        } else {
            self.draft_owner.clone()
        };
        if key.is_empty() {
            return;
        }
        if self.draft_quotes.is_empty() {
            self.session_state.draft_quotes.remove(&key);
        } else {
            self.session_state
                .draft_quotes
                .insert(key, self.draft_quotes.clone());
        }
        self.session_state.save();
    }

    pub(super) fn sync_draft(&mut self) -> bool {
        let key = self.session.id.clone();
        let seen_before_adopt = self.draft_seen.clone();
        if self.adopt_unowned_preset_draft(&key) {
            let text = self.draft.text.clone();
            self.maintain_draft_quotes(&seen_before_adopt, &text);
            self.persist_draft_quotes();
            return false;
        }
        let mut changed = false;
        if self.draft_owner != key {
            if !self.draft_owner.is_empty() && self.draft.text != self.draft_seen {
                self.persist_draft_quotes();
                if self.draft.text.is_empty() {
                    self.session_state.drafts.remove(&self.draft_owner);
                } else {
                    self.session_state
                        .drafts
                        .insert(self.draft_owner.clone(), self.draft.text.clone());
                }
                self.session_state.save();
            }
            self.draft_owner = key.clone();
            let restored = self
                .session_state
                .drafts
                .get(&key)
                .cloned()
                .unwrap_or_default();
            let spans = self
                .session_state
                .draft_quotes
                .get(&key)
                .cloned()
                .unwrap_or_default();
            self.draft_quotes = crate::model::valid_quotes(&restored, &spans);
            if self.draft.text != restored {
                self.draft = TextEdit::new(restored.clone());
                changed = true;
            }
            self.draft_seen = restored;
            return changed;
        }
        if self.draft.text != self.draft_seen {
            self.maintain_draft_quotes(&self.draft_seen.clone(), &self.draft.text.clone());
            self.draft_seen = self.draft.text.clone();
            if self.draft_seen.is_empty() {
                self.session_state.drafts.remove(&key);
                self.session_state.draft_quotes.remove(&key);
            } else {
                self.session_state
                    .drafts
                    .insert(key, self.draft_seen.clone());
                self.persist_draft_quotes();
            }
            self.session_state.save();
            changed = true;
        }
        changed
    }

    fn maintain_draft_quotes(&mut self, old: &str, new: &str) {
        if self.draft_quotes.is_empty() || old == new {
            return;
        }
        let spanned: Vec<&crate::model::DraftQuote> = self
            .draft_quotes
            .iter()
            .filter(|quote| quote.matches(old))
            .collect();
        if spanned.len() != self.draft_quotes.len() {
            self.draft_quotes = crate::model::valid_quotes(new, &self.draft_quotes);
            self.persist_draft_quotes();
            return;
        }
        let prefix = old
            .char_indices()
            .zip(new.char_indices())
            .take_while(|((ob, oc), (nb, nc))| ob == nb && oc == nc)
            .map(|((ob, oc), _)| ob + oc.len_utf8())
            .last()
            .unwrap_or(0);
        let mut suffix = 0usize;
        let mut old_tail = old[prefix..].char_indices().rev();
        let mut new_tail = new[prefix..].char_indices().rev();
        while let (Some((_, oc)), Some((_, nc))) = (old_tail.next(), new_tail.next()) {
            if oc != nc {
                break;
            }
            suffix += oc.len_utf8();
        }
        let old_mid_end = old.len() - suffix;
        let new_mid_end = new.len() - suffix;
        let units = |s: &str| s.encode_utf16().count() as u32;
        let edit_start = units(&old[..prefix]);
        let edit_end = units(&old[..old_mid_end]);
        let delta =
            units(&new[prefix..new_mid_end]) as i64 - units(&old[prefix..old_mid_end]) as i64;
        crate::model::shift_quotes(&mut self.draft_quotes, edit_start, edit_end, delta);
        self.draft_quotes = crate::model::valid_quotes(new, &self.draft_quotes);
        self.persist_draft_quotes();
    }
}
