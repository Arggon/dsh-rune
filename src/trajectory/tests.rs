use serde_json::{Value, json};

use super::*;

/// A completed turn with two steps: a successful tool and a failed one, plus usage.
fn completed_turn() -> Trajectory {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 1_000, &json!({"turn": 1}));
    trajectory.push("step/start", 1_100, &json!({"turn": 1, "step": 1}));
    trajectory.push(
        "tool/call",
        1_200,
        &json!({
            "turn": 1,
            "step": 1,
            "callId": "call_a",
            "name": "bash",
            "arguments": "{\"command\":\"ls -la\"}",
        }),
    );
    trajectory.push(
        "assistant/message",
        1_250,
        &json!({
            "turn": 1,
            "step": 1,
            "usage": {"inputTokens": 100, "outputTokens": 20, "totalTokens": 180, "cacheReadTokens": 60},
            "message": {"role": "assistant", "content": "ok"},
        }),
    );
    trajectory.push(
        "tool/result",
        1_300,
        &json!({
            "turn": 1,
            "step": 1,
            "message": {"role": "tool", "toolCallId": "call_a", "isError": false},
        }),
    );
    trajectory.push("step/end", 1_400, &json!({"turn": 1, "step": 1}));
    trajectory.push("step/start", 1_500, &json!({"turn": 1, "step": 2}));
    trajectory.push(
        "tool/call",
        1_600,
        &json!({
            "turn": 1,
            "step": 2,
            "callId": "call_b",
            "name": "read",
            "arguments": "{\"path\":\"Cargo.toml\"}",
        }),
    );
    trajectory.push(
        "tool/result",
        1_700,
        &json!({
            "turn": 1,
            "step": 2,
            "message": {"role": "tool", "toolCallId": "call_b", "isError": true},
            "error": {"name": "ToolError", "code": "READ_FAILED"},
        }),
    );
    trajectory.push(
        "assistant/message",
        1_750,
        &json!({
            "turn": 1,
            "step": 2,
            "usage": {"inputTokens": 50, "outputTokens": 10},
            "message": {"role": "assistant", "content": "failed"},
        }),
    );
    trajectory.push("step/end", 1_800, &json!({"turn": 1, "step": 2}));
    trajectory.push(
        "turn/end",
        2_000,
        &json!({"turn": 1, "reason": {"kind": "completed"}}),
    );
    trajectory
}

fn report(id: &str, level: u64, start: u64, end: u64, tools: u64, progress: &[&str]) -> Value {
    json!({
        "version": 1,
        "sessionId": "session-x",
        "report": {
            "id": id,
            "level": level,
            "start": start,
            "end": end,
            "policy": "[900000,4,4]",
            "children": [],
            "source": "model",
            "toolCount": tools,
            "covered": tools,
            "contextSeq": 1,
            "workMs": end - start,
            "ranges": [[start, end]],
            "summary": {"progress": progress},
        },
    })
}

#[test]
fn turn_steps_tools_and_usage_aggregate() {
    let trajectory = completed_turn();
    assert_eq!(trajectory.turns.len(), 1);
    let turn = &trajectory.turns[0];
    assert_eq!(turn.status, StepStatus::Completed);
    assert_eq!(turn.finished_ms, Some(2_000));
    assert_eq!(turn.steps.len(), 2);

    let first = &turn.steps[0];
    assert_eq!(first.turn, 1);
    assert_eq!(first.step, 1);
    assert_eq!(first.status, StepStatus::Completed);
    assert_eq!(first.finished_ms, Some(1_400));
    assert_eq!(
        first.usage,
        UsageRecord {
            input: 100,
            output: 20,
            cache_read: 60,
            total: 180,
        }
    );
    assert_eq!(first.tools.len(), 1);
    let tool = &first.tools[0];
    assert_eq!(tool.call_id, "call_a");
    assert_eq!(tool.name, "bash");
    assert_eq!(tool.summary, "{\"command\":\"ls -la\"}");
    assert_eq!(tool.started_ms, 1_200);
    assert_eq!(tool.finished_ms, Some(1_300));
    assert!(tool.ok);

    let second = &turn.steps[1];
    assert_eq!(
        second.usage,
        UsageRecord {
            input: 50,
            output: 10,
            cache_read: 0,
            total: 60,
        }
    );
    assert_eq!(second.tools[0].finished_ms, Some(1_700));
    assert!(!second.tools[0].ok);

    let statistics = trajectory.statistics();
    assert_eq!(statistics.steps, 2);
    assert_eq!(statistics.tools, 2);
    assert_eq!(statistics.input, 150);
    assert_eq!(statistics.output, 30);
    assert_eq!(statistics.cache_read, 60);
    assert_eq!(statistics.wall_ms, 1_000);
    assert_eq!(statistics.tool_ms, 200);
    assert_eq!(
        statistics.turns,
        vec![TurnStats {
            turn: 1,
            steps: 2,
            tools: 2,
            input: 150,
            output: 30,
            cache_read: 60,
            wall_ms: 1_000,
            tool_ms: 200,
        }]
    );
}

#[test]
fn turn_end_marks_failure_without_touching_steps() {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 10, &json!({"turn": 1}));
    trajectory.push("step/start", 20, &json!({"turn": 1, "step": 1}));
    trajectory.push(
        "turn/end",
        30,
        &json!({"turn": 1, "reason": {"kind": "interrupted"}}),
    );
    assert_eq!(trajectory.turns[0].status, StepStatus::Interrupted);
    assert_eq!(trajectory.turns[0].steps[0].status, StepStatus::Running);
    assert_eq!(trajectory.turns[0].steps[0].finished_ms, None);

    trajectory.push("turn/start", 40, &json!({"turn": 2}));
    trajectory.push(
        "turn/end",
        50,
        &json!({"turn": 2, "reason": {"kind": "max-tokens"}}),
    );
    assert_eq!(trajectory.turns[1].status, StepStatus::Failed);
}

#[test]
fn usage_replaces_and_falls_back_to_input_plus_output() {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 1, &json!({"turn": 1}));
    trajectory.push("step/start", 2, &json!({"turn": 1, "step": 1}));
    trajectory.push(
        "assistant/message",
        3,
        &json!({"turn": 1, "step": 1, "usage": {"inputTokens": 10, "outputTokens": 5}}),
    );
    assert_eq!(
        trajectory.turns[0].steps[0].usage,
        UsageRecord {
            input: 10,
            output: 5,
            cache_read: 0,
            total: 15,
        }
    );
    trajectory.push(
        "assistant/message",
        4,
        &json!({
            "turn": 1,
            "step": 1,
            "usage": {"inputTokens": 1, "outputTokens": 2, "cacheReadTokens": 7, "totalTokens": 10},
        }),
    );
    assert_eq!(
        trajectory.turns[0].steps[0].usage,
        UsageRecord {
            input: 1,
            output: 2,
            cache_read: 7,
            total: 10,
        }
    );
}

#[test]
fn tool_result_text_blocks_become_the_tool_output() {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 1_000, &json!({"turn": 1}));
    trajectory.push("step/start", 1_100, &json!({"turn": 1, "step": 1}));
    trajectory.push(
        "tool/call",
        1_200,
        &json!({"turn": 1, "step": 1, "callId": "c1", "name": "bash", "arguments": "{}"}),
    );
    trajectory.push(
        "tool/result",
        1_300,
        &json!({"turn": 1, "step": 1, "message": {"toolCallId": "c1", "content": [{"type": "text", "text": "apps\ndocs"}, {"type": "text", "text": "native"}]}}),
    );
    let tool = &trajectory.turns[0].steps[0].tools[0];
    assert_eq!(tool.output, "apps\ndocs\nnative");
    assert!(tool.ok);
}

#[test]
fn tool_events_fall_back_to_newest_running_step_and_ignore_unmatched_results() {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 10, &json!({"turn": 1}));
    trajectory.push("step/start", 20, &json!({"turn": 1, "step": 1}));
    trajectory.push(
        "tool/call",
        30,
        &json!({"callId": "call_a", "name": "bash", "arguments": ""}),
    );
    trajectory.push(
        "tool/call",
        40,
        &json!({"turn": 9, "step": 9, "callId": "call_b", "name": "read", "arguments": "x"}),
    );
    assert_eq!(trajectory.turns[0].steps[0].tools.len(), 2);

    trajectory.push(
        "tool/result",
        50,
        &json!({"turn": 1, "step": 1, "message": {"role": "tool", "toolCallId": "call_z", "isError": false}}),
    );
    assert_eq!(trajectory.turns[0].steps[0].tools[0].finished_ms, None);

    trajectory.push(
        "tool/result",
        60,
        &json!({
            "turn": 1,
            "step": 1,
            "message": {"role": "tool", "source": {"kind": "tool", "callId": "call_a"}, "isError": true},
        }),
    );
    let correlated = &trajectory.turns[0].steps[0].tools[0];
    assert_eq!(correlated.finished_ms, Some(60));
    assert!(!correlated.ok);
    assert_eq!(trajectory.turns[0].steps[0].tools[1].finished_ms, None);

    trajectory.push(
        "turn/end",
        70,
        &json!({"turn": 1, "reason": {"kind": "completed"}}),
    );
    trajectory.push(
        "tool/call",
        80,
        &json!({"turn": 4, "step": 4, "callId": "call_c", "name": "bash"}),
    );
    assert_eq!(trajectory.turns[0].steps[0].tools.len(), 2);
}

#[test]
fn step_start_creates_the_missing_turn() {
    let mut trajectory = Trajectory::default();
    trajectory.push("step/start", 500, &json!({"turn": 3, "step": 1}));
    assert_eq!(trajectory.turns.len(), 1);
    assert_eq!(trajectory.turns[0].turn, 3);
    assert_eq!(trajectory.turns[0].started_ms, 500);
}

#[test]
fn tool_summary_is_first_line_whitespace_collapsed_and_clipped() {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 0, &json!({"turn": 1}));
    trajectory.push("step/start", 0, &json!({"turn": 1, "step": 1}));
    trajectory.push(
        "tool/call",
        1,
        &json!({
            "turn": 1,
            "step": 1,
            "callId": "call-a",
            "name": "bash",
            "arguments": "  first\tline  \nsecond line",
        }),
    );
    trajectory.push(
        "tool/call",
        2,
        &json!({
            "turn": 1,
            "step": 1,
            "callId": "call-b",
            "name": "bash",
            "arguments": "x".repeat(130),
        }),
    );
    trajectory.push(
        "tool/call",
        3,
        &json!({
            "turn": 1,
            "step": 1,
            "callId": "call-c",
            "name": "bash",
            "arguments": {"command": "ls"},
        }),
    );
    let tools = &trajectory.turns[0].steps[0].tools;
    assert_eq!(tools[0].summary, "first line");
    assert_eq!(tools[1].summary.chars().count(), MAX_SUMMARY_CHARS);
    assert!(tools[1].summary.ends_with('…'));
    assert_eq!(tools[2].summary, "{\"command\":\"ls\"}");
}

#[test]
fn timeline_goal_subagent_task_and_job_upserts() {
    let mut trajectory = Trajectory::default();

    trajectory.push(
        "plugin:timeline/report",
        5,
        &report("report-a", 1, 100, 900, 3, &["first"]),
    );
    trajectory.push(
        "plugin:timeline/report",
        6,
        &report("report-a", 2, 100, 950, 4, &["second"]),
    );
    trajectory.push(
        "plugin:timeline/report",
        7,
        &report("report-b", 0, 10, 20, 1, &[]),
    );
    assert_eq!(trajectory.timeline.len(), 2);
    assert_eq!(trajectory.timeline[0].id, "report-a");
    assert_eq!(trajectory.timeline[0].level, 2);
    assert_eq!(trajectory.timeline[0].tools, 4);
    assert_eq!(trajectory.timeline[0].end_ms, 950);
    assert_eq!(trajectory.timeline[0].summary, vec!["second".to_string()]);
    assert_eq!(trajectory.timeline[1].id, "report-b");

    trajectory.push(
        "goal/change",
        10,
        &json!({"operation": "create", "goal": {"id": "g1", "objective": "one", "phase": "active", "revision": 1}}),
    );
    trajectory.push(
        "goal/change",
        11,
        &json!({"operation": "edit", "goal": {"id": "g1", "objective": "two", "phase": "paused", "revision": 2}}),
    );
    assert_eq!(
        trajectory.goals,
        vec![GoalRecord {
            id: "g1".to_string(),
            objective: "two".to_string(),
            phase: "paused".to_string(),
            revision: 2,
            blocked_reason: None,
        }]
    );
    trajectory.push(
        "goal/change",
        12,
        &json!({"operation": "clear", "cleared": {"id": "g1", "revision": 2}}),
    );
    assert!(trajectory.goals.is_empty());
    trajectory.push(
        "goal/change",
        13,
        &json!({"operation": "create", "goal": {"id": "g2", "objective": "three", "phase": "active", "revision": 1}}),
    );
    trajectory.push(
        "goal/change",
        13,
        &json!({"operation": "create", "goal": {"id": "g3", "objective": "blocked one", "phase": "blocked", "revision": 3, "blockedReason": {"code": "missing-credential", "message": "No route credential"}}}),
    );
    assert_eq!(
        trajectory
            .goals
            .last()
            .expect("blocked goal")
            .blocked_reason
            .as_deref(),
        Some("missing-credential: No route credential")
    );
    assert_eq!(trajectory.goals.last().expect("blocked goal").revision, 3);
    trajectory.push(
        "goal/change",
        14,
        &json!({"operation": "delete", "goal": {"id": "g3"}}),
    );
    trajectory.push(
        "goal/change",
        14,
        &json!({"operation": "delete", "goal": {"id": "g2"}}),
    );
    assert!(trajectory.goals.is_empty());

    trajectory.push(
        "subagent/catalog",
        20,
        &json!({"version": 1, "childId": "child-1", "childCreatedAt": 15, "mode": "one-shot", "label": "old"}),
    );
    trajectory.push(
        "subagent/catalog",
        21,
        &json!({"version": 3, "childId": "child-1", "childCreatedAt": 15, "mode": "continuable", "label": "new", "name": "rune-scout"}),
    );
    assert_eq!(
        trajectory.subagents,
        vec![SubagentRecord {
            id: "child-1".to_string(),
            label: "new".to_string(),
            name: "rune-scout".to_string(),
            created_ms: 15,
        }]
    );

    trajectory.push(
        "team/task",
        30,
        &json!({"version": 2, "teamId": "team", "task": {"id": "task-1", "revision": 1, "subject": "First", "status": "pending"}}),
    );
    trajectory.push(
        "team/task",
        31,
        &json!({"version": 2, "teamId": "team", "task": {"id": "task-1", "revision": 2, "subject": "Second", "status": "in_progress", "owner": "lead"}}),
    );
    assert_eq!(
        trajectory.tasks[0],
        TaskRecord {
            id: "task-1".to_string(),
            subject: "Second".to_string(),
            status: "in_progress".to_string(),
            owner: Some("lead".to_string()),
            revision: 2,
            description: String::new(),
            owner_name: None,
            blocked_by: Vec::new(),
            ready: false,
        }
    );
    trajectory.push(
        "team/task",
        32,
        &json!({"version": 2, "teamId": "team", "task": {"id": "task-1", "revision": 1, "subject": "Stale", "status": "pending"}}),
    );
    assert_eq!(trajectory.tasks[0].subject, "Second");
    assert_eq!(trajectory.tasks[0].revision, 2);
    trajectory.push(
        "team/task",
        33,
        &json!({"version": 2, "teamId": "team", "task": {"id": "task-2", "revision": 1, "subject": "Third", "status": "pending", "ownerId": "session-1", "ownerName": "rune-scout"}}),
    );
    assert_eq!(trajectory.tasks[1].owner.as_deref(), Some("rune-scout"));
    assert_eq!(
        trajectory.tasks[1].owner_name.as_deref(),
        Some("rune-scout")
    );
    assert!(trajectory.tasks[1].ready);
    trajectory.push(
        "team/task",
        34,
        &json!({"version": 2, "teamId": "team", "task": {"id": "task-3", "revision": 1, "subject": "Blocked", "description": "wait for first", "status": "pending", "blockedBy": ["task-1"]}}),
    );
    let blocked = trajectory
        .tasks
        .iter()
        .find(|task| task.id == "task-3")
        .expect("blocked task");
    assert_eq!(blocked.description, "wait for first");
    assert!(!blocked.ready);
    assert_eq!(blocked.blocked_by, ["task-1".to_string()]);

    trajectory.push(
        "job/registered",
        40,
        &json!({"jobId": "job-1", "owner": "session", "kind": "bash", "label": "ls", "startedAt": 1_000, "toolCall": {"callId": "call_a", "rootCallId": "call_a"}}),
    );
    trajectory.push(
        "job/settled",
        41,
        &json!({"jobId": "job-1", "kind": "bash", "label": "ls", "startedAt": 1_000, "finishedAt": 1_800, "status": "completed", "detail": "exit code: 0"}),
    );
    assert_eq!(
        trajectory.jobs[0],
        JobRecord {
            id: "job-1".to_string(),
            kind: "bash".to_string(),
            label: "ls".to_string(),
            started_ms: 1_000,
            finished_ms: Some(1_800),
            ok: true,
            detail: "exit code: 0".to_string(),
            status: "completed".to_string(),
            exit_code: None,
            progress: String::new(),
            output_total: 0,
        }
    );
    trajectory.push(
        "job/settled",
        42,
        &json!({"jobId": "job-2", "kind": "subagent", "label": "child", "startedAt": 2_000, "finishedAt": 2_500, "status": "failed", "detail": "boom"}),
    );
    assert_eq!(trajectory.jobs.len(), 2);
    assert_eq!(trajectory.jobs[1].finished_ms, Some(2_500));
    assert!(!trajectory.jobs[1].ok);
    assert_eq!(trajectory.jobs[1].detail, "boom");
    assert_eq!(trajectory.jobs[1].status, "failed");
    trajectory.push(
        "job/settled",
        43,
        &json!({"jobId": "job-3", "kind": "bash", "label": "build", "startedAt": 3_000, "finishedAt": 3_400, "status": "completed", "exitCode": 3}),
    );
    assert_eq!(trajectory.jobs[2].exit_code, Some(3));
    assert_eq!(trajectory.jobs[2].status, "completed");
}

#[test]
fn malformed_payloads_and_unknown_kinds_are_ignored() {
    let mut trajectory = Trajectory::default();
    trajectory.push("turn/start", 1, &json!({"turn": "one"}));
    trajectory.push("step/start", 1, &json!({"turn": 1}));
    trajectory.push("step/start", 1, &json!({"step": 1}));
    trajectory.push(
        "assistant/message",
        1,
        &json!({"turn": 1, "step": 1, "usage": "bad"}),
    );
    trajectory.push(
        "tool/call",
        1,
        &json!({"turn": 1, "step": 1, "name": "bash"}),
    );
    trajectory.push("tool/result", 1, &json!({"turn": 1, "step": 1}));
    trajectory.push("job/registered", 1, &json!({"kind": "bash"}));
    trajectory.push("job/settled", 1, &json!({"status": "completed"}));
    trajectory.push("subagent/catalog", 1, &json!({"version": 3}));
    trajectory.push("team/task", 1, &json!({"task": {"subject": "no id"}}));
    trajectory.push(
        "goal/change",
        1,
        &json!({"operation": "create", "goal": {"objective": "no id"}}),
    );
    trajectory.push(
        "plugin:timeline/report",
        1,
        &json!({"report": {"level": 1}}),
    );
    trajectory.push("plugin:timeline/tree", 1, &json!({"report": {"id": "x"}}));
    trajectory.push("unknown/kind", 1, &json!({"turn": 1}));
    trajectory.push("turn/start", 1, &Value::Null);
    assert!(trajectory.turns.is_empty());
    assert!(trajectory.timeline.is_empty());
    assert!(trajectory.goals.is_empty());
    assert!(trajectory.subagents.is_empty());
    assert!(trajectory.tasks.is_empty());
    assert!(trajectory.jobs.is_empty());
}

#[test]
fn empty_trajectory_has_no_records_and_default_statistics() {
    let trajectory = Trajectory::default();
    assert!(trajectory.turns.is_empty());
    assert!(trajectory.timeline.is_empty());
    assert!(trajectory.goals.is_empty());
    assert!(trajectory.subagents.is_empty());
    assert!(trajectory.tasks.is_empty());
    assert!(trajectory.jobs.is_empty());
    assert_eq!(trajectory.statistics(), Statistics::default());
}

#[test]
fn collections_drop_oldest_beyond_their_cap() {
    let mut turns = Trajectory::default();
    for turn in 0..600 {
        turns.push("turn/start", turn, &json!({"turn": turn}));
    }
    assert_eq!(turns.turns.len(), MAX_TURNS);
    assert_eq!(turns.turns[0].turn, 100);
    assert_eq!(turns.turns[MAX_TURNS - 1].turn, 599);

    let mut steps = Trajectory::default();
    steps.push("turn/start", 0, &json!({"turn": 1}));
    for step in 0..600 {
        steps.push("step/start", step, &json!({"turn": 1, "step": step}));
    }
    assert_eq!(steps.turns[0].steps.len(), MAX_STEPS);
    assert_eq!(steps.turns[0].steps[0].step, 100);

    let mut tools = Trajectory::default();
    tools.push("turn/start", 0, &json!({"turn": 1}));
    tools.push("step/start", 0, &json!({"turn": 1, "step": 1}));
    for tool in 0..600 {
        tools.push(
            "tool/call",
            tool,
            &json!({"turn": 1, "step": 1, "callId": format!("call-{tool}"), "name": "bash", "arguments": ""}),
        );
    }
    assert_eq!(tools.turns[0].steps[0].tools.len(), MAX_TOOLS);
    assert_eq!(tools.turns[0].steps[0].tools[0].call_id, "call-100");

    let mut jobs = Trajectory::default();
    for job in 0..600 {
        jobs.push(
            "job/registered",
            job,
            &json!({"jobId": format!("job-{job}"), "kind": "bash", "label": job.to_string(), "startedAt": job}),
        );
    }
    assert_eq!(jobs.jobs.len(), MAX_JOBS);
    assert_eq!(jobs.jobs[0].id, "job-100");

    let mut timeline = Trajectory::default();
    for report_index in 0..510 {
        timeline.push(
            "plugin:timeline/report",
            report_index,
            &report(&format!("report-{report_index}"), 0, 0, 1, 0, &[]),
        );
    }
    assert_eq!(timeline.timeline.len(), MAX_TIMELINE);
    assert_eq!(timeline.timeline[0].id, "report-10");

    let mut goals = Trajectory::default();
    for goal in 0..60 {
        goals.push(
            "goal/change",
            goal,
            &json!({"operation": "create", "goal": {"id": format!("g-{goal}"), "objective": "o", "phase": "active", "revision": 1}}),
        );
    }
    assert_eq!(goals.goals.len(), MAX_GOALS);
    assert_eq!(goals.goals[0].id, "g-10");

    let mut subagents = Trajectory::default();
    for child in 0..210 {
        subagents.push(
            "subagent/catalog",
            child,
            &json!({"version": 3, "childId": format!("child-{child}"), "childCreatedAt": child, "mode": "continuable", "label": "l", "name": "n"}),
        );
    }
    assert_eq!(subagents.subagents.len(), MAX_SUBAGENTS);
    assert_eq!(subagents.subagents[0].id, "child-10");

    let mut tasks = Trajectory::default();
    for task in 0..510 {
        tasks.push(
            "team/task",
            task,
            &json!({"task": {"id": format!("task-{task}"), "revision": 1, "subject": "s", "status": "pending"}}),
        );
    }
    assert_eq!(tasks.tasks.len(), MAX_TASKS);
    assert_eq!(tasks.tasks[0].id, "task-10");
}
