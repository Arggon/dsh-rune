//! Fixture scenes for headless snapshots and previews.

use crate::app::{App, Overlay, RuntimePhase, View};
use crate::model::{ColorScheme, RunStatus, Session, fixtures};

/// One fixture scene: its name and the setup applied to a fresh [`App`].
pub type Scene = (&'static str, fn(&mut App));

/// Export the fixture scenes for `AppSpec::scenes`.
pub fn scenes() -> &'static [Scene] {
    &[
        ("empty", |app| {
            app.session = Session::default();
            app.session.workspace = app.config.workspace.display().to_string();
            app.phase = RuntimePhase::Idle;
        }),
        ("chat", |app| {
            app.session = fixtures::chat();
            app.phase = RuntimePhase::Idle;
        }),
        ("goal-bar", |app| {
            app.session = fixtures::chat();
            app.session.trajectory.goals.push(crate::trajectory::GoalRecord {
                id: "goal-1".into(),
                objective: "Fix the flaky event-stream reconnect".into(),
                phase: "active".into(),
                revision: 2,
                blocked_reason: None,
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("plan-card", |app| {
            app.session = fixtures::chat();
            app.session.plan = true;
            if let Some(turn) = app.session.turns.last_mut() {
                turn.items.push(crate::model::Item::Tool {
                    call_id: "call-plan".into(),
                    name: "exit_plan_mode".into(),
                    arguments: r##"{"plan":"# Ship the watchdog\n\n1. Add the silence timer.\n2. Reconnect with backoff."}"##.into(),
                    status: crate::model::ToolStatus::Ok,
                    result: Some("Plan submitted".into()),
                    error: None,
                });
            }
            app.phase = RuntimePhase::Idle;
        }),
        ("plan-preview", |app| {
            app.session = fixtures::chat();
            app.overlay = Overlay::PlanPreview { title: "Ship the watchdog".into(), markdown: "# Ship the watchdog\n\n1. Add the silence timer.\n2. Reconnect with backoff.\n3. Cover it with a regression test.".into() };
            app.phase = RuntimePhase::Idle;
        }),
        ("document-preview", |app| {
            app.session = fixtures::chat();
            app.inspector_open = true;
            app.files = fixtures::panel_files();
            app.file_preview = Some(crate::app::FilePreview { relative: "docs/report.pdf".into(), text: "Quarterly report\nRevenue grew 12 percent.\n".into(), truncated: false });
            app.phase = RuntimePhase::Idle;
        }),
        ("references", |app| {
            app.session = fixtures::chat();
            app.files = fixtures::panel_files();
            if let Some(turn) = app.session.turns.last_mut() {
                turn.items.push(crate::model::Item::User { id: "user-ref".into(), text: "Please check @apps/rune/src/ui/timeline.rs against @apps/rune/src/app.rs".into() });
            }
            app.draft = rune::TextEdit::new("@");
            app.phase = RuntimePhase::Idle;
        }),
        ("compaction", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.last_mut() {
                turn.items.push(crate::model::Item::Compaction { compaction_id: "compact-1".into(), status: "compacted".into(), summary: Some("Earlier turns were summarized: the reconnect fix and its regression test.".into()), shadowed_messages: 14, shadowed_tokens: 31_200 });
            }
            app.expanded.insert("compaction-compact-1".to_string());
            app.phase = RuntimePhase::Idle;
        }),
        ("deliverables", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.last_mut() {
                turn.items.push(crate::model::Item::Tool {
                    call_id: "call-deliverables".into(),
                    name: "edit".into(),
                    arguments: r##"{"file_path":"apps/rune/src/event-stream.ts","old_string":"const timer = 30_000;","new_string":"const timer = 25_000; // silence watchdog"}"##.into(),
                    status: crate::model::ToolStatus::Ok,
                    result: Some("Updated 1 file".into()),
                    error: None,
                });
                turn.changed_files = vec!["apps/rune/src/event-stream.ts".into(), "apps/rune/src/watchdog.ts".into(), "apps/rune/tests/reconnect.ts".into(), "apps/rune/docs/report.md".into(), "apps/rune/src/sidebar.ts".into()];
                turn.presented_files = vec!["apps/rune/docs/report.md".into()];
            }
            app.phase = RuntimePhase::Idle;
        }),
        ("tool-diff", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.last_mut() {
                turn.items.push(crate::model::Item::Tool {
                    call_id: "call-diff".into(),
                    name: "edit".into(),
                    arguments: r##"{"file_path":"apps/rune/src/event-stream.ts","old_string":"const timer = 30_000;","new_string":"const timer = 25_000; // silence watchdog"}"##.into(),
                    status: crate::model::ToolStatus::Ok,
                    result: Some("Updated 1 file".into()),
                    error: None,
                });
            }
            app.expanded.insert("tool-call-diff".to_string());
            app.phase = RuntimePhase::Idle;
        }),
        ("workflow-run", |app| {
            app.session = fixtures::workflow_run();
            app.phase = RuntimePhase::Idle;
        }),
        ("working", |app| {
            app.session = fixtures::working();
            app.phase = RuntimePhase::Idle;
        }),
        ("streaming", |app| {
            app.session = fixtures::streaming();
            app.phase = RuntimePhase::Idle;
        }),
        ("presets", |app| {
            app.session = Session::default();
            app.session.workspace = app.config.workspace.display().to_string();
            app.sdk_presets = Some(fixtures::sdk_presets());
            app.staged_preset = Some("minimal".into());
            app.overlay = Overlay::Preset;
            app.phase = RuntimePhase::Idle;
        }),
        ("review", |app| {
            app.session = fixtures::review();
            app.phase = RuntimePhase::Idle;
        }),
        ("approval", |app| {
            app.session = fixtures::chat();
            app.phase = RuntimePhase::Idle;
            app.overlay = Overlay::Approval(fixtures::approval());
        }),
        ("question", |app| {
            app.session = fixtures::chat();
            app.phase = RuntimePhase::Idle;
            app.overlay = Overlay::Question(fixtures::question());
        }),
        ("models", |app| {
            app.session = fixtures::chat();
            app.phase = RuntimePhase::Idle;
            app.overlay = Overlay::Model;
        }),
        ("settings", |app| {
            app.session = fixtures::chat();
            app.phase = RuntimePhase::Idle;
            app.settings_tab = crate::app::SettingsTab::General;
            app.overlay = Overlay::Settings;
        }),
        ("offline", |app| {
            app.session = fixtures::chat();
            app.phase = RuntimePhase::Failed {
                message: "The runtime exited · spawn failed: node not found on PATH".into(),
            };
            app.session.status = RunStatus::Failed;
        }),
        ("light", |app| {
            app.session = fixtures::chat();
            app.scheme = ColorScheme::Light;
            app.phase = RuntimePhase::Idle;
        }),
        ("workspaces", |app| {
            app.workspaces = fixtures::panel_workspaces();
            app.view = View::Workspaces;
            app.phase = RuntimePhase::Idle;
        }),
        ("automation", |app| {
            app.automation = fixtures::panel_tasks();
            app.view = View::Automation;
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-installed", |app| {
            app.profile = Some(fixtures::panel_profile());
            app.connectors = fixtures::panel_connectors();
            app.sdk_plugins = Some(fixtures::sdk_plugins());
            app.sdk_connectors = Some(fixtures::sdk_connectors());
            app.sdk_bundles = Some(fixtures::sdk_bundles());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.phase = RuntimePhase::Idle;
        }),
        ("connector-auth", |app| {
            app.profile = Some(fixtures::panel_profile());
            app.connectors = fixtures::panel_connectors();
            app.sdk_connectors = Some(fixtures::sdk_connectors());
            app.connector_auth = Some(crate::app::ConnectorAuth {
                server: "linear".into(),
                attempt: "attempt-1".into(),
                phase: "waiting-browser".into(),
                url: Some("https://mcp.linear.app/authorize?state=demo".into()),
                error: None,
            });
            app.overlay = Overlay::ConnectorAuth;
            app.open_extensions(crate::app::ExtensionsTab::Connectors);
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-connectors", |app| {
            app.session = fixtures::chat();
            app.connectors = fixtures::panel_connectors();
            app.sdk_connectors = Some(fixtures::sdk_connectors());
            app.open_extensions(crate::app::ExtensionsTab::Connectors);
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-config", |app| {
            app.session = fixtures::chat();
            app.settings_namespaces = Some(fixtures::settings_namespaces());
            app.settings_tab = crate::app::SettingsTab::Config;
            app.select_settings(0);
            app.toggle_settings_reset("ui-settings:mode");
            app.credential_info = Some(std::collections::BTreeMap::from([(
                "DEEPSEEK_API_KEY".into(),
                crate::host_state::CredentialStatus {
                    configured: true,
                    writable: true,
                    source: Some("file".into()),
                    masked: Some("sk-…9f2a".into()),
                },
            )]));
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-permissions", |app| {
            app.session = fixtures::chat();
            app.settings_namespaces = Some(vec![fixtures::permission_namespace()]);
            app.settings_tab = crate::app::SettingsTab::Permissions;
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),
        ("file-editor", |app| {
            app.session = fixtures::chat();
            app.inspector_open = true;
            app.file_preview = Some(crate::app::FilePreview {
                relative: "apps/rune/src/main.rs".into(),
                text: "fn main() {\n    run();\n}\n".into(),
                truncated: false,
            });
            app.file_editor = rune::TextEdit::new("fn main() {\n    run();\n}\n");
            app.file_editor_path = Some("apps/rune/src/main.rs".into());
            app.file_editor_root = Some(app.config.workspace.clone());
            app.overlay = Overlay::FileEditor;
            app.phase = RuntimePhase::Idle;
        }),
        ("session-menu", |app| {
            app.session = fixtures::chat();
            app.overlay = Overlay::SessionMenu {
                id: app.session.id.clone(),
                title: app.session.title.clone(),
            };
            app.phase = RuntimePhase::Idle;
        }),
        ("sidebar-unread", |app| {
            app.session = fixtures::chat();
            let mut other = fixtures::chat();
            other.id = "session-unread".into();
            other.title = "Changes to the watchdog timer".into();
            other.status = RunStatus::Idle;
            app.session_state.manual_unread.insert(other.id.clone());
            let current_id = app.session.id.clone();
            let current_at = app.session.updated_at;
            app.session_state.read_at.insert(current_id, current_at);
            app.saved = vec![other];
            app.phase = RuntimePhase::Idle;
        }),
        ("rename-session", |app| {
            app.session = fixtures::chat();
            app.rename_field = rune::TextEdit::new("Reconnect stream handling");
            app.overlay = Overlay::RenameSession {
                id: app.session.id.clone(),
            };
            app.phase = RuntimePhase::Idle;
        }),
        ("commands", |app| {
            app.session = fixtures::chat();
            app.draft = rune::TextEdit::new("/co");
            app.commands = vec![
                crate::host_state::CommandInfo {
                    name: "compact".into(),
                    description: "Compact context".into(),
                    hint: Some("[instructions]".into()),
                },
                crate::host_state::CommandInfo {
                    name: "goal".into(),
                    description: "Set a goal".into(),
                    hint: Some("[objective]".into()),
                },
            ];
            app.phase = RuntimePhase::Idle;
        }),
        ("feedback", |app| {
            app.session = fixtures::chat();
            app.feedback_target = Some(("assistant-0".into(), "negative".into()));
            app.feedback_category = Some("task-result".into());
            app.feedback_note = rune::TextEdit::new("The regression test misses the timer case.");
            app.overlay = Overlay::Feedback {
                rating: "negative".into(),
            };
            app.phase = RuntimePhase::Idle;
        }),
        ("attach-image", |app| {
            app.session = fixtures::chat();
            app.attachment_path = rune::TextEdit::new("/home/me/diagram.png");
            app.overlay = Overlay::AttachImage;
            app.phase = RuntimePhase::Idle;
        }),
        ("attachment", |app| {
            app.session = fixtures::chat();
            app.draft = rune::TextEdit::new("Explain this diagram");
            app.attachments = vec![
                crate::app::StagedAttachment::Image(crate::app::ImageAttachment { name: "diagram.png".into(), mime: "image/png".into(), data: "AAAA".into() }),
                crate::app::StagedAttachment::Image(crate::app::ImageAttachment { name: "chart.png".into(), mime: "image/png".into(), data: "BBBB".into() }),
            ];
            app.phase = RuntimePhase::Idle;
        }),
        ("attachment-file", |app| {
            app.session = fixtures::chat();
            app.draft = rune::TextEdit::new("Summarize this report");
            app.attachments = vec![crate::app::StagedAttachment::File(crate::app::FileAttachment { name: "report.pdf".into(), receipt_id: "receipt-fixture".into(), bytes: 184_320 })];
            app.phase = RuntimePhase::Idle;
        }),
        ("file-drop", |app| {
            app.session = fixtures::chat();
            app.draft = rune::TextEdit::new("Explain this diagram");
            let dropped = std::env::temp_dir().join("dsh-rune-dropped-diagram.png");
            let _ = std::fs::write(&dropped, [137, 80, 78, 71]);
            let mut tx = rune::Tx::default();
            app.accept_dropped_paths(&[dropped], &mut tx);
            app.phase = RuntimePhase::Idle;
        }),
        ("attach-file", |app| {
            app.session = fixtures::chat();
            app.attach_file_path = rune::TextEdit::new("/home/me/report.pdf");
            app.overlay = Overlay::AttachFile;
            app.phase = RuntimePhase::Idle;
        }),
        ("reference-completion", |app| {
            app.session = fixtures::chat();
            app.draft = rune::TextEdit::new("Review @comp");
            app.files = vec![
                crate::workspace_files::FileEntry {
                    name: "composer.rs".into(),
                    relative: "apps/rune/src/ui/composer.rs".into(),
                    dir: false,
                    depth: 4,
                    bytes: 9_800,
                },
                crate::workspace_files::FileEntry {
                    name: "compare.ts".into(),
                    relative: "packages/util/compare.ts".into(),
                    dir: false,
                    depth: 3,
                    bytes: 2_100,
                },
            ];
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-discover", |app| {
            app.session = fixtures::chat();
            app.open_extensions(crate::app::ExtensionsTab::Discover);
            app.market_indexes = Some(fixtures::market_indexes());
            app.market_page = Some(fixtures::market_page());
            app.market_selected = Some("https://example.com/index.json".into());
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-discover-detail", |app| {
            app.session = fixtures::chat();
            app.open_extensions(crate::app::ExtensionsTab::Discover);
            app.market_indexes = Some(fixtures::market_indexes());
            app.market_page = Some(fixtures::market_page());
            app.market_detail = Some(fixtures::market_detail());
            app.overlay = Overlay::MarketDetail;
            app.phase = RuntimePhase::Idle;
        }),
        ("review-prs", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.forge_readiness = Some(crate::review::ForgeReadiness::Ready {
                host: "github.com".into(),
                user: "arggon".into(),
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("review-prs-signin", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.forge_readiness = Some(crate::review::ForgeReadiness::Unauthenticated {
                host: "github.com".into(),
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("pr-diff", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.pr_diff_number = Some(412);
            app.pr_diff = Some("diff --git a/src/stream.ts b/src/stream.ts\nindex 1a2b3c4..5d6e7f8 100644\n--- a/src/stream.ts\n+++ b/src/stream.ts\n@@ -42,7 +42,9 @@ export function watch(stream, onEvent) {\n-  setTimeout(connect, 25_000)\n+  if (closed) return\n+  setTimeout(connect, 25_000)\n".into());
            app.overlay = Overlay::PullDiff;
            app.phase = RuntimePhase::Idle;
        }),
        ("pr-review", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.pr_review_body = rune::TextEdit::new(
                "The reconnect guard looks correct; please add a cancellation test.",
            );
            app.overlay = Overlay::PrReview {
                number: 412,
                approve: false,
            };
            app.phase = RuntimePhase::Idle;
        }),
        ("pr-inline", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.pr_inline_path = rune::TextEdit::new("src/stream.ts");
            app.pr_inline_line = rune::TextEdit::new("44");
            app.pr_inline_body =
                rune::TextEdit::new("This guard should also cover the cancelled state.");
            app.overlay = Overlay::PrInline { number: 412 };
            app.phase = RuntimePhase::Idle;
        }),
        ("todos", |app| {
            app.session = fixtures::chat();
            app.session.todos = vec![
                crate::model::session::TodoItem {
                    content: "Trace the reconnect path".into(),
                    status: crate::model::TodoStatus::Completed,
                },
                crate::model::session::TodoItem {
                    content: "Add the half-open regression test".into(),
                    status: crate::model::TodoStatus::InProgress,
                },
                crate::model::session::TodoItem {
                    content: "Run the event-stream suite".into(),
                    status: crate::model::TodoStatus::Pending,
                },
            ];
            app.phase = RuntimePhase::Idle;
        }),
        ("markdown", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.get_mut(1)
                && let Some(crate::model::Item::Assistant { text, .. }) = turn
                    .items
                    .iter_mut()
                    .find(|item| matches!(item, crate::model::Item::Assistant { .. }))
            {
                *text = "## Results\n\n| Suite | Passed | Time |\n| --- | ---: | ---: |\n| unit | 158 | 0.18s |\n| sdk | 693 | 42s |\n\n```ts\nconst watcher = watch(stream)\nexpect(watcher.reconnects).toBe(1)\n```\n".to_string();
            }
            app.phase = RuntimePhase::Idle;
        }),
        ("action-card", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.get_mut(1)
                && let Some(crate::model::Item::Assistant { text, .. }) = turn
                    .items
                    .iter_mut()
                    .find(|item| matches!(item, crate::model::Item::Assistant { .. }))
            {
                text.push_str("\n\n```action-card\n{\"action\":\"enable_official_plugin\",\"title\":\"Linear issues\",\"brief\":\"Browse and triage Linear issues from this session.\",\"details\":{\"name\":\"@acme/dsh-linear\"}}\n```\n");
            }
            app.phase = RuntimePhase::Idle;
        }),
        ("failed-turn", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.first_mut() {
                turn.status = crate::model::TurnStatus::Error("connection reset".into());
                turn.items.push(crate::model::Item::Notice {
                    level: crate::model::NoticeLevel::Error,
                    text: "The model request failed: connection reset".into(),
                });
            }
            app.phase = RuntimePhase::Idle;
        }),
        ("about", |app| {
            app.session = fixtures::chat();
            app.overlay = Overlay::About;
            app.phase = RuntimePhase::Idle;
        }),
        ("queued", |app| {
            app.session = fixtures::chat();
            app.session.queued = Some("Also update the changelog and docs.".into());
            app.queued_id = Some("queued-fixture".into());
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-skills", |app| {
            app.session = fixtures::chat();
            app.open_extensions(crate::app::ExtensionsTab::Skills);
            app.skill_query = rune::TextEdit::new("dsh");
            app.skills = Some(vec![
                crate::host_state::SkillInfo {
                    name: "dsh-doc".into(),
                    description: "Answer questions and design plugins for DeepSeek Harness.".into(),
                    when_to_use: Some("The task is about DSH itself.".into()),
                    source: "filesystem".into(),
                    provider: "skill-filesystem".into(),
                    model_invocable: true,
                    user_invocable: true,
                },
                crate::host_state::SkillInfo {
                    name: "office".into(),
                    description: "Create, read, edit, and render Office documents and PDFs.".into(),
                    when_to_use: None,
                    source: "upstream".into(),
                    provider: "upstream-skills".into(),
                    model_invocable: true,
                    user_invocable: false,
                },
            ]);
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-account", |app| {
            app.session = fixtures::chat();
            app.account_state = Some(crate::host_state::AccountState {
                status: "credential-stored".into(),
                usage_url: "https://platform.deepseek.com/usage".into(),
                top_up_url: "https://platform.deepseek.com/top_up".into(),
                attempt: None,
                attempt_id: None,
                attempt_url: None,
            });
            app.account_profile = Some(crate::host_state::AccountProfile {
                name: Some("Gonzalo Arganaraz".into()),
                contact: Some("gon***@example.com".into()),
                avatar: None,
            });
            app.account_balance = Some(crate::host_state::AccountBalance {
                wallets: vec!["USD 12.40".into()],
                bonus: vec!["USD 2.00".into()],
            });
            app.account_notifications = vec![crate::host_state::AccountNotification {
                id: "notice-1".into(),
                title: "A new model is available".into(),
                body: "deepseek-v4-pro is now available for account routes.".into(),
                actions: vec![crate::host_state::AccountNotificationAction {
                    label: "View account".into(),
                    target: "app_route".into(),
                }],
            }];
            app.settings_tab = crate::app::SettingsTab::Account;
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-account-signin", |app| {
            app.session = fixtures::chat();
            app.account_state = Some(crate::host_state::AccountState {
                status: "signed-out".into(),
                usage_url: "https://platform.deepseek.com/usage".into(),
                top_up_url: "https://platform.deepseek.com/top_up".into(),
                attempt: Some("waiting-browser".into()),
                attempt_id: Some("attempt-1".into()),
                attempt_url: Some("https://platform.deepseek.com/sign_in?demo".into()),
            });
            app.settings_tab = crate::app::SettingsTab::Account;
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-shortcuts", |app| {
            app.session = fixtures::chat();
            app.settings_tab = crate::app::SettingsTab::Shortcuts;
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-runtime", |app| {
            app.session = fixtures::chat();
            app.settings_tab = crate::app::SettingsTab::Runtime;
            app.update_check = Some(("0.2.3-alpha.4".into(), "0.2.3-alpha.4".into()));
            app.remote_doc.profiles.push(crate::remote_profile::RemoteProfile {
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
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Ready;
            app.stderr_tail = String::new();
        }),
        ("settings-models", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.connectors = fixtures::panel_connectors();
            app.sdk_presets = Some(fixtures::sdk_presets());
            app.settings_namespaces = Some(vec![fixtures::subagent_namespace()]);
            app.settings_tab = crate::app::SettingsTab::Models;
            app.overlay = Overlay::Settings;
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
        ("install-plugin-failed", |app| {
            app.profile = Some(fixtures::panel_profile());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.plugin_field = rune::TextEdit::new("@acme/dsh-tools");
            app.plugin_enabled_choice = false;
            app.plugin_failure = Some("pnpm install failed: ETARGET no matching version found for @acme/dsh-tools".into());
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
            app.set_activity_drill_down(crate::app::ActivityDrillDown::Step {
                turn: 1,
                step: 1,
            });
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
            app.phase = RuntimePhase::Idle;
        }),
        ("environment", |app| {
            app.session = fixtures::trajectory_session();
            app.session.trajectory.tasks = vec![
                crate::trajectory::TaskRecord { id: "task-1".into(), subject: "Map the event stream".into(), status: "in_progress".into(), owner: Some("lead".into()), revision: 2, description: "Trace reconnect handling".into(), owner_name: Some("lead".into()), blocked_by: vec![], ready: false },
                crate::trajectory::TaskRecord { id: "task-2".into(), subject: "Write regression test".into(), status: "pending".into(), owner: None, revision: 1, description: String::new(), owner_name: None, blocked_by: vec!["task-1".into()], ready: false },
                crate::trajectory::TaskRecord { id: "task-3".into(), subject: "Audit the session store".into(), status: "completed".into(), owner: Some("scout".into()), revision: 3, description: String::new(), owner_name: Some("scout".into()), blocked_by: vec![], ready: false },
            ];
            app.session.trajectory.jobs = vec![
                crate::trajectory::JobRecord { id: "job-1".into(), kind: "bash".into(), label: "cargo test".into(), started_ms: 1_000, finished_ms: Some(2_800), ok: true, detail: "exit code: 0".into(), status: "completed".into(), exit_code: Some(0) },
                crate::trajectory::JobRecord { id: "job-2".into(), kind: "bash".into(), label: "cargo clippy".into(), started_ms: 3_000, finished_ms: None, ok: false, detail: String::new(), status: String::new(), exit_code: None },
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
        ("profile-editor", |app| {
            app.session = fixtures::chat();
            app.profile_files = Some(fixtures::panel_profile_files());
            app.profile_draft = rune::TextEdit::new(
                "# Your patch layer for this dsh profile, applied after every bundle layer:\n# a top-level YAML array of loader patch entries (id-targeted config\n# overrides, disables, and insert lists; `!!js` expressions allowed).\n- id: agent-default-model\n  name: \"@deepseek-ai/dsh-agent-default-model\"\n  config:\n    provider: deepseek-official\n    model: deepseek-v4-pro\n    reasoningEffort: high\n- id: office-kit\n  name: \"@deepseek-ai/dsh-office-kit\"\n  disabled: true\n",
            );
            app.overlay = Overlay::ProfileEditor;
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
        ("connector-form-edit", |app| {
            app.session = fixtures::chat();
            app.profile_files = Some(fixtures::panel_profile_files());
            app.connector_edit_id = Some("mcp-github".into());
            app.connector_server = rune::TextEdit::new("github");
            app.connector_command = rune::TextEdit::new("npx");
            app.connector_args = rune::TextEdit::new("-y @modelcontextprotocol/server-github");
            app.connector_env = rune::TextEdit::new("GITHUB_TOKEN=ghp_example");
            app.overlay = Overlay::AddConnector;
            app.phase = RuntimePhase::Idle;
        }),
    ]
}
