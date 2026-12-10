//! Phase D PART 1 fixture scenes, merged into the registry by `scenes`.

use crate::app::{App, Overlay, RuntimePhase, View};
use crate::model::fixtures;

use super::scenes::Scene;

/// Worst-case composer fixture: every chip the bar can show at once,
/// with the longest permission preset, the longest catalog model id,
/// a context-pressure meter, and several staged attachments.
fn worst_case_composer(app: &mut App, inspector: bool) {
    app.session = fixtures::chat();
    app.session.permission = Some("danger-full-access".into());
    app.session.sandbox = Some("danger-full-access".into());
    app.session.plan = true;
    if let Some(route) = app.session.route.as_mut() {
        route.model = "deepseek-v4.1-flash".into();
    }
    app.session.context_pressure = Some(crate::model::context_meter::ContextPressure {
        pressure_tokens: Some(115_000),
        projected_tokens: Some(118_000),
        context_window: Some(128_000),
    });
    app.sdk_presets = Some(fixtures::sdk_presets());
    // The draft sync restores the saved draft for the session id on the
    // first tick, so seed the saved draft as well as the live edit.
    let draft = "Fix the flaky reconnect and keep the sidebar updating";
    app.session_state
        .drafts
        .insert(app.session.id.clone(), draft.to_string());
    app.draft = rune::TextEdit::new(draft);
    // Keep the sidebar drawer from dimming the narrow render; the
    // inspector variant keeps the sidebar the tier math expects.
    app.sidebar_open = inspector;
    for name in [
        "quarterly-reconnect-report.pdf",
        "event-stream-trace-capture.txt",
        "watchdog-silence-timer.diff",
        "support-bundle-for-reconnect-repro.zip",
    ] {
        app.attachments.push(crate::app::StagedAttachment::File(
            crate::app::FileAttachment {
                name: name.into(),
                receipt_id: format!("receipt-{name}"),
                bytes: 2048,
            },
        ));
    }
    if inspector {
        app.inspector_open = true;
        app.files = fixtures::panel_files();
        app.file_tree_expanded = fixtures::panel_expanded_folders();
        app.environment = fixtures::panel_environment();
    }
    app.phase = RuntimePhase::Idle;
}

/// Installed Extensions with the Extensions search prefilled; the profile
/// carries the disabled Rune-patch `llm-zen-proxy` row the search finds.
fn extensions_search_scene(app: &mut App, query: &str) {
    app.settings_namespaces = Some(fixtures::settings_namespaces());
    app.credential_info = Some(std::collections::BTreeMap::from([(
        "DEEPSEEK_API_KEY".into(),
        crate::host_state::CredentialStatus {
            configured: true,
            writable: true,
            source: Some("file".into()),
            masked: Some("sk-\u{2026}9f2a".into()),
        },
    )]));
    let mut profile = fixtures::panel_profile();
    profile.plugins.push(crate::dsh_state::PluginRow {
        section: "sdk-rune".into(),
        id: "llm-zen-proxy".into(),
        package: "@deepseek-ai/dsh-llm-zen-proxy".into(),
        state: crate::dsh_state::PluginState::Disabled,
        rune_patch: true,
    });
    app.profile = Some(profile);
    app.connectors = fixtures::panel_connectors();
    app.sdk_plugins = Some(fixtures::sdk_plugins());
    app.sdk_connectors = Some(fixtures::sdk_connectors());
    app.sdk_bundles = Some(fixtures::sdk_bundles());
    app.extensions_query = rune::TextEdit::new(query);
    app.open_extensions(crate::app::ExtensionsTab::Installed);
    app.phase = RuntimePhase::Idle;
}

/// Additional fixture scenes.
/// Inspector Files with a nested tree in depth-first pre-order (folders
/// before files among siblings, children directly beneath their folder) and
/// a nested file selected with its preview showing.
fn inspector_files_tree_scene(app: &mut App) {
    app.session = fixtures::chat();
    app.inspector_open = true;
    app.inspector_tab = crate::app::InspectorTab::Files;
    app.environment = fixtures::panel_environment();
    let entry = |name: &str, relative: &str, dir: bool, depth: usize| crate::workspace_files::FileEntry {
        name: name.into(),
        relative: relative.into(),
        dir,
        depth,
        bytes: 0,
    };
    app.files = vec![
        entry("apps", "apps", true, 0),
        entry("rune", "apps/rune", true, 1),
        entry("docs", "apps/rune/docs", true, 2),
        entry("guide.md", "apps/rune/docs/guide.md", false, 3),
        entry("src", "apps/rune/src", true, 2),
        entry("ui", "apps/rune/src/ui", true, 3),
        entry("timeline.rs", "apps/rune/src/ui/timeline.rs", false, 4),
        entry("main.rs", "apps/rune/src/main.rs", false, 3),
        entry("Cargo.toml", "apps/rune/Cargo.toml", false, 2),
        entry("README.md", "apps/rune/README.md", false, 2),
    ];
    app.file_tree_expanded = ["apps", "apps/rune", "apps/rune/docs", "apps/rune/src", "apps/rune/src/ui"].into_iter().map(str::to_string).collect();
    app.selected_file = Some("apps/rune/src/ui/timeline.rs".into());
    let preview = fixtures::panel_preview();
    app.file_preview = Some(crate::app::FilePreview {
        relative: "apps/rune/src/ui/timeline.rs".into(),
        text: preview.text,
        truncated: preview.truncated,
    });
    app.phase = RuntimePhase::Idle;
}

/// Inspector Files tree over a root-level mix, for the collapsed and
/// one-folder-expanded states. The expanded set is seeded explicitly.
fn inspector_files_tree_roots_scene(app: &mut App, expanded: &[&str]) {
    app.session = fixtures::chat();
    app.inspector_open = true;
    app.inspector_tab = crate::app::InspectorTab::Files;
    app.environment = fixtures::panel_environment();
    let entry = |name: &str, relative: &str, dir: bool, depth: usize| crate::workspace_files::FileEntry {
        name: name.into(),
        relative: relative.into(),
        dir,
        depth,
        bytes: 0,
    };
    app.files = vec![
        entry("apps", "apps", true, 0),
        entry("rune", "apps/rune", true, 1),
        entry("main.rs", "apps/rune/main.rs", false, 2),
        entry("docs", "docs", true, 0),
        entry("guide.md", "docs/guide.md", false, 1),
        entry("src", "src", true, 0),
        entry("main.rs", "src/main.rs", false, 1),
        entry("README.md", "README.md", false, 0),
    ];
    app.file_tree_expanded = expanded.iter().map(|path| path.to_string()).collect();
    app.phase = RuntimePhase::Idle;
}

fn inspector_files_tree_collapsed_scene(app: &mut App) {
    inspector_files_tree_roots_scene(app, &[]);
}

fn inspector_files_tree_expanded_scene(app: &mut App) {
    inspector_files_tree_roots_scene(app, &["apps"]);
}

/// Inspector narrowed to about 180pt with a preview whose long tokens have
/// no spaces to wrap at: the pane must break them inside its own width.
fn inspector_preview_narrow_scene(app: &mut App) {
    app.session = fixtures::chat();
    app.inspector_open = true;
    app.inspector_tab = crate::app::InspectorTab::Files;
    app.inspector_width = 180.0;
    app.environment = fixtures::panel_environment();
    app.files = fixtures::panel_files();
    app.file_tree_expanded = fixtures::panel_expanded_folders();
    app.selected_file = Some("AGENTS.md".into());
    app.file_preview = Some(crate::app::FilePreview {
        relative: "AGENTS.md".into(),
        text: "See .agents/notes/implemented/architecture/2026-08-31-released-session-format-migrations.md for the full migration record.\nAveryveryverylongtokenwithoutanyspacesatallthatexceedsthenarrowinspectorwidthbyalot and normal words after it.\nShort line.\n".into(),
        truncated: false,
    });
    app.phase = RuntimePhase::Idle;
}
/// Inspector at its 280pt minimum width with a PNG selected: the
/// selected row's actions wrap onto their own sub-row inside the pane
/// and the decoded image fills the preview pane.
fn inspector_image_narrow_scene(app: &mut App) {
    app.session = fixtures::chat();
    app.inspector_open = true;
    app.inspector_tab = crate::app::InspectorTab::Files;
    app.inspector_width = 280.0;
    app.environment = fixtures::panel_environment();
    let entry = |name: &str, relative: &str, dir: bool, depth: usize| crate::workspace_files::FileEntry {
        name: name.into(),
        relative: relative.into(),
        dir,
        depth,
        bytes: 0,
    };
    app.files = vec![
        entry("docs", "docs", true, 0),
        entry("action-card.png", "docs/action-card.png", false, 1),
        entry("README.md", "docs/README.md", false, 1),
        entry("spikes", "spikes", true, 0),
    ];
    app.file_tree_expanded = ["docs"].into_iter().map(str::to_string).collect();
    app.selected_file = Some("docs/action-card.png".into());
    app.file_preview = Some(crate::app::FilePreview {
        relative: "docs/action-card.png".into(),
        text: String::new(),
        truncated: false,
    });
    app.image_cache = Some(std::sync::Arc::new(rune::ImageCache::new(std::sync::Arc::new(|| {}))));
    app.file_image = std::fs::read("docs/action-card.png").ok().map(|bytes| std::sync::Arc::from(bytes.into_boxed_slice()));
    if let (Some(cache), Some(bytes)) = (&app.image_cache, &app.file_image) {
        let image = cache.load(bytes.clone()); let _ = image.wait();
        app.file_image_handle = Some(image); app.file_image_ready_seen = true;
    }
    app.phase = RuntimePhase::Idle;
}

fn inspector_preview_error_scene(app: &mut App) {
    app.session = fixtures::chat();
    app.inspector_open = true;
    app.inspector_tab = crate::app::InspectorTab::Files;
    app.environment = fixtures::panel_environment();
    app.files = fixtures::panel_files();
    app.file_tree_expanded = fixtures::panel_expanded_folders();
    app.selected_file = Some("apps/rune/src/main.rs".into());
    app.file_preview = None;
    app.file_preview_error = Some(crate::app::FilePreviewError {
        relative: "apps/rune/src/main.rs".into(),
        message: "binary file".into(),
    });
    app.phase = RuntimePhase::Idle;
}

pub static EXTRA_SCENES: &[Scene] = &[
        ("model-picker", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            let favorite = crate::model_picker::model_key("deepseek-official", "deepseek-v4-pro");
            app.session_state.model_favorites.insert(favorite.clone());
            app.session_state.model_recents = vec![crate::model_picker::model_key("deepseek-account", "deepseek-flash")];
            app.session_state.model_reasoning.insert(favorite, "high".into());
            app.overlay = Overlay::Model;
            app.phase = RuntimePhase::Idle;
        }),
        ("manage-models", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.session_state.model_hidden.insert(crate::model_picker::model_key("deepseek-account", "deepseek-v4-pro"));
            app.overlay = Overlay::ManageModels;
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-custom-form", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("custom");
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-opencode-zen-form", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("opencode-zen");
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-detected-models", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("moonshotai");
            let detected = vec![
                "kimi-k3".to_owned(),
                "kimi-k2".to_owned(),
                "moonshot-v1-8k".to_owned(),
            ];
            app.provider_form_detect_filter = rune::TextEdit::new("kimi");
            app.provider_form_detection_selection =
                ["kimi-k3".to_owned(), "kimi-k2".to_owned()].into_iter().collect();
            app.provider_form_detection = crate::app::ModelDetectionState::Done(detected);
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-zen-proxy-form", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("opencode-zen-proxy");
            let detected = vec![
                "muse-ember-1.1-free".to_owned(),
                "big-pickle".to_owned(),
                "deepseek-v4.1-flash".to_owned(),
            ];
            app.provider_form_detection_selection = detected.iter().cloned().collect();
            app.provider_form_detection = crate::app::ModelDetectionState::Done(detected);
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-opencode-go-form", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("opencode-go");
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-opencode-go-catalog-models", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("opencode-go");
            app.provider_form_models = rune::TextEdit::new("muse-ember-1.1-free");
            app.phase = RuntimePhase::Idle;
        }),
        ("integrations-zen-proxy-unreachable", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.overlay = Overlay::Integrations;
            app.open_integrations_template("opencode-zen-proxy");
            app.provider_form_detection_auto_zen = true;
            app.provider_form_detection = crate::app::ModelDetectionState::Failed(
                crate::model_detection::ModelDetectionError::Network,
            );
            app.phase = RuntimePhase::Idle;
        }),
        ("provider-detail", |app| {
            app.session = fixtures::chat();
            let mut profile = fixtures::panel_profile();
            profile.routes.push(crate::dsh_state::ProviderRoute {
                provider: "moonshotai".to_owned(),
                label: "Moonshot AI".to_owned(),
                models: vec!["kimi-k3".to_owned(), "kimi-k2".to_owned()],
                model_efforts: std::collections::BTreeMap::new(),
            });
            app.profile = Some(profile);
            app.settings_tab = crate::app::SettingsTab::Models;
            app.provider_detail = Some("moonshotai".to_owned());
            let spec = crate::profile_config::ProviderSpec {
                provider: "moonshotai".to_owned(),
                display_name: "Moonshot AI".to_owned(),
                api: None,
                base_url: Some("https://api.moonshot.ai/v1".to_owned()),
                api_key_env: "MOONSHOT_API_KEY".to_owned(),
                models: vec!["kimi-k3".to_owned(), "kimi-k2".to_owned()],
            };
            app.provider_form_provider = rune::TextEdit::new(spec.provider.clone());
            app.provider_form_display_name = rune::TextEdit::new(spec.display_name.clone());
            app.provider_form_base_url = rune::TextEdit::new(spec.base_url.clone().unwrap_or_default());
            app.provider_form_api_key_env = rune::TextEdit::new(spec.api_key_env.clone());
            app.provider_form_models = rune::TextEdit::new(spec.models.join(", "));
            app.provider_detail_spec = Some(spec);
            app.credential_info = Some(std::collections::BTreeMap::from([(
                "MOONSHOT_API_KEY".to_string(),
                crate::host_state::CredentialStatus {
                    configured: true,
                    writable: true,
                    source: Some("managed".to_string()),
                    masked: Some("sk-\u{2026}moon".to_string()),
                },
            )]));
            let favorite = crate::model_picker::model_key("moonshotai", "kimi-k3");
            app.session_state.model_favorites.insert(favorite);
            app.overlay = Overlay::Settings;
            app.phase = RuntimePhase::Idle;
        }),        ("permission-dropdown", |app| {
            app.session = fixtures::chat();
            app.settings_namespaces = Some(vec![fixtures::permission_namespace()]);
            app.overlay = Overlay::PermissionMenu;
            app.phase = RuntimePhase::Idle;
        }),
        ("review-prs-signin", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.pull_requests = Some(fixtures::pull_requests());
            app.forge_readiness = Some(crate::review::ForgeReadiness::Unauthenticated {
                kind: crate::review::ForgeKind::GitHub,
                host: "github.com".into(),
            });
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
        ("install-plugin-progress", |app| {
            app.profile = Some(fixtures::panel_profile());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.plugin_field = rune::TextEdit::new("@acme/dsh-tools");
            app.plugin_install_ui.inspection = Some(crate::app::plugin_change::PluginInspection {
                spec: "@acme/dsh-tools".to_string(),
                accepted: true,
                name: Some("@acme/dsh-tools".to_string()),
                version: Some("1.2.3".to_string()),
                kind: Some("registry".to_string()),
                problem: None,
                reason: None,
            });
            app.plugin_busy = Some("@acme/dsh-tools".to_string());
            app.plugin_install_ui.active_request_id = Some("rune-install-1".to_string());
            app.plugin_install_ui.progress_phase = Some("installing".to_string());
            app.plugin_install_ui.progress_attempt = Some((1, 2));
            app.overlay = Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add,
            };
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
        ("changes-reverted", |app| {
            app.session = fixtures::review_session();
            if let Some(file) = app.session.review.files.first_mut()
                && let Some(hunk) = file.hunks.first_mut() {
                    hunk.state = crate::hunk::HunkState::Reverted;
                }
            app.view = View::Review;
            app.phase = RuntimePhase::Idle;
        }),
        ("changes-confirm", |app| {
            app.session = fixtures::review_session();
            app.view = View::Review;
            app.open_hunk_op(
                "packages/app/src/event-stream.ts".into(),
                Some(0),
                crate::hunk::HunkOp::Revert,
            );
            app.phase = RuntimePhase::Idle;
        }),
        ("schedule-create", |app| {
            app.session = fixtures::chat();
            app.automation = fixtures::panel_tasks();
            app.schedule_title = rune::TextEdit::new("Morning check");
            app.schedule_prompt = rune::TextEdit::new("Summarize what changed in this workspace and what needs attention today.");
            app.schedule_timing_value = rune::TextEdit::new("09:00");
            app.schedule_zone = rune::TextEdit::new("UTC");
            app.schedule_weekdays = rune::TextEdit::new("1,2,3,4,5");
            app.schedule_create_kind = "weekly".to_string();
            app.schedule_create_target = "new_once".to_string();
            app.overlay = Overlay::CreateSchedule;
            app.view = View::Automation;
            app.phase = RuntimePhase::Idle;
        }),
        ("delete-workspace-confirm", |app| {
            app.workspaces = fixtures::panel_workspaces();
            app.view = View::Workspaces;
            app.overlay = Overlay::DeleteWorkspace { id: "lumen".into(), title: "lumen".into() };
            app.phase = RuntimePhase::Idle;
        }),
        ("action-card-catalog", |app| {
            app.session = fixtures::chat();
            if let Some(turn) = app.session.turns.last_mut() {
                turn.items.push(crate::model::Item::Assistant {
                    id: "assistant-card-1".into(),
                    text: "A connector worth enabling:\n\n```action-card\n{\"action\":\"enable_official_plugin\",\"title\":\"Linear issues\",\"brief\":\"Browse and triage Linear issues from this session.\",\"details\":{\"name\":\"@deepseek-ai/dsh-linear\"}}\n```".into(),
                    reasoning: None, interrupted: false, at_ms: 1,
                });
                turn.items.push(crate::model::Item::Assistant {
                    id: "assistant-card-2".into(),
                    text: "```action-card\n{\"action\":\"enable_official_plugin\",\"title\":\"Feishu\",\"brief\":\"Use Feishu documents in conversations.\",\"details\":{\"name\":\"@deepseek-ai/dsh-feishu\"}}\n```".into(),
                    reasoning: None, interrupted: false, at_ms: 2,
                });
                turn.items.push(crate::model::Item::Assistant {
                    id: "assistant-card-3".into(),
                    text: "```action-card\n{\"action\":\"create_personalized_page\",\"title\":\"Counter\",\"brief\":\"Keep count of open pull requests.\",\"details\":{\"slot\":\"page\"}}\n```".into(),
                    reasoning: None, interrupted: false, at_ms: 3,
                });
            }
            app.card_details.insert("assistant-card-1".into(), crate::host_state::RecommendationDetails::Available {
                title: "Linear".into(),
                description: "Browse and triage Linear issues from this session.".into(),
                enabled: false, connector: true,
            });
            app.card_details.insert("assistant-card-2".into(), crate::host_state::RecommendationDetails::Installable {
                title: "Feishu".into(),
                description: "Use Feishu documents, messages, and other authorized features in conversations.".into(),
            });
            app.session.card_decisions.insert("assistant-card-1".into(), crate::model::session::CardDecision {
                phase: "failed".into(),
                error: Some("build-blocked".into()),
                pending_builds: vec!["esbuild".into(), "unrs-resolver".into()],
                ..Default::default()
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-connectors-official", |app| {
            app.session = fixtures::chat();
            app.connectors = fixtures::panel_connectors();
            app.sdk_connectors = Some(fixtures::sdk_connectors());
            app.sdk_bundles = Some(vec![crate::host_state::SdkBundle {
                name: "@deepseek-ai/dsh-linear".into(), enabled: true, installed: true,
                version: Some("0.2.3".into()), description: None, removable: true, optional: false,
            }]);
            app.official_connectors = Some(vec![
                crate::host_state::OfficialConnector {
                    package_name: "@deepseek-ai/dsh-feishu".into(), title: "Feishu".into(),
                    description: "Use Feishu documents, messages, and other authorized features in conversations.".into(),
                    icon: "data:image/svg+xml;base64,AA==".into(),
                },
                crate::host_state::OfficialConnector {
                    package_name: "@deepseek-ai/dsh-linear".into(), title: "Linear".into(),
                    description: "Issues, projects, and comments from Linear in conversations.".into(),
                    icon: "data:image/svg+xml;base64,BB==".into(),
                },
            ]);
            app.open_extensions(crate::app::ExtensionsTab::Connectors);
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-bundle-detail", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.sdk_plugins = Some(fixtures::sdk_plugins());
            app.sdk_bundles = Some(fixtures::sdk_bundles());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.open_bundle_detail("@deepseek-ai/dsh-base");
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-bundle-detail-not-installed", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.sdk_plugins = Some(fixtures::sdk_plugins());
            app.sdk_bundles = Some(fixtures::sdk_bundles());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.open_bundle_detail("@deepseek-ai/dsh-web");
            app.phase = RuntimePhase::Idle;
        }),
        ("install-bundle", |app| {
            app.profile = Some(fixtures::panel_profile());
            app.sdk_bundles = Some(fixtures::sdk_bundles());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.install_bundle("@deepseek-ai/dsh-subagent-codex");
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-bundle-detail-catalog", |app| {
            app.session = fixtures::chat();
            app.profile = Some(fixtures::panel_profile());
            app.sdk_plugins = Some(fixtures::sdk_plugins());
            app.sdk_bundles = Some(fixtures::sdk_bundles());
            app.open_extensions(crate::app::ExtensionsTab::Installed);
            app.open_bundle_detail("@deepseek-ai/dsh-subagent-codex");
            app.phase = RuntimePhase::Idle;
        }),
        ("skill-detail", |app| {
            app.session = fixtures::chat();
            app.open_extensions(crate::app::ExtensionsTab::Skills);
            app.skills = Some(vec![crate::host_state::SkillInfo {
                name: "dsh-doc".into(),
                description: "Answer questions and design plugins for DeepSeek Harness.".into(),
                when_to_use: Some("The task is about DSH itself.".into()),
                source: "filesystem".into(), provider: "skill-filesystem".into(),
                model_invocable: true, user_invocable: true,
            }]);
            app.skill_detail_name = Some("dsh-doc".into());
            app.skill_detail = Some(crate::host_state::SkillDetail {
                name: "dsh-doc".into(),
                description: "Answer questions and design plugins for DeepSeek Harness.".into(),
                when_to_use: Some("The task is about DSH itself.".into()),
                source: "filesystem".into(), provider: "skill-filesystem".into(),
                model_invocable: true, user_invocable: true,
                content: "# DSH documentation\n\nAnswer questions about the harness and design plugins against its capability seams.\n\n- Read the protocol types before wiring a client.\n- Keep registrations behind effects.".into(),
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("jobs", |app| {
            app.session = fixtures::trajectory_session();
            app.session.id = "sess-jobs".into();
            app.session.trajectory.jobs = vec![
                crate::trajectory::JobRecord { id: "bash-1".into(), kind: "bash".into(), label: "cargo test".into(), started_ms: 1_000, finished_ms: Some(2_800), ok: true, detail: "exit code: 0".into(), status: "completed".into(), exit_code: Some(0), progress: String::new(), output_total: 42 },
                crate::trajectory::JobRecord { id: "bash-2".into(), kind: "bash".into(), label: "cargo clippy".into(), started_ms: 3_000, finished_ms: None, ok: false, detail: String::new(), status: "running".into(), exit_code: None, progress: "lint 3/10".into(), output_total: 128 },
                crate::trajectory::JobRecord { id: "bash-3".into(), kind: "bash".into(), label: "cargo build --release".into(), started_ms: 4_000, finished_ms: None, ok: false, detail: String::new(), status: "stopping".into(), exit_code: None, progress: String::new(), output_total: 64 },
            ];
            app.jobs.session = Some("sess-jobs".into());
            app.jobs.live = app.session.trajectory.jobs.clone();
            app.jobs.observed = Some(crate::host_state::JobObservation {
                job_id: "bash-2".into(),
                text: "warning: unused variable `x`\nwarning: missing docs\nerror: lint failed\n".into(),
                next: 128,
                lossy: false,
                error: None,
            });
            app.jobs.kill_armed = Some("bash-2".into());
            app.expanded.insert("job-output-bash-2".into());
            app.inspector_open = true;
            app.inspector_tab = crate::app::InspectorTab::Environment;
            app.environment = fixtures::panel_environment();
            app.files = fixtures::panel_files();
            app.phase = RuntimePhase::Idle;
        }),
        ("ptc", |app| {
            app.session = fixtures::ptc_session();
            app.expanded.insert("tool-call-run-1".into());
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
                    started_ms: None,
                    finished_ms: None,
                    sub_calls: Vec::new(),
                });
            }
            app.expanded.insert("tool-call-diff".to_string());
            app.phase = RuntimePhase::Idle;
        }),
        ("composer-worst-case", |app| {
            worst_case_composer(app, false);
        }),
        ("composer-worst-case-inspector", |app| {
            worst_case_composer(app, true);
        }),
        ("offline-draft", |app| {
            app.session = fixtures::chat();
            let draft = "Reconnect the event stream and retry";
            app.session_state
                .drafts
                .insert(app.session.id.clone(), draft.to_string());
            app.draft = rune::TextEdit::new(draft);
            app.phase = RuntimePhase::Failed {
                message: "The runtime exited · spawn failed: node not found on PATH".into(),
            };
            app.session.status = crate::model::RunStatus::Failed;
        }),
        ("context-meter", |app| {
            app.session = fixtures::chat();
            app.session.context_pressure = Some(crate::model::context_meter::ContextPressure {
                pressure_tokens: Some(115_000),
                projected_tokens: Some(118_000),
                context_window: Some(128_000),
            });
            app.phase = RuntimePhase::Idle;
        }),
        ("review-prs-gitlab", |app| {
            app.session = fixtures::chat();
            app.view = View::Review;
            app.review_tab = crate::app::ReviewTab::PullRequests;
            app.forge_readiness = Some(crate::review::ForgeReadiness::Unauthenticated {
                kind: crate::review::ForgeKind::GitLab,
                host: "gitlab.example.com".into(),
            });
            app.prs_error = Some(crate::t!("review.gitlab_mr_unavailable").to_string());
            app.phase = RuntimePhase::Idle;
        }),
        ("extensions-installed-search", |app| {
            extensions_search_scene(app, "zen");
        }),
        ("extensions-installed-search-none", |app| {
            extensions_search_scene(app, "does-not-exist");
        }),
        ("inspector-files-tree", inspector_files_tree_scene),
        ("inspector-files-tree-collapsed", inspector_files_tree_collapsed_scene),
        ("inspector-files-tree-expanded", inspector_files_tree_expanded_scene),
        ("inspector-preview-narrow", inspector_preview_narrow_scene),
        ("inspector-image-narrow", inspector_image_narrow_scene),
        ("inspector-preview-error", inspector_preview_error_scene),
];
