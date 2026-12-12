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
    /// Remove the quote pill at `index`: delete its whole formatted
    /// span from the draft (Web `REMOVE_QUOTE_COMMAND` whole-node
    /// removal), drop the span, and shift later spans. A span that no
    /// longer matches the draft text leaves the text untouched.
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

    /// Validated quote spans of the live draft, in draft order. Spans
    /// whose formatted text no longer matches are silently dropped
    /// (the draft text is never rewritten here).
    pub fn live_draft_quotes(&self) -> Vec<crate::model::DraftQuote> {
        crate::model::valid_quotes(&self.draft.text, &self.draft_quotes)
    }

    /// Mirror the live spans into the persisted sidecar for the draft
    /// owner (or the open session when no draft is owned yet).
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
        // `adopt_unowned_preset_draft` overwrites `draft_seen`, so the
        // pre-adoption value must be captured first for span diffing.
        let seen_before_adopt = self.draft_seen.clone();
        if self.adopt_unowned_preset_draft(&key) {
            // Adopted draft: maintain spans across the adoption diff
            // (edits may have landed between registration and this
            // first sync), then persist beside the adopted text.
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

    /// Conservatively maintain live quote spans across one draft edit:
    /// shift spans after the differing span, drop spans the edit
    /// overlaps, then drop anything whose bytes no longer match. The
    /// differing span is the common prefix/suffix diff between the
    /// previously synced text and the current text — the single
    /// choke point every draft change flows through on each poll.
    /// Limitation: multi-caret edits and edits whose diff is ambiguous
    /// degrade to drops, never to corrupted spans.
    fn maintain_draft_quotes(&mut self, old: &str, new: &str) {
        if self.draft_quotes.is_empty() || old == new {
            return;
        }
        // The previous sync text may predate span registration (the
        // quote was inserted after it): diff from the text the spans
        // were last validated against instead, so registration itself
        // is never mistaken for an overlapping edit.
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
        // Common prefix (bytes), then common suffix of the remainders:
        // the differing span in `old` is `prefix..old_mid_end`, replaced
        // in `new` by `prefix..new.len() - suffix`. All bounds land on
        // char boundaries by construction.
        let prefix = old
            .char_indices()
            .zip(new.char_indices())
            .take_while(|((ob, oc), (nb, nc))| ob == nb && oc == nc)
            .map(|((ob, oc), _)| ob + oc.len_utf8())
            .last()
            .unwrap_or(0);
        // Trailing matched bytes, counted from the ends of both
        // remainders (char_indices on a subslice are relative to it).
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
