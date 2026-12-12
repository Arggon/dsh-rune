//! Compaction folding for compaction/start, summary, and end events.

use serde_json::Value;

use super::session::{Item, Session};

/// Fold one compaction event into its card item.
pub(crate) fn apply_compaction(
    session: &mut Session,
    kind: &str,
    data: &Value,
    current_turn: u32,
    at: u64,
) -> bool {
    let compaction_id = data
        .get("compactionId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let turn = data
        .get("turn")
        .and_then(Value::as_u64)
        .map(|turn| turn as u32)
        .unwrap_or(current_turn);
    match kind {
        "compaction/start" => {
            if find(session, &compaction_id).is_some() {
                return false;
            }
            session.turn_mut(turn, at).items.push(Item::Compaction {
                compaction_id,
                status: "running".to_string(),
                summary: None,
                shadowed_messages: 0,
                shadowed_tokens: 0,
            });
            true
        }
        "compaction/summary" => {
            let Some(item) = find(session, &compaction_id) else {
                return false;
            };
            let Item::Compaction {
                summary,
                shadowed_messages,
                shadowed_tokens,
                ..
            } = item
            else {
                return false;
            };
            let text = summary_text(data.get("summary"));
            if !text.is_empty() {
                *summary = Some(text);
            }
            if let Some(seqs) = data.get("shadowedSeqs").and_then(Value::as_array) {
                *shadowed_messages = seqs.len();
            }
            if let Some(tokens) = data.get("shadowedTokenCount").and_then(Value::as_u64) {
                *shadowed_tokens = tokens;
            }
            true
        }
        "compaction/end" => {
            let Some(item) = find(session, &compaction_id) else {
                return false;
            };
            let failed = data.get("error").is_some_and(|error| !error.is_null());
            if let Item::Compaction { status, .. } = item {
                *status = if failed { "failed" } else { "compacted" }.to_string();
            }
            true
        }
        _ => false,
    }
}

fn find<'a>(session: &'a mut Session, compaction_id: &str) -> Option<&'a mut Item> {
    session
        .turns
        .iter_mut()
        .flat_map(|turn| &mut turn.items)
        .find(|item| matches!(item, Item::Compaction { compaction_id: id, .. } if compaction_id.is_empty() || id == compaction_id))
}

fn summary_text(content: Option<&Value>) -> String {
    let Some(Value::Array(blocks)) = content else {
        return String::new();
    };
    let mut text = String::new();
    for block in blocks {
        if let Some(chunk) = block.get("text").and_then(Value::as_str) {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(chunk);
        }
    }
    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compaction_events_fold_counts_and_summary() {
        let mut session = Session::new("s", "/work");
        session.turn_mut(1, 100);
        assert!(apply_compaction(
            &mut session,
            "compaction/start",
            &json!({"compactionId": "c1", "turn": 1}),
            1,
            100
        ));
        assert!(!apply_compaction(
            &mut session,
            "compaction/start",
            &json!({"compactionId": "c1", "turn": 1}),
            1,
            100
        ));
        assert!(apply_compaction(
            &mut session,
            "compaction/summary",
            &json!({"compactionId": "c1", "summary": [{"type": "text", "text": "Earlier work summarized."}], "shadowedSeqs": [2, 3, 4], "shadowedTokenCount": 1200}),
            1,
            200
        ));
        assert!(apply_compaction(
            &mut session,
            "compaction/end",
            &json!({"compactionId": "c1", "turn": 1}),
            1,
            300
        ));
        let item = &session.turns[0].items[0];
        assert!(
            matches!(item, Item::Compaction { status, summary: Some(text), shadowed_messages: 3, shadowed_tokens: 1200, .. } if status == "compacted" && text == "Earlier work summarized.")
        );
    }

    #[test]
    fn compaction_end_with_error_marks_failed() {
        let mut session = Session::new("s", "/work");
        session.turn_mut(1, 100);
        apply_compaction(
            &mut session,
            "compaction/start",
            &json!({"compactionId": "c2", "turn": 1}),
            1,
            100,
        );
        apply_compaction(
            &mut session,
            "compaction/end",
            &json!({"compactionId": "c2", "turn": 1, "error": {"message": "nope"}}),
            1,
            200,
        );
        assert!(
            matches!(&session.turns[0].items[0], Item::Compaction { status, .. } if status == "failed")
        );
    }
}
