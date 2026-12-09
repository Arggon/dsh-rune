//! Action-card fences embedded in assistant answers.

use serde_json::Value;

/// Fields of one valid `action-card` fence.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionCard {
    /// Action id the Host registered for the card.
    pub action: String,
    /// Card title.
    pub title: String,
    /// One-line brief.
    pub brief: String,
    /// Kind-specific details.
    pub details: Value,
}

/// Split assistant prose from its `action-card` fences.
///
/// Only fences whose info string is exactly `action-card` are consumed; other
/// code blocks remain in the prose for Markdown rendering.
pub fn split_cards(text: &str) -> (String, Vec<ActionCard>) {
    let mut prose = Vec::new();
    let mut cards = Vec::new();
    let mut fence: Option<(char, usize, Vec<String>)> = None;
    for line in text.lines() {
        if let Some((marker, width, content)) = fence.as_mut() {
            let trimmed = line.trim();
            if trimmed.len() >= *width
                && trimmed.chars().all(|character| character == *marker)
            {
                if let Some(card) = parse_card(&content.join("\n")) {
                    cards.push(card);
                }
                fence = None;
            } else {
                content.push(line.to_string());
            }
            continue;
        }
        if let Some((marker, width)) = opening_fence(line) {
            fence = Some((marker, width, Vec::new()));
            continue;
        }
        prose.push(line.to_string());
    }
    (prose.join("\n").trim().to_string(), cards)
}

/// Recognize an `action-card` opening fence.
fn opening_fence(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let marker = trimmed.chars().next()?;
    if marker != '`' && marker != '~' {
        return None;
    }
    let width = trimmed.chars().take_while(|character| *character == marker).count();
    if width < 3 {
        return None;
    }
    let info = trimmed[width..].trim();
    (info == "action-card").then_some((marker, width))
}

/// Parse one fence body as a card object.
fn parse_card(body: &str) -> Option<ActionCard> {
    let value: Value = serde_json::from_str(body).ok()?;
    let action = value.get("action")?.as_str()?.to_string();
    let title = value.get("title")?.as_str()?.trim().to_string();
    let brief = value.get("brief")?.as_str()?.trim().to_string();
    if title.is_empty() || brief.is_empty() {
        return None;
    }
    Some(ActionCard {
        action,
        title,
        brief,
        details: value.get("details").cloned().unwrap_or(Value::Null),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_cards_from_prose_and_keeps_other_fences() {
        let text = "Before\n```action-card\n{\"action\":\"enable_official_plugin\",\"title\":\"Linear\",\"brief\":\"Issues\",\"details\":{\"name\":\"@acme/linear\"}}\n```\n```ts\nlet x = 1\n```\nAfter";
        let (prose, cards) = split_cards(text);
        assert_eq!(prose, "Before\n```ts\nlet x = 1\n```\nAfter");
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "Linear");
        assert_eq!(cards[0].details["name"], "@acme/linear");
    }

    #[test]
    fn malformed_cards_are_removed_without_adding_a_card() {
        let text = "```action-card\n{}\n```\nDone";
        let (prose, cards) = split_cards(text);
        assert_eq!(prose, "Done");
        assert!(cards.is_empty());
    }
}
