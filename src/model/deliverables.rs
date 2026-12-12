//! Deliverables folding: per-turn changed-file attribution and presented files.

use serde_json::Value;

use super::session::Session;

/// Attribute changed-file paths to one turn, first-seen order.
pub(crate) fn attribute_changed(session: &mut Session, turn_index: u32, paths: Vec<String>) {
    if let Some(entry) = session
        .turns
        .iter_mut()
        .find(|turn| turn.index == turn_index)
    {
        for path in paths {
            if !entry.changed_files.contains(&path) {
                entry.changed_files.push(path);
            }
        }
    }
}

/// Fold one deliverables/presented event into its turn.
pub(crate) fn apply_presented(session: &mut Session, data: &Value, at: u64) -> bool {
    let turn = data.get("turn").and_then(Value::as_u64).unwrap_or(0) as u32;
    let files: Vec<String> = data
        .get("files")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    row.get("path")
                        .and_then(Value::as_str)
                        .filter(|path| !path.trim().is_empty())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    if files.is_empty() {
        return false;
    }
    let mut added = false;
    let entry = session.turn_mut(turn, at);
    for path in files {
        if !entry.presented_files.contains(&path) {
            entry.presented_files.push(path);
            added = true;
        }
    }
    added
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn attribute_and_presented_fold_per_turn() {
        let mut session = Session::new("s", "/work");
        session.turn_mut(1, 100);
        attribute_changed(
            &mut session,
            1,
            vec![
                "src/a.rs".to_string(),
                "src/a.rs".to_string(),
                "src/b.rs".to_string(),
            ],
        );
        assert_eq!(
            session.turns[0].changed_files,
            ["src/a.rs".to_string(), "src/b.rs".to_string()]
        );
        assert!(apply_presented(
            &mut session,
            &json!({"turn": 1, "files": [{"path": "docs/report.md"}, {"path": "docs/report.md"}]}),
            200
        ));
        assert_eq!(
            session.turns[0].presented_files,
            ["docs/report.md".to_string()]
        );
        assert!(!apply_presented(
            &mut session,
            &json!({"turn": 1, "files": []}),
            300
        ));
    }
    #[test]
    fn tool_result_meta_attributes_via_apply_event() {
        use crate::model::events::apply_event;
        let ev =
            |kind: &str, data: Value| json!({"type": kind, "seq": 1, "time": 1000, "data": data});
        let mut session = Session::new("s", "/work");
        apply_event(&mut session, &ev("turn/start", json!({"turn": 1})));
        apply_event(
            &mut session,
            &ev(
                "tool/call",
                json!({"turn": 1, "step": 1, "callId": "c1", "name": "edit", "arguments": "{}"}),
            ),
        );
        apply_event(
            &mut session,
            &ev(
                "tool/result",
                json!({"turn": 1, "step": 1, "message": {"toolCallId": "c1", "content": [{"type": "text", "text": "ok"}]}, "meta": {"diffs": [{"path": "src/a.rs", "oldText": "x", "newText": "y"}]}}),
            ),
        );
        assert_eq!(session.turns[0].changed_files, ["src/a.rs".to_string()]);
    }
}
