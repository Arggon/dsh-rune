use super::*;

fn line(text: impl Into<String>) -> Item {
    Item::User {
        id: "fixture-user".into(),
        text: text.into(),
    }
}

fn assistant(text: impl Into<String>, reasoning: Option<&str>, at_ms: u64) -> Item {
    Item::Assistant {
        id: format!("assistant-{at_ms}"),
        text: text.into(),
        reasoning: reasoning.map(str::to_string),
        interrupted: false,
        at_ms,
    }
}

fn tool(
    name: &str,
    call_id: &str,
    arguments: &str,
    status: ToolStatus,
    result: Option<&str>,
) -> Item {
    Item::Tool {
        call_id: call_id.into(),
        name: name.into(),
        arguments: arguments.into(),
        status,
        result: result.map(str::to_string),
        error: None,
        started_ms: None,
        finished_ms: None,
        sub_calls: Vec::new(),
    }
}

/// A session whose first turn ends with a completed workflow run.
pub fn workflow_run() -> Session {
    let at = 1_796_765_926_000;
    let mut session = Session {
        id: "session-fixture-workflow".into(),
        title: "Audit the session store".into(),
        workspace: "/work/lumen".into(),
        status: RunStatus::Idle,
        route: Some(Route {
            provider: "deepseek-official".into(),
            model: "deepseek-flash".into(),
            effort: Some("high".into()),
        }),
        ..Session::default()
    };
    session.turns = vec![Turn {
        index: 1,
        status: TurnStatus::Completed,
        started_at: at,
        ended_at: Some(at + 30_000),
        prompt: Some("Run the audit workflow".into()),
        items: vec![
            line("Run the audit workflow"),
            Item::WorkflowRun {
                run: WorkflowRun {
                    run_id: "run-audit".into(),
                    name: "audit".into(),
                    status: WorkflowRunStatus::Completed,
                    members: vec![
                        WorkflowMember {
                            seq: 1,
                            label: "scan-store".into(),
                            phase: Some("collect".into()),
                            child_id: "child-1".into(),
                            status: WorkflowRunStatus::Completed,
                        },
                        WorkflowMember {
                            seq: 2,
                            label: "check-indexes".into(),
                            phase: Some("collect".into()),
                            child_id: "child-2".into(),
                            status: WorkflowRunStatus::Completed,
                        },
                        WorkflowMember {
                            seq: 3,
                            label: "summarize".into(),
                            phase: Some("report".into()),
                            child_id: "child-3".into(),
                            status: WorkflowRunStatus::Failed,
                        },
                    ],
                },
            },
            assistant(
                "The audit collected both stores; the summary agent failed.",
                None,
                at + 20_000,
            ),
        ],
        ..Turn::default()
    }];
    session
}

/// A finished session with a two-turn review.
pub fn chat() -> Session {
    let at = 1_796_765_926_000;
    let mut session = Session {
        id: "session-fixture-chat".into(),
        title: "Fix flaky reconnect in the event stream".into(),
        workspace: "/work/lumen".into(),
        status: RunStatus::Idle,
        route: Some(Route {
            provider: "deepseek-official".into(),
            model: "deepseek-flash".into(),
            effort: Some("high".into()),
        }),
        permission: Some("workspace-write".into()),
        sandbox: Some("workspace-write".into()),
        plan: false,
        seq: 42,
        usage: Usage {
            input: 64_200,
            output: 3_860,
            total: Some(68_060),
        },
        updated_at: at + 96_000,
        ..Session::default()
    };

    let first = Turn {
        index: 1,
        step: 2,
        status: TurnStatus::Completed,
        started_at: at,
        ended_at: Some(at + 44_000),
        end_seq: Some(1),
        prompt: Some("The event stream drops after the laptop sleeps, and the sidebar stops updating until I reload. Can you find out why and fix it?".into()),
        items: vec![
            line(
                "The event stream drops after the laptop sleeps, and the sidebar stops updating \
                 until I reload. Can you find out why and fix it?",
            ),
            tool(
                "read",
                "call-1",
                r#"{"path":"packages/app/src/event-stream.ts"}"#,
                ToolStatus::Ok,
                Some(
                    "export function watch(stream: EventStream, onEvent: (event: Event) => void) {\n  \
                     stream.addEventListener('message', (message) => onEvent(parse(message)))\n  \
                     stream.addEventListener('error', () => reconnect())\n}",
                ),
            ),
            assistant(
                "The client opens the stream once and only reconnects on an `error` event. A \
                 half-open TCP connection after sleep never delivers one, so the sidebar waits \
                 forever.\n\n\
                 The fix is a silence watchdog: if no event or heartbeat arrives for **25 seconds**, \
                 close the stream and reconnect with backoff.",
                Some(
                    "Read the stream setup first, then check what the reconnect actually listens for. \
                     The heartbeat interval matters: if the server sends every 10s, silence past 25s is \
                     unambiguous.",
                ),
                at + 6_000,
            ),
            tool(
                "edit",
                "call-2",
                r#"{"path":"packages/app/src/event-stream.ts","edits":1}"#,
                ToolStatus::Ok,
                Some("Updated 1 file · added 18 lines, removed 4"),
            ),
            tool(
                "bash",
                "call-3",
                r#"{"command":"pnpm test event-stream"}"#,
                ToolStatus::Ok,
                Some("12 tests passed in 410ms"),
            ),
            assistant(
                "Added `watchdog.ts` and wired it into the stream. The tests cover sleep, a dropped \
                 heartbeat, and a normal reconnect.\n\n\
                 One follow-up: the reconnect path should clear its timer on `close`, otherwise a \
                 manual disconnect leaves a stray wake-up.",
                None,
                at + 41_000,
            ),
        ],
        ..Turn::default()
    };

    let second = Turn {
        index: 2,
        step: 1,
        status: TurnStatus::Completed,
        started_at: at + 64_000,
        ended_at: Some(at + 96_000),
        end_seq: Some(7),
        prompt: Some("Good. Add a regression test for the half-open case.".into()),
        items: vec![
            line("Good. Add a regression test for the half-open case."),
            assistant(
                "Done. The new test drives the stream without an error event and asserts that the \
                 watcher reconnects once after 25 seconds:\n\n\
                 ```ts\n\
                 it('reconnects after a silent half-open connection', () => {\n  \
                 const stream = fakeStream()\n  \
                 const watcher = watch(stream, onEvent)\n  \
                 advance(24_999)\n  \
                 expect(watcher.reconnects).toBe(0)\n  \
                 advance(1)\n  \
                 expect(watcher.reconnects).toBe(1)\n\
                 })\n\
                 ```\n\n\
                 `pnpm test event-stream` now reports 13 passing.",
                Some("Reuse the fake clock from the reconnect suite so the test does not sleep."),
                at + 88_000,
            ),
        ],
        ..Turn::default()
    };

    session.turns = vec![first, second];
    session
        .trajectory
        .push("turn/start", at, &serde_json::json!({"turn": 1}));
    session.trajectory.push(
        "step/start",
        at + 120,
        &serde_json::json!({"turn": 1, "step": 1}),
    );
    session.trajectory.push("tool/call", at + 900, &serde_json::json!({"turn": 1, "step": 1, "callId": "call-1", "name": "read", "arguments": "{\"path\":\"packages/app/src/event-stream.ts\"}"}));
    session.trajectory.push("tool/result", at + 1_350, &serde_json::json!({"turn": 1, "step": 1, "message": {"role": "tool", "toolCallId": "call-1", "content": [{"type": "text", "text": "event-stream.ts"}]}}));
    session.trajectory.push(
        "step/end",
        at + 7_400,
        &serde_json::json!({"turn": 1, "step": 1}),
    );
    session.trajectory.push(
        "step/start",
        at + 7_600,
        &serde_json::json!({"turn": 1, "step": 2}),
    );
    session.trajectory.push("tool/call", at + 8_100, &serde_json::json!({"turn": 1, "step": 2, "callId": "call-2", "name": "edit", "arguments": "{\"path\":\"packages/app/src/event-stream.ts\",\"edits\":1}"}));
    session.trajectory.push("tool/result", at + 8_600, &serde_json::json!({"turn": 1, "step": 2, "message": {"role": "tool", "toolCallId": "call-2", "content": [{"type": "text", "text": "Updated 1 file"}]}}));
    session.trajectory.push("tool/call", at + 9_000, &serde_json::json!({"turn": 1, "step": 2, "callId": "call-3", "name": "bash", "arguments": "{\"command\":\"pnpm test event-stream\"}"}));
    session.trajectory.push("tool/result", at + 41_000, &serde_json::json!({"turn": 1, "step": 2, "message": {"role": "tool", "toolCallId": "call-3", "content": [{"type": "text", "text": "12 tests passed"}]}}));
    session.trajectory.push(
        "step/end",
        at + 41_500,
        &serde_json::json!({"turn": 1, "step": 2}),
    );
    session.trajectory.push(
        "turn/end",
        at + 44_000,
        &serde_json::json!({"turn": 1, "reason": {"kind": "completed"}}),
    );
    session
        .trajectory
        .push("turn/start", at + 64_000, &serde_json::json!({"turn": 2}));
    session.trajectory.push(
        "step/start",
        at + 64_120,
        &serde_json::json!({"turn": 2, "step": 1}),
    );
    session.trajectory.push(
        "step/end",
        at + 88_000,
        &serde_json::json!({"turn": 2, "step": 1}),
    );
    session.trajectory.push(
        "turn/end",
        at + 96_000,
        &serde_json::json!({"turn": 2, "reason": {"kind": "completed"}}),
    );
    session
}

/// A session with an open turn and one tool still executing.
pub fn working() -> Session {
    let mut session = chat();
    session.title = "Profile the frame loop".into();
    session.status = RunStatus::Running;
    session.updated_at += 120_000;
    session.turns.truncate(1);
    let turn = &mut session.turns[0];
    turn.status = TurnStatus::Running;
    turn.ended_at = None;
    turn.items
        .retain(|item| matches!(item, Item::User { .. } | Item::Assistant { .. }));
    turn.items = vec![
        line(
            "The transcript stutters when a long session scrolls past the fold. Can you profile it?",
        ),
        assistant(
            "I'll start with the commit path: the frame profile will show whether the time is in \
             layout, paint, or the rows that never draw.",
            Some("Check the frame loop before changing any layout code."),
            turn.started_at + 4_000,
        ),
        tool(
            "bash",
            "call-running",
            r#"{"command":"cargo run --profile perf -- --profile frame"}"#,
            ToolStatus::Running,
            None,
        ),
    ];
    let started_at = turn.started_at;
    session.trajectory = Default::default();
    session
        .trajectory
        .push("turn/start", started_at, &serde_json::json!({"turn": 1}));
    session.trajectory.push(
        "step/start",
        started_at + 120,
        &serde_json::json!({"turn": 1, "step": 1}),
    );
    session.trajectory.push("tool/call", started_at + 5_000, &serde_json::json!({"turn": 1, "step": 1, "callId": "call-running", "name": "bash", "arguments": "{\"command\":\"cargo run --profile perf -- --profile frame\"}"}));
    session
}

/// A running session whose current step is streaming provisional text.
pub fn streaming() -> Session {
    use crate::model::provisional::{AssistantChunk, AssistantStreamFrame, apply_frame};
    let mut session = working();
    let attempt = "session-fixture-streaming:2";
    apply_frame(
        &mut session.provisional,
        &AssistantStreamFrame::Start {
            attempt_id: attempt.into(),
            revision: 1,
            started_after_seq: 41,
            turn: 1,
            step: 2,
        },
    );
    let chunks = [
        AssistantChunk::BlockStart {
            block_index: 0,
            block_type: "reasoning".into(),
        },
        AssistantChunk::ReasoningDelta {
            block_index: 0,
            text: "Profile first, then stream the reply so progress shows before the step settles. The layout pass dominates the frame, so the timeline rebuild is the first thing to trim before touching anything else."
                .into(),
        },
        AssistantChunk::BlockStart {
            block_index: 1,
            block_type: "text".into(),
        },
        AssistantChunk::TextDelta {
            block_index: 1,
            text: "The profile is in: layout owns most of the frame time, "
                .into(),
        },
        AssistantChunk::TextDelta {
            block_index: 1,
            text: "and rows below the fold never paint, so the next pass trims the timeline rebuild and keeps the transcript scroll stable while the reply streams in."
                .into(),
        },
    ];
    for (index, chunk) in chunks.into_iter().enumerate() {
        apply_frame(
            &mut session.provisional,
            &AssistantStreamFrame::Chunk {
                attempt_id: attempt.into(),
                revision: index as u64 + 2,
                index: index as u64,
                chunk,
            },
        );
    }
    session
}

/// One finished turn for a top-aligned review snapshot.
pub fn review() -> Session {
    let mut session = chat();
    session.turns.truncate(1);
    session.trajectory.turns.truncate(1);
    session.title = "Add a regression test for the half-open stream".into();
    session
}

/// A finished session with write/edit hunks for the Review scene.
pub fn review_session() -> Session {
    let mut session = review();
    let meta = serde_json::json!({
        "diffs": [
            {
                "path": "packages/app/src/event-stream.ts",
                "oldText": "stream.addEventListener('error', () => reconnect())\n}",
                "newText": "stream.addEventListener('error', () => reconnect())\n  armWatchdog(stream, 25_000)\n}"
            },
            {
                "path": "packages/app/src/watchdog.ts",
                "oldText": null,
                "newText": "import type { EventStream } from './event-stream'\n\nexport function armWatchdog(stream: EventStream, quietMs: number) {\n  let timer = setTimeout(() => reconnect(stream), quietMs)\n  stream.onEvent(() => timer.refresh())\n}"
            }
        ]
    });
    session.review.add_meta(&meta);
    session.title = "Fix flaky reconnect in the event stream".into();
    session
}

/// A finished session with a two-step turn, a tool call, and host records.
pub fn trajectory_session() -> Session {
    let mut session = chat();
    session.trajectory = Default::default();
    let t0 = 1_796_765_200_000_u64;
    session
        .trajectory
        .push("turn/start", t0, &serde_json::json!({"turn": 1}));
    session.trajectory.push(
        "step/start",
        t0 + 120,
        &serde_json::json!({"turn": 1, "step": 1}),
    );
    session.trajectory.push(
        "assistant/message",
        t0 + 7_400,
        &serde_json::json!({"turn": 1, "step": 1,
            "usage": {"inputTokens": 22_778, "outputTokens": 806, "totalTokens": 23_584}}),
    );
    session.trajectory.push(
        "tool/call",
        t0 + 900,
        &serde_json::json!({"turn": 1, "step": 1, "callId": "call-read-1", "name": "read",
            "arguments": "{\"file_path\":\"packages/app/src/event-stream.ts\"}"}),
    );
    session.trajectory.push(
        "tool/result",
        t0 + 1_350,
        &serde_json::json!({"turn": 1, "step": 1,
            "message": {"role": "tool", "toolCallId": "call-read-1", "content": [{"type": "text", "text": "apps\ndocs\nnative\npackages"}]}}),
    );
    session.trajectory.push(
        "step/end",
        t0 + 7_400,
        &serde_json::json!({"turn": 1, "step": 1}),
    );
    session.trajectory.push(
        "step/start",
        t0 + 7_600,
        &serde_json::json!({"turn": 1, "step": 2}),
    );
    session.trajectory.push(
        "tool/call",
        t0 + 8_100,
        &serde_json::json!({"turn": 1, "step": 2, "callId": "call-edit-1", "name": "edit",
            "arguments": "{\"file_path\":\"packages/app/src/event-stream.ts\"}"}),
    );
    session.trajectory.push(
        "tool/result",
        t0 + 10_900,
        &serde_json::json!({"turn": 1, "step": 2,
            "message": {"role": "tool", "toolCallId": "call-edit-1", "content": []}}),
    );
    session.trajectory.push(
        "assistant/message",
        t0 + 16_200,
        &serde_json::json!({"turn": 1, "step": 2,
            "usage": {"inputTokens": 2_439, "outputTokens": 1_192, "totalTokens": 26_287,
            "cacheReadTokens": 22_656}}),
    );
    session.trajectory.push(
        "step/end",
        t0 + 16_400,
        &serde_json::json!({"turn": 1, "step": 2}),
    );
    session.trajectory.push(
        "turn/end",
        t0 + 16_600,
        &serde_json::json!({"turn": 1, "reason": {"kind": "completed"}}),
    );
    session.trajectory.push(
        "goal/change",
        t0 + 200,
        &serde_json::json!({"operation": "create",
            "goal": {"id": "goal-1", "objective": "Fix the flaky event-stream reconnect and cover it with a regression test.",
            "phase": "active"}}),
    );
    session.trajectory.push(
        "plugin:timeline/report",
        t0 + 16_500,
        &serde_json::json!({"report": {"id": "report-1", "level": 0, "start": t0 + 120,
            "end": t0 + 16_600, "toolCount": 6, "workMs": 16_480,
            "summary": {"progress": [
                "The client only reconnects on an error event; a half-open stream never fires one.",
                "Added a 25-second silence watchdog and covered sleep, dropped heartbeat, and reconnect."
            ]}}}),
    );
    session.trajectory.push(
        "subagent/catalog",
        t0 + 300,
        &serde_json::json!({"childId": "child-1", "childCreatedAt": t0 + 300,
            "mode": "continuable", "label": "Map the stream transport", "name": "stream-scout"}),
    );
    session.trajectory.push(
        "team/task",
        t0 + 400,
        &serde_json::json!({"task": {"id": "task-1", "revision": 2,
            "subject": "Add the silence watchdog", "status": "completed", "owner": "stream-scout"}}),
    );
    session.trajectory.push(
        "job/registered",
        t0 + 1_000,
        &serde_json::json!({"jobId": "bash-1", "kind": "bash",
            "label": "pnpm test event-stream", "startedAt": t0 + 1_000}),
    );
    session.trajectory.push(
        "job/settled",
        t0 + 3_900,
        &serde_json::json!({"jobId": "bash-1", "finishedAt": t0 + 3_900,
            "status": "completed", "detail": "exit code: 0"}),
    );
    for (kind, summary) in [
        ("turn/start", "turn 1"),
        ("step/start", "turn 1 · step 1"),
        ("tool/call", "read · event-stream.ts"),
        ("tool/result", "tool result"),
        (
            "assistant/message",
            "The stream never reconnects after sleep…",
        ),
    ] {
        session.push_log(crate::model::session::LogEntry {
            time: t0 + 500,
            kind: kind.into(),
            summary: summary.into(),
        });
    }
    session.title = "Fix the flaky event-stream reconnect".into();
    session
}

/// A session whose `run_code` call dispatched nested PTC sub-calls, folded through the reducer.
pub fn ptc_session() -> Session {
    let mut session = Session::default();
    let t0 = 1_796_765_926_000_u64;
    let mut seq = 0;
    let mut apply = |session: &mut Session, kind: &str, at: u64, data: serde_json::Value| {
        seq += 1;
        crate::model::events::apply_event(
            session,
            &serde_json::json!({"type": kind, "seq": seq, "time": at, "data": data}),
        );
    };
    apply(
        &mut session,
        "tool/call",
        t0,
        serde_json::json!({"turn": 1, "step": 1, "callId": "call-run-1", "name": "run_code", "arguments": "{\"code\":\"await tools.read({path:'a.ts'})\"}"}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch-start",
        t0 + 200,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1", "subCallId": "call-run-1:ptc:0", "name": "read", "arguments": {"path": "a.ts"}}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch",
        t0 + 700,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1", "subCallId": "call-run-1:ptc:0", "name": "read", "arguments": {"path": "a.ts"}, "isError": false, "content": [{"type": "text", "text": "export const x = 1"}]}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch-start",
        t0 + 800,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1", "subCallId": "call-run-1:ptc:1", "name": "bash", "arguments": {"command": "cargo test"}}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch",
        t0 + 1_500,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1", "subCallId": "call-run-1:ptc:1", "name": "bash", "arguments": {"command": "cargo test"}, "isError": true, "content": [], "error": {"name": "ExitError", "code": "exit_1", "reason": "exit code: 1"}}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch-start",
        t0 + 1_600,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1", "subCallId": "call-run-1:ptc:2", "name": "run_code", "arguments": {"code": "return tools.grep({pattern:'x'})"}}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch-start",
        t0 + 1_700,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1:ptc:2", "subCallId": "call-run-1:ptc:2:ptc:0", "name": "grep", "arguments": {"pattern": "x"}}),
    );
    apply(
        &mut session,
        "tool/ptc-dispatch",
        t0 + 1_900,
        serde_json::json!({"rootCallId": "call-run-1", "parentCallId": "call-run-1:ptc:2", "subCallId": "call-run-1:ptc:2:ptc:0", "name": "grep", "arguments": {"pattern": "x"}, "isError": false, "content": [{"type": "text", "text": "2 matches"}]}),
    );
    apply(
        &mut session,
        "tool/result",
        t0 + 2_100,
        serde_json::json!({"turn": 1, "step": 1, "message": {"role": "tool", "toolCallId": "call-run-1", "content": [{"type": "text", "text": "done"}]}}),
    );
    session.id = "session-fixture-ptc".into();
    session.title = "Programmatic tool calling fixture".into();
    session.workspace = "/work/lumen".into();
    session
}
