use super::*;
use serde_json::json;

fn event(kind: &str, data: Value) -> Value {
    json!({"type": kind, "seq": 1, "time": 1_000, "data": data})
}

#[test]
fn a_preset_selection_event_records_the_session_preset() {
    let mut session = Session::new("s", "/work");
    assert!(apply_event(
        &mut session,
        &event("agent-preset/selected", json!({"agentPreset": "minimal"}))
    ));
    assert_eq!(session.preset.as_deref(), Some("minimal"));
    assert!(!apply_event(
        &mut session,
        &event("agent-preset/selected", json!({"agentPreset": "minimal"}))
    ));
    assert!(apply_event(
        &mut session,
        &event("agent-preset/selected", json!({"agentPreset": "standard"}))
    ));
    assert_eq!(session.preset.as_deref(), Some("standard"));
}

#[test]
fn workflow_events_fold_into_one_run_card() {
    let mut session = Session::new("s", "/work");
    assert!(apply_event(
        &mut session,
        &event("turn/start", json!({"turn": 1}))
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool-workflow/run-start",
            json!({"runId": "run-1", "name": "audit"})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool-workflow/agent-start",
            json!({"runId": "run-1", "seq": 1, "label": "worker", "phase": "build", "childId": "child-1"})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool-workflow/agent-start",
            json!({"runId": "run-1", "seq": 2, "label": "reviewer", "childId": "child-2"})
        )
    ));
    assert!(!apply_event(
        &mut session,
        &event(
            "tool-workflow/agent-start",
            json!({"runId": "run-1", "seq": 1, "label": "worker", "childId": "child-1"})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool-workflow/agent-end",
            json!({"runId": "run-1", "seq": 1, "outcome": "completed"})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool-workflow/agent-end",
            json!({"runId": "run-1", "seq": 2, "outcome": "failed"})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool-workflow/run-end",
            json!({"runId": "run-1", "stopReason": "error"})
        )
    ));
    let runs: Vec<_> = session
        .turns
        .iter()
        .flat_map(|turn| &turn.items)
        .filter_map(|item| match item {
            Item::WorkflowRun { run } => Some(run),
            _ => None,
        })
        .collect();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].name, "audit");
    assert_eq!(
        runs[0].status,
        super::super::session::WorkflowRunStatus::Failed
    );
    assert_eq!(runs[0].members.len(), 2);
    assert_eq!(runs[0].members[0].phase.as_deref(), Some("build"));
    assert_eq!(runs[0].members[1].phase, None);
}

#[test]
fn interrupted_turn_marks_open_workflow_interrupted() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut session = Session::new("s", "/work");
    apply_event(&mut session, &event("turn/start", json!({"turn": 1})));
    apply_event(
        &mut session,
        &event(
            "tool-workflow/run-start",
            json!({"runId": "run-9", "name": "audit"}),
        ),
    );
    apply_event(
        &mut session,
        &event(
            "tool-workflow/agent-start",
            json!({"runId": "run-9", "seq": 1, "label": "worker", "childId": "child-1"}),
        ),
    );
    apply_event(
        &mut session,
        &event(
            "turn/end",
            json!({"turn": 1, "reason": {"kind": "interrupted"}}),
        ),
    );
    let run = session.turns[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::WorkflowRun { run } => Some(run),
            _ => None,
        })
        .expect("workflow run");
    assert_eq!(run.status.label(), "interrupted");
    assert_eq!(run.members[0].status.label(), "interrupted");
    crate::i18n::set_locale("");
}

#[test]
fn a_turn_builds_user_assistant_and_tool_rows() {
    let mut session = Session::new("s", "/work");
    assert!(apply_event(
        &mut session,
        &event("turn/start", json!({"turn": 1}))
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "user/message",
            json!({"turn": 1, "id": "m1", "source": {"kind": "user"},
                   "content": [{"type": "text", "text": "Fix the stream"}]})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool/call",
            json!({"turn": 1, "step": 1, "callId": "c1", "name": "read",
                   "arguments": "{\"path\":\"a.rs\"}"})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "tool/result",
            json!({"turn": 1, "step": 1,
                   "message": {"role": "tool", "toolCallId": "c1",
                               "content": [{"type": "text", "text": "fn main() {}"}]}})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "assistant/message",
            json!({"turn": 1, "step": 1,
                   "message": {"role": "assistant",
                               "content": [{"type": "reasoning", "text": "Hm"},
                                           {"type": "text", "text": "Found it."}]},
                   "usage": {"inputTokens": 10, "outputTokens": 4}})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "turn/end",
            json!({"turn": 1, "reason": {"kind": "completed"}})
        )
    ));

    assert_eq!(session.title, "Fix the stream");
    assert_eq!(session.turns.len(), 1);
    let turn = &session.turns[0];
    assert_eq!(turn.status, TurnStatus::Completed);
    assert!(matches!(&turn.items[0], Item::User { text, .. } if text == "Fix the stream"));
    assert!(matches!(
        &turn.items[1],
        Item::Tool {
            status: ToolStatus::Ok,
            ..
        }
    ));
    assert!(matches!(&turn.items[2], Item::Assistant { text, .. } if text == "Found it."));
    assert_eq!(session.status, RunStatus::Idle);
    assert_eq!(session.usage.input + session.usage.output, 14);
}

#[test]
fn a_failed_turn_surfaces_its_message() {
    let mut session = Session::new("s", "/work");
    apply_event(&mut session, &event("turn/start", json!({"turn": 1})));
    apply_event(
        &mut session,
        &event(
            "turn/end",
            json!({"turn": 1,
                   "reason": {"kind": "error",
                              "error": {"code": "UNKNOWN", "message": "directory does not exist"}}}),
        ),
    );
    let turn = &session.turns[0];
    assert!(
        matches!(&turn.status, TurnStatus::Error(message) if message == "directory does not exist")
    );
    assert!(matches!(
        &turn.items[0],
        Item::Notice {
            level: NoticeLevel::Error,
            ..
        }
    ));
}

#[test]
fn a_command_after_turn_end_keeps_running_until_done() {
    let mut session = Session::new("s", "/work");
    apply_event(&mut session, &event("turn/start", json!({"turn": 1})));
    apply_event(
        &mut session,
        &event(
            "turn/end",
            json!({"turn": 1,
                   "reason": {"kind": "error",
                              "error": {"code": "UNKNOWN", "message": "directory does not exist"}}}),
        ),
    );
    assert_eq!(session.status, RunStatus::Idle);
    assert!(apply_event(
        &mut session,
        &event("command/run", json!({"name": "goal", "args": " pause"}))
    ));
    assert_eq!(session.status, RunStatus::Running);
    assert_eq!(session.turns[0].running_commands, 1);
    assert!(apply_event(
        &mut session,
        &event(
            "command/done",
            json!({"kind": "success", "text": "Goal paused"})
        )
    ));
    assert_eq!(session.status, RunStatus::Idle);
    assert_eq!(session.turns[0].running_commands, 0);
}

#[test]
fn synthetic_user_context_is_not_chat() {
    let mut session = Session::new("s", "/work");
    apply_event(&mut session, &event("turn/start", json!({"turn": 1})));
    apply_event(
        &mut session,
        &event(
            "user/message",
            json!({"turn": 1, "id": "m1", "source": {"kind": "system-prompt"},
                   "content": [{"type": "text", "text": "AGENTS.md"}]}),
        ),
    );
    assert!(session.turns[0].items.is_empty());
    assert!(session.title.is_empty());
}

#[test]
fn todo_writes_replace_the_whole_list() {
    let mut session = Session::new("s", "/work");
    assert!(apply_event(
        &mut session,
        &event(
            "todo/write",
            json!({"todos": [
                {"content": "Read the code", "status": "completed"},
                {"content": "Fix the stream", "status": "in_progress"},
                {"content": "Run tests", "status": "pending"}
            ]})
        )
    ));
    assert_eq!(session.todos.len(), 3);
    assert_eq!(
        session.todos[1].status,
        super::super::session::TodoStatus::InProgress
    );
    assert!(apply_event(
        &mut session,
        &event("todo/write", json!({"todos": []}))
    ));
    assert!(session.todos.is_empty());
}

#[test]
fn action_card_decisions_are_recorded_by_card_id() {
    let mut session = Session::new("s", "/work");
    assert!(apply_event(
        &mut session,
        &event(
            "action-cards/decision",
            json!({"cardId": "m1", "action": "enable_official_plugin", "phase": "enabled"})
        )
    ));
    assert_eq!(session.card_decisions["m1"].phase, "enabled");
    assert!(apply_event(
        &mut session,
        &event(
            "action-cards/decision",
            json!({"cardId": "m2", "action": "enable_official_plugin", "phase": "failed",
                   "data": {"errorCode": "install-failed"}})
        )
    ));
    assert_eq!(
        session.card_decisions["m2"].error.as_deref(),
        Some("install-failed")
    );
}

#[test]
fn sidechat_records_fold_in_creation_order() {
    let mut session = Session::new("s1", "/work");
    assert!(apply_event(
        &mut session,
        &event(
            "plugin:client-ui-sidechat/forked",
            json!({"sourceId": "s1", "childId": "child-a", "childCreatedAt": 111})
        )
    ));
    assert!(apply_event(
        &mut session,
        &event(
            "plugin:client-ui-sidechat/forked",
            json!({"sourceId": "s1", "childId": "child-b", "childCreatedAt": 222})
        )
    ));
    assert_eq!(
        session.side_children,
        vec![
            super::super::session::SideChild {
                id: "child-a".to_string(),
                created_at: 111,
            },
            super::super::session::SideChild {
                id: "child-b".to_string(),
                created_at: 222,
            },
        ]
    );
    // A duplicate record for the same child changes nothing.
    assert!(!apply_event(
        &mut session,
        &event(
            "plugin:client-ui-sidechat/forked",
            json!({"sourceId": "s1", "childId": "child-a", "childCreatedAt": 999})
        )
    ));
    assert_eq!(session.side_children.len(), 2);
    assert_eq!(session.side_children[0].created_at, 111);
}

#[test]
fn sidechat_records_from_an_ancestor_do_not_list_on_the_fork() {
    // A fork inherits its parent's log: the inherited records name the
    // parent as source, so the fork's own list stays empty (the subtle
    // projection rule in projection.ts).
    let mut fork = Session::new("s2", "/work");
    assert!(!apply_event(
        &mut fork,
        &event(
            "plugin:client-ui-sidechat/forked",
            json!({"sourceId": "s1", "childId": "child-a", "childCreatedAt": 111})
        )
    ));
    assert!(fork.side_children.is_empty());
}

#[test]
fn sidechat_children_skips_malformed_records() {
    let records = vec![
        json!({"sourceId": "s1", "childId": "ok", "childCreatedAt": 5}),
        json!({"sourceId": "", "childId": "x", "childCreatedAt": 5}),
        json!({"sourceId": "s1", "childId": "", "childCreatedAt": 5}),
        json!({"sourceId": "s1", "childId": "x"}),
        json!({"sourceId": "s1", "childId": "x", "childCreatedAt": "soon"}),
        json!({"sourceId": "s1", "childId": "x", "childCreatedAt": 5, "extra": true}),
        json!({"sourceId": "other", "childId": "x", "childCreatedAt": 5}),
        json!({"sourceId": "s1", "childId": "ok", "childCreatedAt": 6}),
        Value::Null,
    ];
    assert_eq!(
        sidechat_children(&records, "s1"),
        vec![super::super::session::SideChild {
            id: "ok".to_string(),
            created_at: 5,
        }]
    );
}
