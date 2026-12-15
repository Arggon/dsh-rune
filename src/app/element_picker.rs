use rune::{TextEdit, Tx};

use super::App;

#[derive(Clone, Debug, PartialEq)]
pub struct HoverTarget {
    pub rect: [f32; 4],
    pub caption: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingPick {
    pub note: String,
    pub short: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElementPickerState {
    pub active: bool,
    pub hover: Option<HoverTarget>,
    pub pending: Option<PendingPick>,
    pub comment: TextEdit,
}

impl ElementPickerState {
    pub fn comment_edit(&mut self) -> &mut TextEdit {
        &mut self.comment
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementFacts {
    pub path: String,
    pub key: Option<String>,
    pub role: String,
    pub label: Option<String>,
    pub text: Option<String>,
    pub parent: Option<usize>,
    pub rect: [f32; 4],
}

impl ElementFacts {
    fn from_info(info: &rune::ElementInfo) -> Self {
        Self {
            path: info.path.clone(),
            key: info.key.clone(),
            role: info.role.to_string(),
            label: info.label.clone(),
            text: info.text.clone(),
            parent: info.parent,
            rect: info.rect,
        }
    }

    fn meaningful(&self) -> bool {
        self.key.is_some()
            || non_empty(self.label.as_deref())
            || non_empty(self.text.as_deref())
            || matches!(self.role.as_str(), "button" | "tab" | "heading")
    }
}

fn non_empty(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.trim().is_empty())
}

fn single_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn redact_secrets(value: &str) -> String {
    crate::secret_mask::mask_segments(value)
        .into_iter()
        .map(|segment| match segment {
            crate::secret_mask::MaskSegment::Plain(text) => text,
            crate::secret_mask::MaskSegment::Secret { masked, .. } => masked,
        })
        .collect()
}

fn resolve_picked(
    picked_path: &str,
    picked_key: Option<&str>,
    facts: &[ElementFacts],
) -> Option<ElementFacts> {
    let picked = facts
        .iter()
        .position(|fact| fact.path == picked_path)
        .or_else(|| {
            picked_key.and_then(|key| {
                facts
                    .iter()
                    .position(|fact| fact.key.as_deref() == Some(key))
            })
        })?;
    for index in std::iter::successors(Some(picked), |&index| {
        facts.get(index).and_then(|fact| fact.parent)
    }) {
        let Some(fact) = facts.get(index) else { break };
        if fact.meaningful() {
            return Some(fact.clone());
        }
    }
    facts.get(picked).cloned()
}

fn summary_for(target: &ElementFacts) -> Option<String> {
    let mut tail = target
        .label
        .as_deref()
        .map(single_line)
        .filter(|line| !line.is_empty())
        .into_iter()
        .collect::<Vec<_>>();
    if let Some(text) = target
        .text
        .as_deref()
        .map(single_line)
        .filter(|line| !line.is_empty())
        && !tail.contains(&text)
    {
        tail.push(text);
    }
    let tail = tail.join(" ");
    (!tail.is_empty()).then_some(tail)
}

fn build_reference(target: &ElementFacts) -> (String, String) {
    let mut head = format!("[element {}", target.path);
    if let Some(key) = &target.key {
        head.push('#');
        head.push_str(key);
    }
    if !target.role.is_empty() {
        head.push_str(" role=");
        head.push_str(&target.role);
    }
    head.push(']');
    let tail = summary_for(target).unwrap_or_default();
    let payload = if tail.is_empty() {
        head
    } else {
        format!("{head} {tail}")
    };
    let payload = redact_secrets(&payload);
    (payload, short_for(target))
}

fn short_for(target: &ElementFacts) -> String {
    let words = summary_for(target);
    let short = match words {
        Some(words) if !words.trim().is_empty() => words,
        _ => match target.key.as_deref().filter(|key| !key.trim().is_empty()) {
            Some(key) => key.to_string(),
            None => target
                .path
                .rsplit('/')
                .next()
                .filter(|segment| !segment.is_empty())
                .unwrap_or(target.path.as_str())
                .to_string(),
        },
    };
    redact_secrets(&single_line(&short))
}

fn resolve_hover_target(
    picked_path: &str,
    picked_key: Option<&str>,
    facts: &[ElementFacts],
) -> Option<HoverTarget> {
    let target = resolve_picked(picked_path, picked_key, facts)?;
    let caption = redact_secrets(&summary_for(&target).unwrap_or_default());
    Some(HoverTarget {
        rect: target.rect,
        caption,
    })
}

impl App {
    pub fn toggle_element_picker(&mut self) {
        self.element_picker.active = !self.element_picker.active;
        self.element_picker.hover = None;
    }

    pub fn update_picker_hover(
        &mut self,
        picked: Option<rune::Picked>,
        elements: &[rune::ElementInfo],
    ) -> bool {
        if !self.element_picker.active {
            return false;
        }
        let Some(picked) = picked else {
            return self.clear_picker_hover();
        };
        if picked.key() == Some("element-picker-toggle") {
            return self.clear_picker_hover();
        }
        let facts: Vec<ElementFacts> = elements.iter().map(ElementFacts::from_info).collect();
        self.set_picker_hover(picked.path(), picked.key(), &facts)
    }

    pub(crate) fn set_picker_hover(
        &mut self,
        picked_path: &str,
        picked_key: Option<&str>,
        facts: &[ElementFacts],
    ) -> bool {
        if !self.element_picker.active {
            return false;
        }
        let resolved = resolve_hover_target(picked_path, picked_key, facts);
        if resolved == self.element_picker.hover {
            return false;
        }
        self.element_picker.hover = resolved;
        true
    }

    pub fn clear_picker_hover(&mut self) -> bool {
        self.element_picker.hover.take().is_some()
    }

    pub fn begin_picker_comment(
        &mut self,
        picked: Option<rune::Picked>,
        elements: &[rune::ElementInfo],
        tx: &mut Tx,
    ) {
        self.element_picker.active = false;
        self.element_picker.hover = None;
        let Some(picked) = picked else { return };
        if picked.key() == Some("element-picker-toggle") {
            return;
        }
        let facts: Vec<ElementFacts> = elements.iter().map(ElementFacts::from_info).collect();
        self.begin_element_comment(picked.path(), picked.key().map(str::to_owned), &facts, tx);
    }

    pub(crate) fn begin_element_comment(
        &mut self,
        picked_path: &str,
        picked_key: Option<String>,
        facts: &[ElementFacts],
        tx: &mut Tx,
    ) {
        if picked_key.as_deref() == Some("element-picker-toggle") {
            return;
        }
        let Some(target) = resolve_picked(picked_path, picked_key.as_deref(), facts) else {
            return;
        };
        let (note, short) = build_reference(&target);
        self.element_picker.pending = Some(PendingPick { note, short });
        self.element_picker.comment = TextEdit::new("");
        tx.focus("element-picker-comment", true);
    }

    pub fn element_picker_comment_open(&self) -> bool {
        self.element_picker.pending.is_some()
    }

    pub fn picker_pending_short(&self) -> Option<&str> {
        self.element_picker
            .pending
            .as_ref()
            .map(|pending| pending.short.as_str())
    }

    pub fn confirm_element_comment(&mut self, tx: &mut Tx) -> bool {
        let Some(pending) = self.element_picker.pending.take() else {
            return false;
        };
        let comment = redact_secrets(&single_line(&self.element_picker.comment.text));
        self.element_picker.comment = TextEdit::new("");
        let summary = if comment.trim().is_empty() {
            pending.note
        } else {
            format!("{} — {comment}", pending.note)
        };
        let quoted = crate::model::format_quote_text(&pending.short);
        let (anchor, _focus) = self.draft.range();
        let byte_at = anchor.min(self.draft.text.len());
        let offset = crate::model::utf16_len(&self.draft.text[..byte_at]);
        self.draft.insert(&quoted);
        let length = crate::model::utf16_len(&quoted);
        self.draft_quotes.push(crate::model::DraftQuote {
            offset,
            length,
            text: pending.short,
            summary: Some(summary),
        });
        self.draft_quotes.sort_by_key(|quote| quote.offset);
        self.draft_seen = self.draft.text.clone();
        tx.focus("composer", true);
        true
    }

    pub fn cancel_element_comment(&mut self, tx: &mut Tx) {
        self.element_picker.pending = None;
        self.element_picker.comment = TextEdit::new("");
        tx.focus("composer", true);
    }

    pub fn insert_picked_element(
        &mut self,
        picked: Option<rune::Picked>,
        elements: &[rune::ElementInfo],
        tx: &mut Tx,
    ) {
        self.begin_picker_comment(picked, elements, tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(
        path: &str,
        key: Option<&str>,
        role: &str,
        label: Option<&str>,
        text: Option<&str>,
        parent: Option<usize>,
        rect: [f32; 4],
    ) -> ElementFacts {
        ElementFacts {
            path: path.into(),
            key: key.map(str::to_owned),
            role: role.into(),
            label: label.map(str::to_owned),
            text: text.map(str::to_owned),
            parent,
            rect,
        }
    }

    fn button_chain() -> Vec<ElementFacts> {
        vec![
            fact(
                "app-root",
                None,
                "group",
                None,
                None,
                None,
                [0.0, 0.0, 800.0, 600.0],
            ),
            fact(
                "app-root/header/settings",
                Some("open-settings"),
                "button",
                Some("Settings"),
                None,
                Some(0),
                [700.0, 8.0, 120.0, 32.0],
            ),
            fact(
                "app-root/header/settings/icon",
                None,
                "group",
                None,
                None,
                Some(1),
                [760.0, 16.0, 24.0, 24.0],
            ),
        ]
    }

    #[test]
    fn resolution_picks_nearest_meaningful_ancestor() {
        let facts = button_chain();
        let target =
            resolve_picked("app-root/header/settings/icon", None, &facts).expect("resolves");
        assert_eq!(target.key.as_deref(), Some("open-settings"));
        assert_eq!(target.label.as_deref(), Some("Settings"));
    }

    #[test]
    fn resolution_falls_back_to_picked_when_nothing_is_meaningful() {
        let facts = vec![
            fact(
                "root",
                None,
                "group",
                None,
                None,
                None,
                [0.0, 0.0, 100.0, 100.0],
            ),
            fact(
                "root/bare",
                None,
                "group",
                None,
                None,
                Some(0),
                [4.0, 4.0, 40.0, 16.0],
            ),
        ];
        let target = resolve_picked("root/bare", None, &facts).expect("falls back");
        assert_eq!(target.path, "root/bare");
    }

    #[test]
    fn payload_format_carries_path_key_role_and_label() {
        let target = fact(
            "app-root/header/settings",
            Some("open-settings"),
            "button",
            Some("Settings"),
            None,
            None,
            [700.0, 8.0, 120.0, 32.0],
        );
        let (payload, summary) = build_reference(&target);
        assert_eq!(
            payload,
            "[element app-root/header/settings#open-settings role=button] Settings"
        );
        assert_eq!(summary, "Settings");
    }

    #[test]
    fn payload_without_key_uses_visible_text() {
        let target = fact(
            "app-root/title",
            None,
            "text",
            None,
            Some("Session title"),
            None,
            [8.0, 8.0, 200.0, 20.0],
        );
        let (payload, summary) = build_reference(&target);
        assert_eq!(payload, "[element app-root/title role=text] Session title");
        assert_eq!(summary, "Session title");
    }

    #[test]
    fn secure_none_text_yields_note_without_text_and_key_as_short() {
        let target = fact(
            "dialog/field",
            Some("api-key"),
            "button",
            None,
            None,
            None,
            [10.0, 20.0, 120.0, 24.0],
        );
        let (payload, summary) = build_reference(&target);
        assert_eq!(payload, "[element dialog/field#api-key role=button]");
        assert_eq!(summary, "api-key");
    }

    #[test]
    fn secret_shaped_text_is_redacted() {
        let tail: String = "0123456789abcdef".repeat(2).chars().take(32).collect();
        let secret = format!("sk-{tail}");
        let target = fact(
            "dialog/field",
            Some("token"),
            "text",
            None,
            Some(&secret),
            None,
            [10.0, 20.0, 120.0, 24.0],
        );
        let (payload, summary) = build_reference(&target);
        assert!(
            !payload.contains(&secret),
            "payload leaks the secret: {payload}"
        );
        assert!(
            payload.contains("sk-01234"),
            "masked prefix stays readable: {payload}"
        );
        assert!(
            !summary.contains(&secret),
            "short line leaks the secret: {summary}"
        );
    }

    #[test]
    fn none_pick_opens_no_prompt_and_leaves_pick_mode() {
        let mut app = App::default();
        app.element_picker.active = true;
        let mut tx = Tx::default();
        app.begin_picker_comment(None, &[], &mut tx);
        assert!(app.draft.text.is_empty());
        assert!(app.draft_quotes.is_empty());
        assert!(!app.element_picker.active);
        assert!(!app.element_picker_comment_open());
    }

    #[test]
    fn begin_then_confirm_inserts_only_the_short_line() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.begin_element_comment(
            "app-root/header/settings/icon",
            None,
            &button_chain(),
            &mut tx,
        );
        assert!(
            app.draft.text.is_empty(),
            "pick must not insert the raw note: {}",
            app.draft.text
        );
        assert!(app.draft_quotes.is_empty());
        assert!(app.element_picker_comment_open());
        assert_eq!(app.picker_pending_short(), Some("Settings"));
        let pending = app.element_picker.pending.as_ref().expect("pending set");
        assert!(
            pending
                .note
                .contains("app-root/header/settings#open-settings"),
            "{}",
            pending.note
        );
        assert!(app.confirm_element_comment(&mut tx));
        assert_eq!(app.draft.text, "> Settings");
        assert!(
            !app.draft.text.contains("app-root"),
            "draft leaks the raw path: {}",
            app.draft.text
        );
        assert_eq!(app.draft_quotes.len(), 1);
        assert_eq!(app.draft_quotes[0].offset, 0);
        assert_eq!(app.draft_quotes[0].text, "Settings");
        assert!(app.draft_quotes[0].matches(&app.draft.text));
        assert_eq!(
            app.draft_quotes[0].summary.as_deref(),
            Some("[element app-root/header/settings#open-settings role=button] Settings")
        );
        assert_eq!(app.live_draft_quotes().len(), 1);
        assert!(!app.element_picker_comment_open());
    }

    #[test]
    fn confirm_with_comment_keeps_the_comment_out_of_the_draft() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.begin_element_comment(
            "app-root/header/settings/icon",
            None,
            &button_chain(),
            &mut tx,
        );
        *app.element_picker.comment_edit() = TextEdit::new("make it blue");
        assert!(app.confirm_element_comment(&mut tx));
        assert_eq!(
            app.draft.text, "> Settings",
            "comment stays out of the draft"
        );
        let summary = app.draft_quotes[0].summary.as_deref().expect("wire note");
        assert!(summary.ends_with("— make it blue"), "summary: {summary}");
        assert_eq!(
            app.draft_quotes[0].text, "Settings",
            "text stays the short line"
        );
        assert!(app.draft_quotes[0].matches(&app.draft.text));
    }

    #[test]
    fn cancel_drops_the_pick_and_leaves_the_draft_untouched() {
        let mut app = App::default();
        app.draft = TextEdit::new("keep me");
        let mut tx = Tx::default();
        app.begin_element_comment(
            "app-root/header/settings/icon",
            None,
            &button_chain(),
            &mut tx,
        );
        *app.element_picker.comment_edit() = TextEdit::new("drafted but discarded");
        app.cancel_element_comment(&mut tx);
        assert_eq!(app.draft.text, "keep me");
        assert!(app.draft_quotes.is_empty());
        assert!(!app.element_picker_comment_open());
        assert!(app.element_picker.comment.text.is_empty());
    }

    #[test]
    fn confirm_without_a_pick_is_a_noop() {
        let mut app = App::default();
        let mut tx = Tx::default();
        assert!(!app.confirm_element_comment(&mut tx));
        assert!(app.draft.text.is_empty());
        assert!(app.draft_quotes.is_empty());
    }

    #[test]
    fn toggle_key_pick_opens_no_prompt() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.begin_element_comment(
            "app-root/header",
            Some("element-picker-toggle".into()),
            &button_chain(),
            &mut tx,
        );
        assert!(!app.element_picker_comment_open());
        assert!(app.draft.text.is_empty());
        assert!(app.draft_quotes.is_empty());
    }

    #[test]
    fn secure_field_short_falls_back_to_the_key() {
        let facts = vec![fact(
            "dialog/field",
            Some("api-key"),
            "button",
            None,
            None,
            None,
            [10.0, 20.0, 120.0, 24.0],
        )];
        let mut app = App::default();
        let mut tx = Tx::default();
        app.begin_element_comment("dialog/field", None, &facts, &mut tx);
        assert_eq!(app.picker_pending_short(), Some("api-key"));
        assert!(app.confirm_element_comment(&mut tx));
        assert_eq!(app.draft.text, "> api-key");
        assert_eq!(
            app.draft_quotes[0].summary.as_deref(),
            Some("[element dialog/field#api-key role=button]")
        );
        assert!(app.draft_quotes[0].matches(&app.draft.text));
    }

    #[test]
    fn secret_shaped_comment_is_redacted_in_the_summary() {
        let tail: String = "0123456789abcdef".repeat(2).chars().take(32).collect();
        let secret = format!("sk-{tail}");
        let mut app = App::default();
        let mut tx = Tx::default();
        app.begin_element_comment(
            "app-root/header/settings/icon",
            None,
            &button_chain(),
            &mut tx,
        );
        *app.element_picker.comment_edit() = TextEdit::new(&secret);
        assert!(app.confirm_element_comment(&mut tx));
        let summary = app.draft_quotes[0].summary.as_deref().expect("wire note");
        assert!(
            !summary.contains(&secret),
            "summary leaks the secret: {summary}"
        );
        assert!(
            summary.contains("sk-01234"),
            "masked prefix stays readable: {summary}"
        );
        assert!(!app.draft.text.contains(&secret));
    }

    #[test]
    fn unknown_pick_opens_no_prompt() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.begin_element_comment("missing/path", None, &button_chain(), &mut tx);
        assert!(!app.element_picker_comment_open());
        assert!(app.draft.text.is_empty());
        assert!(app.draft_quotes.is_empty());
    }

    #[test]
    fn toggle_flips_pick_mode() {
        let mut app = App::default();
        assert!(!app.element_picker.active);
        app.toggle_element_picker();
        assert!(app.element_picker.active);
        app.toggle_element_picker();
        assert!(!app.element_picker.active);
    }

    #[test]
    fn hover_frames_the_same_target_a_click_would_reference() {
        let mut app = App::default();
        app.toggle_element_picker();
        let facts = button_chain();
        let clicked =
            resolve_picked("app-root/header/settings/icon", None, &facts).expect("click resolves");
        assert!(app.set_picker_hover("app-root/header/settings/icon", None, &facts));
        let hover = app.element_picker.hover.expect("hover set");
        assert_eq!(hover.rect, clicked.rect);
        assert_eq!(hover.rect, [700.0, 8.0, 120.0, 32.0]);
        assert_eq!(hover.caption, "Settings");
    }

    #[test]
    fn hover_update_dedupes_unchanged_target() {
        let mut app = App::default();
        app.toggle_element_picker();
        let facts = button_chain();
        assert!(app.set_picker_hover("app-root/header/settings/icon", None, &facts));
        assert!(!app.set_picker_hover("app-root/header/settings/icon", None, &facts));
    }

    #[test]
    fn none_pick_clears_hover_once() {
        let mut app = App::default();
        app.toggle_element_picker();
        assert!(app.set_picker_hover("app-root/header/settings/icon", None, &button_chain()));
        assert!(app.update_picker_hover(None, &[]));
        assert!(app.element_picker.hover.is_none());
        assert!(!app.update_picker_hover(None, &[]));
    }

    #[test]
    fn toggle_off_clears_hover() {
        let mut app = App::default();
        app.toggle_element_picker();
        assert!(app.set_picker_hover("app-root/header/settings/icon", None, &button_chain()));
        app.toggle_element_picker();
        assert!(app.element_picker.hover.is_none());
    }

    #[test]
    fn hover_caption_redacts_secret_shaped_text() {
        let tail: String = "0123456789abcdef".repeat(2).chars().take(32).collect();
        let secret = format!("sk-{tail}");
        let facts = vec![fact(
            "dialog/field",
            Some("token"),
            "text",
            None,
            Some(&secret),
            None,
            [10.0, 20.0, 120.0, 24.0],
        )];
        let mut app = App::default();
        app.toggle_element_picker();
        assert!(app.set_picker_hover("dialog/field", None, &facts));
        let hover = app.element_picker.hover.expect("hover set");
        assert!(
            !hover.caption.contains(&secret),
            "caption leaks the secret: {}",
            hover.caption
        );
        assert!(
            hover.caption.contains("sk-01234"),
            "masked prefix stays readable: {}",
            hover.caption
        );
    }

    #[test]
    fn secure_none_text_keeps_hover_with_empty_caption() {
        let facts = vec![fact(
            "dialog/field",
            Some("api-key"),
            "button",
            None,
            None,
            None,
            [10.0, 20.0, 120.0, 24.0],
        )];
        let mut app = App::default();
        app.toggle_element_picker();
        assert!(app.set_picker_hover("dialog/field", None, &facts));
        let hover = app.element_picker.hover.expect("hover set");
        assert_eq!(hover.rect, [10.0, 20.0, 120.0, 24.0]);
        assert_eq!(hover.caption, "");
    }
}
