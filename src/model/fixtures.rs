//! Realistic states for headless snapshots and the empty/offline scenes.

use crate::app::{ApprovalRequest, Question, QuestionOption, QuestionRequest};
use crate::model::session::{Item, Route, RunStatus, Session, ToolStatus, Turn, TurnStatus, Usage};
use serde_json::json;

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
    }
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
    };

    session.turns = vec![first, second];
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
    session
}

/// One finished turn for a top-aligned review snapshot.
pub fn review() -> Session {
    let mut session = chat();
    session.turns.truncate(1);
    session.title = "Add a regression test for the half-open stream".into();
    session
}

/// Sample Host workspaces for the Workspaces scene.
pub fn panel_workspaces() -> Vec<crate::dsh_state::Workspace> {
    vec![
        crate::dsh_state::Workspace {
            id: "ws-lumen".into(),
            title: "lumen".into(),
            path: "/work/lumen".into(),
            session_ids: vec!["session-fixture-chat".into()],
            is_default: true,
        },
        crate::dsh_state::Workspace {
            id: "ws-harness".into(),
            title: "deepseek-harness".into(),
            path: "/work/deepseek-harness".into(),
            session_ids: vec![
                "session-fixture-a".into(),
                "session-fixture-b".into(),
                "session-fixture-c".into(),
            ],
            is_default: false,
        },
    ]
}

/// Sample automation tasks for the Automation scene.
pub fn panel_tasks() -> Vec<crate::dsh_state::AutomationTask> {
    vec![
        crate::dsh_state::AutomationTask {
            id: "task-1".into(),
            title: "Morning workspace digest".into(),
            prompt: "Summarize what changed in the workspace overnight and list the three things that need attention today.".into(),
            kind: "daily".into(),
            status: "active".into(),
            scheduled_at: Some("2026-12-09T12:00:00.000Z".into()),
            target: "Session session-fixture-chat".into(),
            updated_at: Some("2026-12-08T18:04:00.000Z".into()),
        },
        crate::dsh_state::AutomationTask {
            id: "task-2".into(),
            title: "Friday review".into(),
            prompt: "Review the week's commits and open work, then post a short plan for next week.".into(),
            kind: "weekly".into(),
            status: "active".into(),
            scheduled_at: Some("2026-12-11T19:00:00.000Z".into()),
            target: "New session each run".into(),
            updated_at: Some("2026-12-07T15:30:00.000Z".into()),
        },
        crate::dsh_state::AutomationTask {
            id: "task-3".into(),
            title: "Watch the event-stream suite".into(),
            prompt: "Run the event-stream tests and report only failures with the failing assertion.".into(),
            kind: "every".into(),
            status: "paused".into(),
            scheduled_at: None,
            target: "Session session-fixture-chat".into(),
            updated_at: Some("2026-12-06T09:10:00.000Z".into()),
        },
    ]
}

/// Sample composed profile for the Plugins and Model scenes.
pub fn panel_profile() -> crate::dsh_state::ProfileInventory {
    use crate::dsh_state::{PluginRow, PluginState, ProfileInventory, ProviderRoute};
    ProfileInventory {
        sections: vec!["base".into(), "sdk-app".into()],
        plugins: vec![
            PluginRow {
                section: "base".into(),
                id: "agent".into(),
                package: "@deepseek-ai/dsh-agent".into(),
                state: PluginState::Enabled,
            },
            PluginRow {
                section: "base".into(),
                id: "session-persistence-jsonl".into(),
                package: "@deepseek-ai/dsh-session-persistence-jsonl".into(),
                state: PluginState::Enabled,
            },
            PluginRow {
                section: "base".into(),
                id: "llm-deepseek".into(),
                package: "@deepseek-ai/dsh-llm-deepseek-api-key".into(),
                state: PluginState::Enabled,
            },
            PluginRow {
                section: "base".into(),
                id: "config-editor".into(),
                package: "@deepseek-ai/dsh-config-editor".into(),
                state: PluginState::Conditional,
            },
            PluginRow {
                section: "sdk-app".into(),
                id: "sdk-jsonrpc-server".into(),
                package: "@deepseek-ai/dsh-sdk-jsonrpc-server".into(),
                state: PluginState::Enabled,
            },
            PluginRow {
                section: "sdk-app".into(),
                id: "tool-schedule".into(),
                package: "@deepseek-ai/dsh-tool-schedule".into(),
                state: PluginState::Enabled,
            },
            PluginRow {
                section: "sdk-app".into(),
                id: "office-kit".into(),
                package: "@deepseek-ai/dsh-office-kit".into(),
                state: PluginState::Disabled,
            },
        ],
        routes: vec![
            ProviderRoute {
                provider: "deepseek-official".into(),
                label: "DeepSeek API".into(),
                models: vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
            },
            ProviderRoute {
                provider: "deepseek-account".into(),
                label: "DeepSeek account".into(),
                models: vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
            },
        ],
        default_provider: Some("deepseek-official".into()),
        default_model: Some("deepseek-flash".into()),
        efforts: vec!["off".into(), "low".into(), "high".into(), "max".into()],
    }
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
            "message": {"role": "tool", "toolCallId": "call-read-1", "content": []}}),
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

/// Sample workspace files for the inspector scene.
pub fn panel_files() -> Vec<crate::workspace_files::FileEntry> {
    let entries = [
        ("apps", "apps", true, 0, 0),
        ("rune", "apps/rune", true, 1, 0),
        ("src", "apps/rune/src", true, 2, 0),
        ("main.rs", "apps/rune/src/main.rs", false, 3, 12_400),
        ("app.rs", "apps/rune/src/app.rs", false, 3, 48_200),
        ("ui", "apps/rune/src/ui", true, 3, 0),
        (
            "timeline.rs",
            "apps/rune/src/ui/timeline.rs",
            false,
            4,
            31_900,
        ),
        ("docs", "apps/rune/docs", true, 2, 0),
        ("README.md", "apps/rune/README.md", false, 3, 18_700),
        ("Cargo.toml", "apps/rune/Cargo.toml", false, 2, 1_900),
    ];
    entries
        .into_iter()
        .map(
            |(name, relative, dir, depth, bytes)| crate::workspace_files::FileEntry {
                name: name.into(),
                relative: relative.into(),
                dir,
                depth,
                bytes,
            },
        )
        .collect()
}

/// Sample preview for the inspector scene.
pub fn panel_preview() -> crate::workspace_files::Preview {
    crate::workspace_files::Preview {
        text: "pub fn view(app: &App, t: &Theme) -> El {\n    let mut rows = col().w_full().gap(2.0);\n    for turn in &app.session.turns {\n        rows = rows.child(turn_row(t, turn));\n    }\n    rows\n}".into(),
        bytes: 12_400,
        truncated: false,
    }
}

/// Sample git environment for the inspector scene.
pub fn panel_environment() -> crate::workspace_files::Environment {
    crate::workspace_files::Environment {
        branch: "dsh-69397111-928c".into(),
        worktree: "dsh-69397111-928c".into(),
        changes: 14,
        added: 812,
        removed: 96,
    }
}

/// Sample terminal screen for the Terminal inspector scene.
pub fn panel_terminal() -> crate::terminal::Screen {
    let mut lines = vec![
        "~/deepseek-harness/apps/rune on  dsh-69397111-928c".to_string(),
        "$ cargo test --quiet".to_string(),
        "running 88 tests".to_string(),
        "........................................................".to_string(),
        "test result: ok. 88 passed; 0 failed; 1 ignored".to_string(),
        "$ git status --short".to_string(),
        " M apps/rune/src/app.rs".to_string(),
        " M apps/rune/src/ui/inspector.rs".to_string(),
        "?? apps/rune/src/terminal.rs".to_string(),
        "$ █".to_string(),
    ];
    let cursor_row = lines.len() as u16 - 1;
    let cursor_col = lines.last().map(|line| line.chars().count()).unwrap_or(1) as u16;
    while lines.len() < 24 {
        lines.push(String::new());
    }
    crate::terminal::Screen {
        lines,
        cursor: Some((cursor_row, cursor_col.saturating_sub(1))),
        title: "zsh".into(),
        scrollback: 0,
        scrollback_len: 0,
    }
}

/// Sample configured MCP connectors for the Plugins scene.
pub fn panel_connectors() -> Vec<crate::connectors::Connector> {
    vec![
        crate::connectors::Connector {
            id: "mcp-github".into(),
            server: "github".into(),
            transport: "stdio".into(),
            detail: "npx -y @modelcontextprotocol/server-github".into(),
            enabled: true,
        },
        crate::connectors::Connector {
            id: "mcp-linear".into(),
            server: "linear".into(),
            transport: "streamable-http".into(),
            detail: "https://mcp.linear.app/mcp".into(),
            enabled: true,
        },
        crate::connectors::Connector {
            id: "mcp-notes".into(),
            server: "notes".into(),
            transport: "stdio".into(),
            detail: "notes-mcp --root ~/notes".into(),
            enabled: false,
        },
    ]
}

/// Sample live SDK plugin rows for the Plugins scene.
pub fn sdk_plugins() -> Vec<crate::host_state::SdkPlugin> {
    vec![
        crate::host_state::SdkPlugin {
            id: "include:agent".into(),
            module: "@deepseek-ai/dsh-agent".into(),
            enabled: true,
            phase: "active".into(),
            read_only: None,
            diagnostic: None,
        },
        crate::host_state::SdkPlugin {
            id: "include:plugin-manager".into(),
            module: "@deepseek-ai/dsh-plugin-manager".into(),
            enabled: true,
            phase: "active".into(),
            read_only: Some("management-required".into()),
            diagnostic: None,
        },
        crate::host_state::SdkPlugin {
            id: "include:office-kit".into(),
            module: "@deepseek-ai/dsh-office-kit".into(),
            enabled: false,
            phase: "none".into(),
            read_only: None,
            diagnostic: None,
        },
    ]
}

/// Sample live SDK connector rows for the Plugins scene.
pub fn sdk_connectors() -> Vec<crate::host_state::SdkConnector> {
    vec![
        crate::host_state::SdkConnector {
            name: "github".into(),
            configured: true,
            state: "connected".into(),
            detail: None,
            authorization: None,
            url: None,
        },
        crate::host_state::SdkConnector {
            name: "linear".into(),
            configured: true,
            state: "waiting-authorization".into(),
            detail: Some("no usable grant".into()),
            authorization: Some("waiting-browser".into()),
            url: Some("https://mcp.linear.app/authorize".into()),
        },
        crate::host_state::SdkConnector {
            name: "notes".into(),
            configured: true,
            state: "disabled".into(),
            detail: None,
            authorization: None,
            url: None,
        },
    ]
}

/// Sample live bundle rows for the Plugins scene.
pub fn sdk_bundles() -> Vec<crate::host_state::SdkBundle> {
    vec![
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-base".into(),
            enabled: true,
            installed: true,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("Core agent, session, and provider services".into()),
            removable: false,
            optional: false,
        },
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-sdk-app".into(),
            enabled: true,
            installed: true,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("SDK JSON-RPC app and server".into()),
            removable: false,
            optional: false,
        },
        crate::host_state::SdkBundle {
            name: "@deepseek-ai/dsh-web".into(),
            enabled: false,
            installed: false,
            version: Some("0.2.3-alpha.4".into()),
            description: Some("Browser host and web client".into()),
            removable: true,
            optional: true,
        },
    ]
}

/// Sample agent preset roster for the Models settings scene.
pub fn sdk_presets() -> Vec<crate::host_state::SdkPreset> {
    vec![
        crate::host_state::SdkPreset {
            id: "standard".into(),
            is_default: true,
            name: Some("Standard".into()),
            description: Some("General coding and research".into()),
            broken: None,
        },
        crate::host_state::SdkPreset {
            id: "ptc".into(),
            is_default: false,
            name: Some("Programmatic tool calling".into()),
            description: Some("Compose tools from JavaScript".into()),
            broken: None,
        },
        crate::host_state::SdkPreset {
            id: "minimal".into(),
            is_default: false,
            name: Some("Minimal".into()),
            description: Some("Smallest useful composition".into()),
            broken: None,
        },
    ]
}

/// Sample settings namespaces for the configuration scene.
pub fn settings_namespaces() -> Vec<crate::settings_form::SettingsNamespace> {
    vec![
        crate::settings_form::SettingsNamespace {
            ns: "ui-settings".into(),
            revision: 4,
            value: json!({"mode": "one", "showLineNumbers": true}),
            secrets: vec![crate::settings_form::SecretSlot {
                path: vec!["apiKey".into()],
                set: true,
            }],
            schema: json!({
                "uid": 1,
                "refs": {
                    "1": {
                        "type": "object",
                        "dict": {
                            "mode": {
                                "type": "union",
                                "list": [
                                    {"type": "const", "value": "one"},
                                    {"type": "const", "value": "two"}
                                ],
                                "meta": {"description": "Theme profile"}
                            },
                            "showLineNumbers": {
                                "type": "boolean",
                                "meta": {"description": "Show line numbers in code blocks"}
                            },
                            "apiKey": {
                                "type": "string",
                                "meta": {"role": "secret", "description": "Provider key"}
                            }
                        }
                    },
                    "9": {
                        "type": "string",
                        "meta": {"role": "credential-ref", "default": "DEEPSEEK_API_KEY"}
                    }
                }
            }),
        },
        crate::settings_form::SettingsNamespace {
            ns: "shell".into(),
            revision: 1,
            value: json!({"timeoutMs": 120000}),
            secrets: vec![],
            schema: json!({
                "uid": 2,
                "refs": {
                    "2": {
                        "type": "object",
                        "dict": {
                            "timeoutMs": {
                                "type": "number",
                                "meta": {"description": "Command timeout in milliseconds"}
                            }
                        }
                    }
                }
            }),
        },
    ]
}

/// Sample profile file locations for scenes.
pub fn panel_profile_files() -> crate::connectors::ProfileFiles {
    crate::connectors::ProfileFiles {
        dir: "/home/you/.dsh/profiles/sdk".into(),
        patch: Some("/home/you/.dsh/profiles/sdk/cordis.patch.yml".into()),
        config: Some("/home/you/.dsh/profiles/sdk/cordis.yml".into()),
        package: Some("/home/you/.dsh/profiles/sdk/package.json".into()),
    }
}

/// A pending approval for the snapshot scene.
pub fn approval() -> ApprovalRequest {
    ApprovalRequest {
        rpc: crate::runtime::RpcId::Num(7),
        tool_name: "bash".into(),
        call_id: Some("call-3".into()),
        reason: Some(
            "Runs `git status --porcelain` and `pnpm test event-stream` in /work/lumen".into(),
        ),
    }
}

/// A pending structured question for the snapshot scene.
pub fn question() -> QuestionRequest {
    QuestionRequest {
        rpc: crate::runtime::RpcId::Num(9),
        request_id: "question-fixture".into(),
        questions: vec![Question {
            id: "timeout".into(),
            question: "Which silence threshold should the watchdog use?".into(),
            detail: Some(
                "The server sends a heartbeat every 10 seconds; a lower threshold reconnects sooner \
                 but risks dropping a healthy stream on a slow link."
            .into()),
            header: Some("Watchdog".into()),
            options: vec![
                QuestionOption {
                    label: "15 seconds".into(),
                    description: Some("Faster recovery, more false positives".into()),
                },
                QuestionOption {
                    label: "25 seconds".into(),
                    description: Some("Two missed heartbeats (recommended)".into()),
                },
                QuestionOption {
                    label: "45 seconds".into(),
                    description: Some("Fewer reconnects, slower recovery".into()),
                },
            ],
            multi: false,
            selected: Vec::new(),
        }],
    }
}

/// Sample configured market indexes for the Discover scene.
pub fn market_indexes() -> Vec<crate::market::MarketIndex> {
    vec![crate::market::MarketIndex {
        url: "https://example.com/index.json".into(),
        title: "Community plugins".into(),
        error: None,
    }]
}

/// Sample market search page for the Discover scene.
pub fn market_page() -> crate::market::MarketPage {
    crate::market::MarketPage {
        title: "Community plugins".into(),
        total: 2,
        categories: vec![
            crate::market::MarketFilter { id: "tools".into(), title: "Tools".into() },
            crate::market::MarketFilter { id: "connectors".into(), title: "Connectors".into() },
        ],
        entries: vec![
            crate::market::MarketEntry {
                name: "@acme/dsh-notion".into(),
                title: "Notion tools".into(),
                description: "Read and update Notion pages from a session.".into(),
                version: Some("0.4.1".into()),
                install_spec: Some("@acme/dsh-notion@0.4.1".into()),
                status: "not-installed".into(),
                installed_version: None,
                category: Some("tools".into()),
                labels: vec!["official".into()],
            },
            crate::market::MarketEntry {
                name: "@acme/dsh-linear".into(),
                title: "Linear issues".into(),
                description: "Browse and triage Linear issues.".into(),
                version: Some("1.0.0".into()),
                install_spec: None,
                status: "installed".into(),
                installed_version: Some("1.0.0".into()),
                category: Some("connectors".into()),
                labels: vec![],
            },
        ],
    }
}

/// Sample market detail document for the Discover scene.
pub fn market_detail() -> crate::market::MarketDetail {
    crate::market::MarketDetail {
        name: "@acme/dsh-notion".into(),
        markdown: "# Notion tools\n\nRead and update Notion pages from a session.\n\n## Tools\n\n- `notion_search` — find pages by title.\n- `notion_update` — append blocks to a page.\n\nInstall with `dsh plugin add @acme/dsh-notion`.\n".into(),
        origin: "readme".into(),
    }
}

/// Sample pull requests for the review scene.
pub fn pull_requests() -> Vec<crate::review::PullRequest> {
    vec![
        crate::review::PullRequest {
            number: 412,
            title: "Fix reconnect backoff on half-open streams".into(),
            author: "arggondev".into(),
            head_ref: "fix/reconnect-backoff".into(),
            draft: false,
            review: Some("APPROVED".into()),
            url: "https://github.com/example/repo/pull/412".into(),
        },
        crate::review::PullRequest {
            number: 409,
            title: "Add attachment uploads".into(),
            author: "arggondev".into(),
            head_ref: "feat/attachments".into(),
            draft: true,
            review: None,
            url: "https://github.com/example/repo/pull/409".into(),
        },
    ]
}
