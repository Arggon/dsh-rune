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
                rune_patch: false,
            },
            PluginRow {
                section: "base".into(),
                id: "session-persistence-jsonl".into(),
                package: "@deepseek-ai/dsh-session-persistence-jsonl".into(),
                state: PluginState::Enabled,
                rune_patch: false,
            },
            PluginRow {
                section: "base".into(),
                id: "llm-deepseek".into(),
                package: "@deepseek-ai/dsh-llm-deepseek-api-key".into(),
                state: PluginState::Enabled,
                rune_patch: false,
            },
            PluginRow {
                section: "base".into(),
                id: "config-editor".into(),
                package: "@deepseek-ai/dsh-config-editor".into(),
                state: PluginState::Conditional,
                rune_patch: false,
            },
            PluginRow {
                section: "sdk-app".into(),
                id: "sdk-jsonrpc-server".into(),
                package: "@deepseek-ai/dsh-sdk-jsonrpc-server".into(),
                state: PluginState::Enabled,
                rune_patch: false,
            },
            PluginRow {
                section: "sdk-app".into(),
                id: "tool-schedule".into(),
                package: "@deepseek-ai/dsh-tool-schedule".into(),
                state: PluginState::Enabled,
                rune_patch: false,
            },
            PluginRow {
                section: "sdk-app".into(),
                id: "office-kit".into(),
                package: "@deepseek-ai/dsh-office-kit".into(),
                state: PluginState::Disabled,
                rune_patch: false,
            },
        ],
        routes: vec![
            ProviderRoute::with_model_efforts(
                "deepseek-official".into(),
                "DeepSeek API".into(),
                vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
                &crate::dsh_state::DEEPSEEK_EFFORTS,
            ),
            ProviderRoute::with_model_efforts(
                "deepseek-account".into(),
                "DeepSeek account".into(),
                vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
                &crate::dsh_state::DEEPSEEK_EFFORTS,
            ),
        ],
        default_provider: Some("deepseek-official".into()),
        default_model: Some("deepseek-flash".into()),
    }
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
        ("docs", "docs", true, 0, 0),
        ("action-card.png", "docs/action-card.png", false, 1, 254_608),
        ("report.pdf", "docs/report.pdf", false, 1, 24_600),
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

/// Expanded folders for scenes that show the full panel_files tree.
pub fn panel_expanded_folders() -> std::collections::BTreeSet<String> {
    panel_files()
        .into_iter()
        .filter(|entry| entry.dir)
        .map(|entry| entry.relative)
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
    let runs: Vec<Vec<crate::terminal::CellRun>> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            if line.is_empty() {
                return Vec::new();
            }
            let mut run = crate::terminal::CellRun {
                start: 0,
                text: line.clone(),
                ..Default::default()
            };
            if index == 1 {
                run.fg = crate::terminal::TermColor::Idx(2);
                run.bold = true;
            }
            if index == 4 {
                run.fg = crate::terminal::TermColor::Idx(2);
            }
            if index == 8 {
                run.fg = crate::terminal::TermColor::Idx(1);
            }
            vec![run]
        })
        .collect();
    crate::terminal::Screen {
        lines,
        runs,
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

/// Sample profile file locations for scenes.
pub fn panel_profile_files() -> crate::connectors::ProfileFiles {
    crate::connectors::ProfileFiles {
        dir: "/home/you/.dsh/profiles/sdk".into(),
        patch: Some("/home/you/.dsh/profiles/sdk/cordis.patch.yml".into()),
        config: Some("/home/you/.dsh/profiles/sdk/cordis.yml".into()),
        package: Some("/home/you/.dsh/profiles/sdk/package.json".into()),
    }
}
