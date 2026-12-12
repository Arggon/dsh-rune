//! PTC nested sub-call folding for `tool/ptc-dispatch-start` and `tool/ptc-dispatch` events.
//!
//! Mirrors the Web conversation fold: dispatch events route to the root tool call named by
//! `rootCallId`, edges key by `parentCallId` to `subCallId`, a settle replaces the started
//! sub-call in place, and a settle without a start still lands as a settled sub-call.

use serde_json::Value;

use super::events::{MAX_ARGUMENT_CHARS, MAX_RESULT_CHARS, text_blocks};
use super::session::{Item, Session, SubCall, ToolStatus, clip};

/// Fold one `tool/ptc-dispatch-start`: attach a running sub-call under its parent.
///
/// Returns false for an unknown root, an unknown parent, a duplicate start, or a self-edge.
pub fn apply_dispatch_start(session: &mut Session, data: &Value, at: u64) -> bool {
    let Some((root_id, parent_id, sub_id, name)) = dispatch_ids(data) else {
        return false;
    };
    if parent_id == sub_id {
        return false;
    }
    with_root_subs(session, root_id, |subs| {
        if contains_sub(subs, sub_id) {
            return false;
        }
        let Some(parent) = parent_list_mut(subs, root_id, parent_id) else {
            return false;
        };
        parent.push(SubCall {
            call_id: sub_id.to_string(),
            name: name.to_string(),
            arguments: dispatch_arguments(data),
            status: ToolStatus::Running,
            result: None,
            error: None,
            started_ms: (at > 0).then_some(at),
            finished_ms: None,
            sub_calls: Vec::new(),
        });
        true
    })
    .unwrap_or(false)
}

/// Fold one `tool/ptc-dispatch` settlement onto its started sub-call, or attach it settled.
///
/// Returns false for an unknown root or an unknown parent on the settle-only path.
pub fn apply_dispatch(session: &mut Session, data: &Value, at: u64) -> bool {
    let Some((root_id, parent_id, sub_id, name)) = dispatch_ids(data) else {
        return false;
    };
    if parent_id == sub_id {
        return false;
    }
    let is_error = data
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let result = text_blocks(data.get("content"));
    let error = dispatch_error(data);
    with_root_subs(session, root_id, |subs| {
        if let Some(sub) = find_sub_mut(subs, sub_id) {
            settle(sub, is_error, &result, error.clone(), at);
            return true;
        }
        let Some(parent) = parent_list_mut(subs, root_id, parent_id) else {
            return false;
        };
        let mut sub = SubCall {
            call_id: sub_id.to_string(),
            name: name.to_string(),
            arguments: dispatch_arguments(data),
            status: ToolStatus::Running,
            result: None,
            error: None,
            started_ms: None,
            finished_ms: None,
            sub_calls: Vec::new(),
        };
        settle(&mut sub, is_error, &result, error, at);
        parent.push(sub);
        true
    })
    .unwrap_or(false)
}

/// Apply one settlement outcome to a sub-call record.
fn settle(sub: &mut SubCall, is_error: bool, result: &str, error: Option<String>, at: u64) {
    sub.status = if is_error {
        ToolStatus::Error
    } else {
        ToolStatus::Ok
    };
    sub.result = (!result.is_empty()).then(|| clip(result, MAX_RESULT_CHARS));
    sub.error = error;
    sub.finished_ms = (at > 0).then_some(at);
}

/// The routing and display fields every dispatch event carries.
fn dispatch_ids(data: &Value) -> Option<(&str, &str, &str, &str)> {
    let root = non_empty(data, "rootCallId")?;
    let parent = non_empty(data, "parentCallId")?;
    let sub = non_empty(data, "subCallId")?;
    let name = data.get("name").and_then(Value::as_str).unwrap_or("tool");
    Some((root, parent, sub, name))
}

fn non_empty<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

/// The dispatched arguments as one JSON string, clipped like root call arguments.
fn dispatch_arguments(data: &Value) -> String {
    let text = data
        .get("arguments")
        .map(Value::to_string)
        .unwrap_or_default();
    clip(&text, MAX_ARGUMENT_CHARS)
}

/// The failure text of a settled dispatch: its reason, else its error name.
fn dispatch_error(data: &Value) -> Option<String> {
    let error = data.get("error")?;
    error
        .get("reason")
        .or_else(|| error.get("name"))
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// Run `action` over the root tool call's sub-call list, when that root is folded.
fn with_root_subs<R>(
    session: &mut Session,
    root_id: &str,
    action: impl FnOnce(&mut Vec<SubCall>) -> R,
) -> Option<R> {
    for turn in &mut session.turns {
        for item in &mut turn.items {
            if let Item::Tool {
                call_id, sub_calls, ..
            } = item
                && call_id == root_id
            {
                return Some(action(sub_calls));
            }
        }
    }
    None
}

/// The child list of `parent_id` (the root list itself when the parent is the root call).
fn parent_list_mut<'a>(
    subs: &'a mut Vec<SubCall>,
    root_id: &str,
    parent_id: &str,
) -> Option<&'a mut Vec<SubCall>> {
    if parent_id == root_id {
        return Some(subs);
    }
    find_sub_mut(subs, parent_id).map(|parent| &mut parent.sub_calls)
}

/// Find one sub-call by id, searching nested lists depth-first.
fn find_sub_mut<'a>(subs: &'a mut [SubCall], id: &str) -> Option<&'a mut SubCall> {
    for sub in subs.iter_mut() {
        if sub.call_id == id {
            return Some(sub);
        }
        if let Some(found) = find_sub_mut(&mut sub.sub_calls, id) {
            return Some(found);
        }
    }
    None
}

/// Whether a sub-call id already exists anywhere in the tree.
fn contains_sub(subs: &[SubCall], id: &str) -> bool {
    subs.iter()
        .any(|sub| sub.call_id == id || contains_sub(&sub.sub_calls, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session_with_root() -> Session {
        let mut session = Session::default();
        session.turn_mut(0, 1_000).items.push(Item::Tool {
            call_id: "call_run".into(),
            name: "run_code".into(),
            arguments: "{}".into(),
            status: ToolStatus::Running,
            result: None,
            error: None,
            started_ms: Some(1_000),
            finished_ms: None,
            sub_calls: Vec::new(),
        });
        session
    }

    fn root_subs(session: &Session) -> &Vec<SubCall> {
        match &session.turns[0].items[0] {
            Item::Tool { sub_calls, .. } => sub_calls,
            other => panic!("expected the root tool item, got {other:?}"),
        }
    }

    #[test]
    fn start_and_settle_nest_under_the_root_with_duration_times() {
        let mut session = session_with_root();
        let started = apply_dispatch_start(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run:ptc:0", "name": "read", "arguments": {"path": "/tmp/a.txt"}}),
            1_100,
        );
        assert!(started);
        let settled = apply_dispatch(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run:ptc:0", "name": "read", "arguments": {"path": "/tmp/a.txt"}, "isError": false, "content": [{"type": "text", "text": "file body"}]}),
            1_600,
        );
        assert!(settled);
        let subs = root_subs(&session);
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].name, "read");
        assert_eq!(subs[0].status, ToolStatus::Ok);
        assert_eq!(subs[0].result.as_deref(), Some("file body"));
        assert_eq!(subs[0].started_ms, Some(1_100));
        assert_eq!(subs[0].finished_ms, Some(1_600));
    }

    #[test]
    fn settle_carries_error_identity_and_text() {
        let mut session = session_with_root();
        let settled = apply_dispatch(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run:ptc:0", "name": "bash", "arguments": {"command": "false"}, "isError": true, "content": [], "error": {"name": "ExitError", "code": "exit_1", "reason": "exit code: 1"}}),
            1_200,
        );
        assert!(settled);
        let subs = root_subs(&session);
        assert_eq!(subs[0].status, ToolStatus::Error);
        assert_eq!(subs[0].error.as_deref(), Some("exit code: 1"));
        assert_eq!(
            subs[0].started_ms, None,
            "settle without a start has no start time"
        );
        assert_eq!(subs[0].finished_ms, Some(1_200));
    }

    #[test]
    fn nested_dispatch_attaches_under_its_parent_subcall() {
        let mut session = session_with_root();
        assert!(apply_dispatch_start(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run:ptc:0", "name": "run_code", "arguments": {}}),
            1_100
        ));
        assert!(apply_dispatch_start(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run:ptc:0", "subCallId": "call_run:ptc:0:ptc:0", "name": "grep", "arguments": {"pattern": "x"}}),
            1_200
        ));
        let subs = root_subs(&session);
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].sub_calls.len(), 1);
        assert_eq!(subs[0].sub_calls[0].name, "grep");
        assert_eq!(
            subs[0].sub_calls[0].status,
            ToolStatus::Running,
            "an unsettled nested dispatch stays running"
        );
    }

    #[test]
    fn fixture_session_folds_the_nested_tree_through_the_reducer() {
        let session = crate::model::fixtures::ptc_session();
        let subs = root_subs(&session);
        assert_eq!(subs.len(), 3);
        assert_eq!(subs[0].name, "read");
        assert_eq!(subs[0].status, ToolStatus::Ok);
        assert_eq!(subs[1].status, ToolStatus::Error);
        assert_eq!(subs[1].error.as_deref(), Some("exit code: 1"));
        assert_eq!(subs[2].sub_calls.len(), 1);
        assert_eq!(subs[2].sub_calls[0].name, "grep");
        match &session.turns[0].items[0] {
            Item::Tool {
                started_ms,
                finished_ms,
                ..
            } => {
                assert!(started_ms.is_some());
                assert!(finished_ms.is_some());
            }
            other => panic!("expected the root tool item, got {other:?}"),
        }
    }
    #[test]
    fn orphan_duplicate_and_self_dispatches_are_tolerated() {
        let mut session = session_with_root();
        assert!(!apply_dispatch_start(
            &mut session,
            &json!({"rootCallId": "missing", "parentCallId": "missing", "subCallId": "missing:ptc:0", "name": "read", "arguments": {}}),
            1_100
        ));
        assert!(!apply_dispatch_start(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run", "name": "read", "arguments": {}}),
            1_100
        ));
        assert!(apply_dispatch_start(
            &mut session,
            &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run:ptc:0", "name": "read", "arguments": {}}),
            1_100
        ));
        assert!(
            !apply_dispatch_start(
                &mut session,
                &json!({"rootCallId": "call_run", "parentCallId": "call_run", "subCallId": "call_run:ptc:0", "name": "read", "arguments": {}}),
                1_200
            ),
            "duplicate start is ignored"
        );
        assert!(
            !apply_dispatch_start(
                &mut session,
                &json!({"rootCallId": "call_run", "parentCallId": "nope", "subCallId": "call_run:ptc:1", "name": "read", "arguments": {}}),
                1_200
            ),
            "unknown parent is dropped"
        );
        assert_eq!(root_subs(&session).len(), 1);
    }
}
