//! Element picker: clicking a UI element references it in the chat draft.

use rune::{Tx};

use super::App;

/// The element under the pointer while picking, framed for the user.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverTarget {
    pub rect: [f32; 4],
    pub caption: String,
}

/// Whether the next click picks a UI element into the chat draft, and the
/// element the pointer currently resolves to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElementPickerState {
    pub active: bool,
    pub hover: Option<HoverTarget>,
}

/// Owned facts copied from one presented element so resolution is testable
/// without constructing a full `rune::ElementInfo`.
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

    /// Worth naming in a reference: a key, visible words, or a control role.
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

/// Defensive redaction: presented text may already hide secure fields, but
/// any credential-shaped run still leaves the app masked.
fn redact_secrets(value: &str) -> String {
    crate::secret_mask::mask_segments(value)
        .into_iter()
        .map(|segment| match segment {
            crate::secret_mask::MaskSegment::Plain(text) => text,
            crate::secret_mask::MaskSegment::Secret { masked, .. } => masked,
        })
        .collect()
}

/// The element a pick references: the nearest meaningful ancestor of the
/// picked element (itself included), walking `parent` links. Keyless bare
/// groups are skipped; when nothing on the chain is meaningful, the picked
/// element itself is the reference.
fn resolve_picked(
    picked_path: &str,
    picked_key: Option<&str>,
    facts: &[ElementFacts],
) -> Option<ElementFacts> {
    let picked = facts
        .iter()
        .position(|fact| fact.path == picked_path)
        .or_else(|| picked_key.and_then(|key| facts.iter().position(|fact| fact.key.as_deref() == Some(key))))?;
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

/// The readable tail for one target: its label and visible text, single-lined
/// and deduped, before redaction. `None` when the target shows no words.
fn summary_for(target: &ElementFacts) -> Option<String> {
    let mut tail = target
        .label
        .as_deref()
        .map(single_line)
        .filter(|line| !line.is_empty())
        .into_iter()
        .collect::<Vec<_>>();
    if let Some(text) = target.text.as_deref().map(single_line).filter(|line| !line.is_empty())
        && !tail.contains(&text)
    {
        tail.push(text);
    }
    let tail = tail.join(" ");
    (!tail.is_empty()).then_some(tail)
}

/// The readable reference inserted into the draft: `[element <path>#<key>
/// role=<role>] <label-or-text>`, secret-shaped runs masked. Returns the
/// payload text and the pill summary (the picked label or text, when any).
fn build_reference(target: &ElementFacts) -> (String, Option<String>) {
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
    let summary = if tail.is_empty() {
        None
    } else {
        Some(redact_secrets(&tail))
    };
    (payload, summary)
}

/// What the picker frames for a hovered pick: the same resolved target a
/// click would reference, with its readable summary as the caption.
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
    /// Toggle element-pick mode: the next click references the clicked
    /// element in the chat draft instead of activating it.
    pub fn toggle_element_picker(&mut self) {
        self.element_picker.active = !self.element_picker.active;
        self.element_picker.hover = None;
    }

    /// Resolve a deferred hover pick against the presented elements and
    /// update the framed target. Returns whether the hover changed, so the
    /// caller repaints only then. A missing pick (or the picker toggle)
    /// clears the frame.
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

    /// Set the framed hover target for one picked element (given as owned
    /// facts). Identical targets report no change.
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

    /// Drop the framed hover target. Returns whether one was showing.
    pub fn clear_picker_hover(&mut self) -> bool {
        self.element_picker.hover.take().is_some()
    }

    /// Resolve a deferred pick against the presented elements, insert its
    /// reference into the draft, and leave pick mode. A missing pick (or a
    /// click on the picker toggle itself) inserts nothing.
    pub fn insert_picked_element(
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
        self.insert_element_reference(
            picked.path(),
            picked.key().map(str::to_owned),
            &facts,
            tx,
        );
    }

    /// Insert the reference for one picked element (given as owned facts)
    /// into the draft at the cursor, mirroring `quote_turn_at`: the
    /// formatted quote line is the draft text on the wire, and a
    /// `DraftQuote` span annotates it atomically.
    pub(crate) fn insert_element_reference(
        &mut self,
        picked_path: &str,
        picked_key: Option<String>,
        facts: &[ElementFacts],
        tx: &mut Tx,
    ) {
        let Some(target) = resolve_picked(picked_path, picked_key.as_deref(), facts) else {
            return;
        };
        let (payload, summary) = build_reference(&target);
        let quoted = crate::model::format_quote_text(&payload);
        let (anchor, _focus) = self.draft.range();
        let byte_at = anchor.min(self.draft.text.len());
        let offset = crate::model::utf16_len(&self.draft.text[..byte_at]);
        self.draft.insert(&quoted);
        let length = crate::model::utf16_len(&quoted);
        self.draft_quotes.push(crate::model::DraftQuote {
            offset,
            length,
            text: payload,
            summary,
        });
        self.draft_quotes.sort_by_key(|quote| quote.offset);
        // `draft_seen` is `sync_draft`'s diff baseline: rebase it to the
        // post-insert text, as `quote_turn_at` does.
        self.draft_seen = self.draft.text.clone();
        tx.focus("composer", true);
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
            fact("app-root", None, "group", None, None, None, [0.0, 0.0, 800.0, 600.0]),
            fact("app-root/header/settings", Some("open-settings"), "button", Some("Settings"), None, Some(0), [700.0, 8.0, 120.0, 32.0]),
            fact("app-root/header/settings/icon", None, "group", None, None, Some(1), [760.0, 16.0, 24.0, 24.0]),
        ]
    }

    #[test]
    fn resolution_picks_nearest_meaningful_ancestor() {
        let facts = button_chain();
        let target = resolve_picked("app-root/header/settings/icon", None, &facts).expect("resolves");
        assert_eq!(target.key.as_deref(), Some("open-settings"));
        assert_eq!(target.label.as_deref(), Some("Settings"));
    }

    #[test]
    fn resolution_falls_back_to_picked_when_nothing_is_meaningful() {
        let facts = vec![
            fact("root", None, "group", None, None, None, [0.0, 0.0, 100.0, 100.0]),
            fact("root/bare", None, "group", None, None, Some(0), [4.0, 4.0, 40.0, 16.0]),
        ];
        let target = resolve_picked("root/bare", None, &facts).expect("falls back");
        assert_eq!(target.path, "root/bare");
    }

    #[test]
    fn payload_format_carries_path_key_role_and_label() {
        let target = fact("app-root/header/settings", Some("open-settings"), "button", Some("Settings"), None, None, [700.0, 8.0, 120.0, 32.0]);
        let (payload, summary) = build_reference(&target);
        assert_eq!(payload, "[element app-root/header/settings#open-settings role=button] Settings");
        assert_eq!(summary.as_deref(), Some("Settings"));
    }

    #[test]
    fn payload_without_key_uses_visible_text() {
        let target = fact("app-root/title", None, "text", None, Some("Session title"), None, [8.0, 8.0, 200.0, 20.0]);
        let (payload, summary) = build_reference(&target);
        assert_eq!(payload, "[element app-root/title role=text] Session title");
        assert_eq!(summary.as_deref(), Some("Session title"));
    }

    #[test]
    fn secure_none_text_yields_payload_without_text() {
        // Secure fields report `text: None` by construction; the reference
        // must carry no placeholder and no trailing words.
        let target = fact("dialog/field", Some("api-key"), "button", None, None, None, [10.0, 20.0, 120.0, 24.0]);
        let (payload, summary) = build_reference(&target);
        assert_eq!(payload, "[element dialog/field#api-key role=button]");
        assert_eq!(summary, None);
    }

    #[test]
    fn secret_shaped_text_is_redacted() {
        // Assembled at run time so the source holds no credential-format literal.
        let tail: String = "0123456789abcdef".repeat(2).chars().take(32).collect();
        let secret = format!("sk-{tail}");
        let target = fact("dialog/field", Some("token"), "text", None, Some(&secret), None, [10.0, 20.0, 120.0, 24.0]);
        let (payload, summary) = build_reference(&target);
        assert!(!payload.contains(&secret), "payload leaks the secret: {payload}");
        assert!(payload.contains("sk-01234"), "masked prefix stays readable: {payload}");
        assert!(!summary.as_deref().unwrap_or_default().contains(&secret));
    }

    #[test]
    fn none_pick_inserts_nothing_and_leaves_pick_mode() {
        let mut app = App::default();
        app.element_picker.active = true;
        let mut tx = Tx::default();
        app.insert_picked_element(None, &[], &mut tx);
        assert!(app.draft.text.is_empty());
        assert!(app.draft_quotes.is_empty());
        assert!(!app.element_picker.active);
    }

    #[test]
    fn insert_pushes_a_matching_draft_quote() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.insert_element_reference(
            "app-root/header/settings/icon",
            None,
            &button_chain(),
            &mut tx,
        );
        assert_eq!(app.draft.text, "> [element app-root/header/settings#open-settings role=button] Settings");
        assert_eq!(app.draft_quotes.len(), 1);
        assert_eq!(app.draft_quotes[0].offset, 0);
        assert!(app.draft_quotes[0].matches(&app.draft.text));
        assert_eq!(app.draft_quotes[0].summary.as_deref(), Some("Settings"));
        assert_eq!(app.live_draft_quotes().len(), 1);
    }

    #[test]
    fn unknown_pick_inserts_nothing() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.insert_element_reference("missing/path", None, &button_chain(), &mut tx);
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
        let clicked = resolve_picked("app-root/header/settings/icon", None, &facts).expect("click resolves");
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
        let facts = vec![fact("dialog/field", Some("token"), "text", None, Some(&secret), None, [10.0, 20.0, 120.0, 24.0])];
        let mut app = App::default();
        app.toggle_element_picker();
        assert!(app.set_picker_hover("dialog/field", None, &facts));
        let hover = app.element_picker.hover.expect("hover set");
        assert!(!hover.caption.contains(&secret), "caption leaks the secret: {}", hover.caption);
        assert!(hover.caption.contains("sk-01234"), "masked prefix stays readable: {}", hover.caption);
    }

    #[test]
    fn secure_none_text_keeps_hover_with_empty_caption() {
        let facts = vec![fact("dialog/field", Some("api-key"), "button", None, None, None, [10.0, 20.0, 120.0, 24.0])];
        let mut app = App::default();
        app.toggle_element_picker();
        assert!(app.set_picker_hover("dialog/field", None, &facts));
        let hover = app.element_picker.hover.expect("hover set");
        assert_eq!(hover.rect, [10.0, 20.0, 120.0, 24.0]);
        assert_eq!(hover.caption, "");
    }
}
