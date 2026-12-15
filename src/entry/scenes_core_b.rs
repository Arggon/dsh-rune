use crate::app::{Overlay, RuntimePhase, View};
use crate::model::{RunStatus, fixtures};

use super::scenes::Scene;

pub static CORE_B: &[Scene] = &[
    ("settings-runtime", |app| {
        app.session = fixtures::chat();
        app.settings_tab = crate::app::SettingsTab::Runtime;
        app.update_check = Some(("0.2.3-alpha.4".into(), "0.2.3-alpha.4".into()));
        app.remote_doc
            .profiles
            .push(crate::remote_profile::RemoteProfile {
                id: "scene-profile".into(),
                name: "127.0.0.1:8787".into(),
                origin: "http://127.0.0.1:8787".into(),
                cookie_pair: "dsh-auth-scene=v2.redacted.redacted".into(),
            });
        app.remote_doc.active_id = Some("scene-profile".into());
        app.remote_origin = Some("http://127.0.0.1:8787".into());
        app.remote_profile_id = Some("scene-profile".into());
        app.remote_status = Some("Remote host http://127.0.0.1:8787".into());
        app.remote_doc_error = None;
        app.view = crate::app::View::Settings;
        app.phase = RuntimePhase::Ready;
        app.stderr_tail = "host ready\nplugin loaded\nwarning: slow tool call".into();
    }),
    ("settings-models", |app| {
        app.session = fixtures::chat();
        app.profile = Some(fixtures::panel_profile());
        app.connectors = fixtures::panel_connectors();
        app.sdk_presets = Some(fixtures::sdk_presets());
        app.settings_namespaces = Some(vec![fixtures::subagent_namespace()]);
        app.settings_tab = crate::app::SettingsTab::Models;
        app.view = crate::app::View::Settings;
        app.phase = RuntimePhase::Idle;
    }),
    ("extensions-profile", |app| {
        app.session = fixtures::chat();
        app.profile = Some(fixtures::panel_profile());
        app.connectors = fixtures::panel_connectors();
        app.profile_files = Some(fixtures::panel_profile_files());
        app.open_extensions(crate::app::ExtensionsTab::Profile);
        app.phase = RuntimePhase::Idle;
    }),
    ("extensions-preset", |app| {
        app.session = fixtures::chat();
        app.profile = Some(fixtures::panel_profile());
        app.connectors = fixtures::panel_connectors();
        app.profile_files = Some(fixtures::panel_profile_files());
        app.sdk_presets = Some(fixtures::sdk_presets());
        app.open_extensions(crate::app::ExtensionsTab::Profile);
        app.preset_editor_id = Some("minimal".into());
        app.preset_document = Some(fixtures::preset_document());
        app.preset_composition = Some(fixtures::preset_composition());
        app.preset_draft = rune::TextEdit::new(fixtures::preset_document().content.clone());
        app.phase = RuntimePhase::Idle;
    }),
    ("changes", |app| {
        app.session = fixtures::review_session();
        app.view = View::Review;
        app.phase = RuntimePhase::Idle;
    }),
    ("providers", |app| {
        app.session = fixtures::chat();
        app.profile = Some(fixtures::panel_profile());
        app.overlay = Overlay::Model;
        app.phase = RuntimePhase::Idle;
    }),
    ("install-plugin", |app| {
        app.profile = Some(fixtures::panel_profile());
        app.open_extensions(crate::app::ExtensionsTab::Installed);
        app.plugin_field = rune::TextEdit::new("@acme/dsh-tools");
        app.overlay = Overlay::InstallPlugin {
            action: crate::dsh_state::PluginAction::Add,
        };
        app.phase = RuntimePhase::Idle;
    }),
    ("activity", |app| {
        app.session = fixtures::trajectory_session();
        app.session_tab = crate::app::SessionTab::Activity;
        app.set_activity_drill_down(crate::app::ActivityDrillDown::Overview);
        app.phase = RuntimePhase::Idle;
    }),
    ("activity-drilldown", |app| {
        app.session = fixtures::trajectory_session();
        app.log_filter = rune::TextEdit::new("tool");
        app.set_activity_drill_down(crate::app::ActivityDrillDown::Step { turn: 1, step: 1 });
        app.phase = RuntimePhase::Idle;
    }),
    ("activity-tool-expanded", |app| {
        app.session = fixtures::trajectory_session();
        app.set_activity_drill_down(crate::app::ActivityDrillDown::Step { turn: 1, step: 1 });
        app.expanded
            .insert(crate::ui::activity::tool_expansion_key("call-read-1"));
        app.phase = RuntimePhase::Idle;
    }),
    ("session-tabs", |app| {
        app.session = fixtures::chat();
        let mut first = fixtures::chat();
        first.id = "session-watchdog".into();
        first.title = "Watchdog timer fix".into();
        let mut second = fixtures::chat();
        second.id = "session-reconnect".into();
        second.title = "Reconnect regression".into();
        second.status = RunStatus::Running;
        app.saved = vec![first, second];
        app.phase = RuntimePhase::Idle;
    }),
    ("inspector-overlay", |app| {
        app.session = fixtures::trajectory_session();
        app.inspector_open = true;
        app.files = fixtures::panel_files();
        app.file_tree_expanded = fixtures::panel_expanded_folders();
        app.environment = fixtures::panel_environment();
        app.selected_file = Some("apps/rune/src/ui/timeline.rs".into());
        let preview = fixtures::panel_preview();
        app.file_preview = Some(crate::app::FilePreview {
            relative: "apps/rune/src/ui/timeline.rs".into(),
            text: preview.text,
            truncated: preview.truncated,
        });
        app.phase = RuntimePhase::Idle;
    }),
    ("narrow-inspector", |app| {
        app.session = fixtures::trajectory_session();
        app.inspector_open = true;
        app.files = fixtures::panel_files();
        app.file_tree_expanded = fixtures::panel_expanded_folders();
        app.environment = fixtures::panel_environment();
        app.selected_file = Some("apps/rune/src/ui/timeline.rs".into());
        let preview = fixtures::panel_preview();
        app.file_preview = Some(crate::app::FilePreview {
            relative: "apps/rune/src/ui/timeline.rs".into(),
            text: preview.text,
            truncated: preview.truncated,
        });
        app.phase = RuntimePhase::Idle;
    }),
    ("inspector", |app| {
        app.session = fixtures::trajectory_session();
        app.inspector_open = true;
        app.files = fixtures::panel_files();
        app.file_tree_expanded = fixtures::panel_expanded_folders();
        app.environment = fixtures::panel_environment();
        app.selected_file = Some("apps/rune/src/ui/timeline.rs".into());
        let preview = fixtures::panel_preview();
        app.file_preview = Some(crate::app::FilePreview {
            relative: "apps/rune/src/ui/timeline.rs".into(),
            text: preview.text,
            truncated: preview.truncated,
        });
        app.phase = RuntimePhase::Idle;
    }),
    ("inspector-image", |app| {
        app.session = fixtures::trajectory_session();
        app.inspector_open = true;
        app.files = fixtures::panel_files();
        app.file_tree_expanded = fixtures::panel_expanded_folders();
        app.environment = fixtures::panel_environment();
        app.selected_file = Some("docs/action-card.png".into());
        app.file_preview = Some(crate::app::FilePreview {
            relative: "docs/action-card.png".into(),
            text: String::new(),
            truncated: false,
        });
        app.image_cache = Some(std::sync::Arc::new(rune::ImageCache::new(
            std::sync::Arc::new(|| {}),
        )));
        app.file_image = std::fs::read("docs/action-card.png")
            .ok()
            .map(|bytes| std::sync::Arc::from(bytes.into_boxed_slice()));
        if let (Some(cache), Some(bytes)) = (&app.image_cache, &app.file_image) {
            let image = cache.load(bytes.clone());
            let _ = image.wait();
            app.file_image_handle = Some(image);
            app.file_image_ready_seen = true;
        }
        app.phase = RuntimePhase::Idle;
    }),
    ("environment", |app| {
        app.session = fixtures::trajectory_session();
        app.session.trajectory.tasks = vec![
            crate::trajectory::TaskRecord {
                id: "task-1".into(),
                subject: "Map the event stream".into(),
                status: "in_progress".into(),
                owner: Some("lead".into()),
                revision: 2,
                description: "Trace reconnect handling".into(),
                owner_name: Some("lead".into()),
                blocked_by: vec![],
                ready: false,
            },
            crate::trajectory::TaskRecord {
                id: "task-2".into(),
                subject: "Write regression test".into(),
                status: "pending".into(),
                owner: None,
                revision: 1,
                description: String::new(),
                owner_name: None,
                blocked_by: vec!["task-1".into()],
                ready: false,
            },
            crate::trajectory::TaskRecord {
                id: "task-3".into(),
                subject: "Audit the session store".into(),
                status: "completed".into(),
                owner: Some("scout".into()),
                revision: 3,
                description: String::new(),
                owner_name: Some("scout".into()),
                blocked_by: vec![],
                ready: false,
            },
        ];
        app.session.trajectory.jobs = vec![
            crate::trajectory::JobRecord {
                id: "job-1".into(),
                kind: "bash".into(),
                label: "cargo test".into(),
                started_ms: 1_000,
                finished_ms: Some(2_800),
                ok: true,
                detail: "exit code: 0".into(),
                status: "completed".into(),
                exit_code: Some(0),
                progress: String::new(),
                output_total: 42,
            },
            crate::trajectory::JobRecord {
                id: "job-2".into(),
                kind: "bash".into(),
                label: "cargo clippy".into(),
                started_ms: 3_000,
                finished_ms: None,
                ok: false,
                detail: String::new(),
                status: "running".into(),
                exit_code: None,
                progress: "lint 3/10".into(),
                output_total: 128,
            },
        ];

        app.inspector_open = true;
        app.inspector_tab = crate::app::InspectorTab::Environment;
        app.environment = fixtures::panel_environment();
        app.files = fixtures::panel_files();
        app.phase = RuntimePhase::Idle;
    }),
    ("attach-chooser", |app| {
        app.session = fixtures::chat();
        app.overlay = Overlay::AttachChooser;
        app.phase = RuntimePhase::Idle;
    }),
    ("terminal", |app| {
        app.session = fixtures::trajectory_session();
        app.inspector_open = true;
        app.inspector_tab = crate::app::InspectorTab::Terminal;
        app.terminal_screen = Some(fixtures::panel_terminal());
        app.environment = fixtures::panel_environment();
        app.files = fixtures::panel_files();
        app.phase = RuntimePhase::Idle;
    }),
    ("terminal-tabs", |app| {
        app.session = fixtures::chat();
        app.inspector_open = true;
        app.inspector_tab = crate::app::InspectorTab::Terminal;
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(|| {});
        for _ in 0..3 {
            if let Ok(terminal) = crate::terminal::TerminalSession::spawn(
                std::path::Path::new("."),
                Some("sh"),
                80,
                24,
                wake.clone(),
            ) {
                app.terminals.push(terminal);
            }
        }
        app.terminal_active = 1;
        app.terminal_screen = Some(fixtures::panel_terminal());
        app.phase = RuntimePhase::Idle;
    }),
    ("connector-form", |app| {
        app.session = fixtures::chat();
        app.profile_files = Some(fixtures::panel_profile_files());
        app.connector_server = rune::TextEdit::new("github");
        app.connector_command = rune::TextEdit::new("npx");
        app.connector_args = rune::TextEdit::new("-y @modelcontextprotocol/server-github");
        app.connector_env = rune::TextEdit::new("GITHUB_TOKEN=ghp_…");
        app.overlay = Overlay::AddConnector;
        app.phase = RuntimePhase::Idle;
    }),
];
