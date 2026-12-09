//! Application entry points shared by the window host and headless tooling.

use crate::app::{App, Overlay, RuntimePhase, View};
use crate::model::{ColorScheme, RunStatus, Session, fixtures};

/// Set by the tray "Quit" item; drained by the frame poll.
static TRAY_QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The main window handle, used to hide to and restore from the tray.
static WINDOW: std::sync::Mutex<Option<rune::WindowHandle>> = std::sync::Mutex::new(None);

/// Remember the first native window.
pub fn set_window(handle: rune::WindowHandle) {
    if let Ok(mut window) = WINDOW.lock() {
        *window = Some(handle);
    }
}

/// Hide the main window without closing it.
pub fn hide_window() {
    if let Ok(window) = WINDOW.lock()
        && let Some(window) = window.as_ref()
    {
        window.hide();
    }
}

/// Show and focus the main window.
pub fn show_window() {
    if let Ok(window) = WINDOW.lock()
        && let Some(window) = window.as_ref()
    {
        window.show();
        window.focus();
    }
}

/// Drain a tray quit request.
pub fn take_tray_quit() -> bool {
    TRAY_QUIT.swap(false, std::sync::atomic::Ordering::AcqRel)
}

/// Install the system-tray icon for the app's lifetime.
pub fn install_tray(wake: rune::Waker) {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let inside = dx * dx + dy * dy <= 49.0;
            pixels.extend_from_slice(if inside {
                &[77, 148, 255, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    let icon = rune::TrayIcon::rgba(16, 16, pixels);
    let spec = rune::TraySpec::new("ai.dsh.rune", "DSH Rune", icon)
        .tooltip("DSH Rune")
        .menu_on_primary_click(true)
        .menu(vec![
            rune::TrayItem::action("show", "Show window"),
            rune::TrayItem::action("hide", "Hide to tray"),
            rune::TrayItem::action("new-window", "New window"),
            rune::TrayItem::action("quit", "Quit"),
        ]);
    match rune::Tray::new(spec, move |event| {
        match event {
            rune::TrayEvent::Activate { .. } => show_window(),
            rune::TrayEvent::Menu(id) => match id.as_str() {
                "show" => show_window(),
                "hide" => hide_window(),
                "quit" => {
                    TRAY_QUIT.store(true, std::sync::atomic::Ordering::Release);
                }
                "new-window" => {
                    if let Ok(executable) = std::env::current_exe() {
                        let _ = std::process::Command::new(executable).spawn();
                    }
                }
                _ => {}
            },
            _ => {}
        }
        wake();
    }) {
        Ok(tray) => std::mem::forget(tray),
        Err(error) => eprintln!("tray unavailable: {error}"),
    }
}

/// Generate a client-side session id in the reference client's format.
pub(crate) fn mint_session_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("session-{nanos:032x}")
}

/// Whether this process was started by Rune's headless tooling.
pub fn is_headless_run() -> bool {
    const FLAGS: &[&str] = &[
        "--snap",
        "--tree",
        "--scene",
        "--list-scenes",
        "--script",
        "--trace",
        "--strip",
        "--html",
        "--video",
        "--list-windows",
    ];
    std::env::args().any(|arg| FLAGS.iter().any(|flag| arg == *flag))
}

/// The window view: page, sidebar, content card, and modal layer.
pub fn view(app: &App, cx: &mut rune::Cx<App>) -> rune::El {
    let theme = app.theme(cx.system_dark());
    let width = cx
        .layout_size("app-root")
        .map(|size| size[0])
        .unwrap_or(1280.0);
    let show_sidebar = app.sidebar_open && width >= 940.0;
    crate::ui::shell::view(app, &theme, width, show_sidebar, cx.env().scale)
}

/// Session link from the process arguments.
///
/// Accepts `dsh://session/<id>`, `dsh://sessions/<id>`, and `--session <id>`.
pub fn launch_link() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--session" {
            return args.next().filter(|id| !id.is_empty());
        }
        if arg.starts_with("dsh://session/") || arg.starts_with("dsh://sessions/") {
            return Some(arg);
        }
    }
    None
}

/// Keyboard commands that are not owned by a focused control.
pub fn on_key(app: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    if event.is_command('n') {
        app.new_session();
        tx.instant();
        true
    } else if event.is_command('q') {
        app.request_quit(tx);
        true
    } else if event.is_command('b') {
        app.sidebar_open = !app.sidebar_open;
        true
    } else if event.is_command(',') {
        app.overlay = Overlay::Settings;
        true
    } else if event.is_command('i') {
        app.toggle_inspector();
        true
    } else if event.is_command('k') {
        app.overlay = Overlay::Actions;
        true
    } else if event.is_command('s') {
        if matches!(app.overlay, Overlay::FileEditor) {
            app.save_file_editor(tx);
            true
        } else {
            false
        }
    } else if event.is_command('f') {
        tx.focus("session-search", true);
        true
    } else if let Some(letter) = command_shift_letter(event) {
        match letter {
            't' => app.session_tab = crate::app::SessionTab::Trajectory,
            's' => app.session_tab = crate::app::SessionTab::Statistics,
            'c' => app.session_tab = crate::app::SessionTab::Chat,
            'f' => {
                app.settings_tab = crate::app::SettingsTab::Config;
                app.overlay = Overlay::Settings;
                app.request_settings();
            }
            'a' => {
                app.settings_tab = crate::app::SettingsTab::Account;
                app.overlay = Overlay::Settings;
                app.request_account();
            }
            'i' => app.toggle_inspector(),
            'k' => app.fork_session(tx),
            'l' => {
                app.view = View::Skills;
                app.request_skills();
            }
            'u' => {
                app.view = View::Plugins;
                app.check_plugin_updates();
            }
            'x' => {
                app.inspector_open = true;
                app.set_inspector_tab(crate::app::InspectorTab::Terminal);
            }
            _ => return false,
        }
        true
    } else if let Some(digit) = command_digit(event) {
        match digit {
            '1' => app.view = View::Session,
            '2' => app.view = View::Workspaces,
            '3' => app.view = View::Automation,
            '4' => app.view = View::Plugins,
            '6' => { app.view = View::Discover; app.request_market_indexes(); }
            '5' => app.view = View::Review,
            _ => return false,
        }
        true
    } else {
        false
    }
}

/// Match Ctrl+Shift+letter through either the command key or its text form.
fn command_shift_letter(event: &rune::KeyEvent) -> Option<char> {
    if !event.mods.cmd || !event.mods.shift {
        return None;
    }
    let letter = match &event.key {
        rune::Key::Command(letter) => *letter,
        rune::Key::Text(text) if text.len() == 1 => text.chars().next()?,
        _ => return None,
    };
    letter
        .is_ascii_alphabetic()
        .then(|| letter.to_ascii_lowercase())
}

/// Match Ctrl+1..5 whether the platform reports a command key or its text.
fn command_digit(event: &rune::KeyEvent) -> Option<char> {
    if !event.mods.cmd {
        return None;
    }
    match &event.key {
        rune::Key::Command(digit) if digit.is_ascii_digit() => Some(*digit),
        rune::Key::Text(text) if text.len() == 1 => {
            let digit = text.chars().next()?;
            digit.is_ascii_digit().then_some(digit)
        }
        _ => None,
    }
}

/// Export the fixture scenes for `AppSpec::scenes`.
pub fn scenes() -> &'static [(&'static str, fn(&mut App))] {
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
        ("working", |app| {
            app.session = fixtures::working();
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
        ("plugins", |app| {
            app.profile = Some(fixtures::panel_profile());
            app.connectors = fixtures::panel_connectors();
            app.sdk_plugins = Some(fixtures::sdk_plugins());
            app.sdk_connectors = Some(fixtures::sdk_connectors());
            app.sdk_bundles = Some(fixtures::sdk_bundles());
            app.view = View::Plugins;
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
            app.view = View::Plugins;
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-config", |app| {
            app.session = fixtures::chat();
            app.settings_namespaces = Some(fixtures::settings_namespaces());
            app.settings_tab = crate::app::SettingsTab::Config;
            app.select_settings(0);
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
            app.attachment = Some(crate::app::ImageAttachment {
                name: "diagram.png".into(),
                mime: "image/png".into(),
                data: "AAAA".into(),
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("attachment-file", |app| {
            app.session = fixtures::chat();
            app.draft = rune::TextEdit::new("Summarize this report");
            app.file_attachment = Some(crate::app::FileAttachment {
                name: "report.pdf".into(),
                receipt_id: "receipt-fixture".into(),
                bytes: 184_320,
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("attach-file", |app| {
            app.session = fixtures::chat();
            app.attach_file_path = rune::TextEdit::new("/home/me/report.pdf");
            app.overlay = Overlay::AttachFile;
            app.phase = RuntimePhase::Idle;
        }),
        ("references", |app| {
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
        ("discover", |app| {
            app.session = fixtures::chat();
            app.view = View::Discover;
            app.market_indexes = Some(fixtures::market_indexes());
            app.market_page = Some(fixtures::market_page());
            app.market_selected = Some("https://example.com/index.json".into());
            app.phase = RuntimePhase::Idle;
        }),
        ("discover-detail", |app| {
            app.session = fixtures::chat();
            app.view = View::Discover;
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
            app.overlay = Overlay::PrReview { number: 412, approve: false };
            app.phase = RuntimePhase::Idle;
        }),
        ("pr-inline", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.pr_inline_path = rune::TextEdit::new("src/stream.ts");
            app.pr_inline_line = rune::TextEdit::new("44");
            app.pr_inline_body = rune::TextEdit::new(
                "This guard should also cover the cancelled state.",
            );
            app.overlay = Overlay::PrInline { number: 412 };
            app.phase = RuntimePhase::Idle;
        }),
        ("todos", |app| {
            app.session = fixtures::chat();
            app.session.todos = vec![
                crate::model::session::TodoItem { content: "Trace the reconnect path".into(), status: crate::model::TodoStatus::Completed },
                crate::model::session::TodoItem { content: "Add the half-open regression test".into(), status: crate::model::TodoStatus::InProgress },
                crate::model::session::TodoItem { content: "Run the event-stream suite".into(), status: crate::model::TodoStatus::Pending },
            ];
            app.phase = RuntimePhase::Idle;
        }),
        ("markdown", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.get_mut(1)
                && let Some(crate::model::Item::Assistant { text, .. }) =
                    turn.items.iter_mut().find(|item| matches!(item, crate::model::Item::Assistant { .. }))
            {
                *text = "## Results\n\n| Suite | Passed | Time |\n| --- | ---: | ---: |\n| unit | 158 | 0.18s |\n| sdk | 693 | 42s |\n\n```ts\nconst watcher = watch(stream)\nexpect(watcher.reconnects).toBe(1)\n```\n".to_string();
            }
            app.phase = RuntimePhase::Idle;
        }),
        ("action-card", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.get_mut(1)
                && let Some(crate::model::Item::Assistant { text, .. }) =
                    turn.items.iter_mut().find(|item| matches!(item, crate::model::Item::Assistant { .. }))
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
        ("skills", |app| {
            app.session = fixtures::chat();
            app.view = crate::app::View::Skills;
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
        ("settings-runtime", |app| {
            app.session = fixtures::chat();
            app.settings_tab = crate::app::SettingsTab::Runtime;
            app.update_check = Some(("0.2.3-alpha.4".into(), "0.2.3-alpha.4".into()));
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Ready;
            app.stderr_tail = String::new();
        }),
        ("settings-models", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.connectors = fixtures::panel_connectors();
            app.sdk_presets = Some(fixtures::sdk_presets());
            app.settings_tab = crate::app::SettingsTab::Models;
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),
        ("settings-profile", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.connectors = fixtures::panel_connectors();
            app.profile_files = Some(fixtures::panel_profile_files());
            app.settings_tab = crate::app::SettingsTab::Profile;
            app.overlay = Overlay::Settings;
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
            app.view = View::Plugins;
            app.plugin_field = rune::TextEdit::new("@acme/dsh-tools");
            app.overlay = Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add,
            };
            app.phase = RuntimePhase::Idle;
        }),
        ("trajectory", |app| {
            app.session = fixtures::trajectory_session();
            app.session_tab = crate::app::SessionTab::Trajectory;
            app.phase = RuntimePhase::Idle;
        }),
        ("statistics", |app| {
            app.session = fixtures::trajectory_session();
            app.session_tab = crate::app::SessionTab::Statistics;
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
            app.inspector_open = true;
            app.inspector_tab = crate::app::InspectorTab::Environment;
            app.environment = fixtures::panel_environment();
            app.files = fixtures::panel_files();
            app.phase = RuntimePhase::Idle;
        }),
        ("actions", |app| {
            app.session = fixtures::chat();
            app.overlay = Overlay::Actions;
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
    ]
}
