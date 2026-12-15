//! Application state, runtime wiring, and the view entry point.

pub(crate) mod actions;
mod analytics;
mod analytics_events;
mod analytics_track;
mod bridge;
mod bridge_host;
mod bridge_host_cards;
mod bridge_host_handle;
mod bridge_session;
pub(crate) mod bundles;
pub(crate) mod claude_code_mods;
pub(crate) mod cot_translation;
mod delete_workspace;
mod diagnostics; mod element_picker;
mod draft_sync;
pub(crate) mod environment_selection;
mod failure;
mod forge;
mod helpers;
mod hunk;
pub(crate) mod im_bots;
mod jobs;
mod lifecycle;
mod lifecycle_account;
mod model_picker;
mod panels;
mod panels_pr;
pub(crate) mod plugin_change;
mod poll;
mod prefs;
mod prompt;
mod prompt_browser;
mod provider_forms;
pub(crate) mod read_aloud;
mod remote;
mod runtime_presentation;
mod sidechat;
pub(crate) use provider_forms::{ZEN_PROXY_TEMPLATE, is_shipped_provider};
pub(crate) use types::ModelDetectionState;
mod state;
mod state_default;
mod types;
mod update_binary;
mod voice;
mod workspace;
mod workspace_feedback;
mod workspace_worktree;
pub(crate) use prompt::current_goal;
pub use runtime_presentation::runtime_presentation;
pub use state::App;
pub use types::{
    ActivityDrillDown, ApprovalRequest, ConnectorAuth, ConnectorTransport, ExtensionsTab,
    FileAttachment, FilePreview, FilePreviewError, ImageAttachment, InspectorTab, Overlay,
    Question, QuestionOption, QuestionRequest, ReviewTab, RuntimePhase, SessionTab, SettingsTab,
    StagedAttachment, View,
}; pub(crate) use workspace_worktree::pool_relative_name;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::helpers::base64_encode;
    use super::{ActivityDrillDown, App, ExtensionsTab, Overlay, SessionTab, SettingsTab, View};

    #[test]
    fn starting_in_a_workspace_sets_the_session_directory() {
        let mut app = App {
            workspaces: vec![crate::dsh_state::Workspace {
                id: "ws-1".into(),
                title: "lumen".into(),
                path: "/work/lumen".into(),
                session_ids: Vec::new(),
                is_default: false,
            }],
            ..App::default()
        };
        app.start_in_workspace(0);
        assert_eq!(app.view, View::Session);
        assert_eq!(app.config.workspace, PathBuf::from("/work/lumen"));
        assert_eq!(app.session.workspace, "/work/lumen");
        assert_eq!(app.pending_cwd.as_deref(), Some("/work/lumen"));
    }

    #[test]
    fn open_settings_sets_the_tab_and_overlay_together() {
        let mut app = App::default();
        app.open_settings(SettingsTab::Runtime);
        assert_eq!(app.settings_tab, SettingsTab::Runtime);
        assert!(matches!(app.overlay, Overlay::Settings));
        app.open_settings(SettingsTab::Shortcuts);
        assert_eq!(app.settings_tab, SettingsTab::Shortcuts);
        assert!(matches!(app.overlay, Overlay::Settings));
    }

    #[test]
    fn language_row_persists_and_switches_the_catalog() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.set_language("zh", &mut tx);
        assert_eq!(app.session_state.language.as_deref(), Some("zh"));
        assert_eq!(crate::t!("language.title"), "语言");
        app.set_language("en", &mut tx);
        assert_eq!(crate::t!("language.title"), "Language");
        // Persisted tests above wrote the real state file; restore detect.
        app.session_state.language = None;
        app.session_state.save();
        crate::i18n::set_locale("en");
    }

    #[test]
    fn open_attach_chooser_opens_the_chooser() {
        let mut app = App::default();
        app.open_attach_chooser();
        assert!(matches!(app.overlay, Overlay::AttachChooser));
    }

    #[test]
    fn slash_commands_surface_goal_plan_compact_and_permission() {
        let mut app = App {
            commands: ["goal", "plan", "compact", "permission"]
                .iter()
                .map(|name| crate::host_state::CommandInfo {
                    name: (*name).to_string(),
                    description: String::new(),
                    hint: None,
                })
                .collect(),
            ..App::default()
        };
        let names = |app: &mut App, draft: &str| {
            app.draft = rune::TextEdit::new(draft);
            app.matching_commands()
                .iter()
                .map(|command| command.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&mut app, "/g"), ["goal"]);
        assert_eq!(names(&mut app, "/pl"), ["plan"]);
        assert_eq!(names(&mut app, "/pe"), ["permission"]);
        assert_eq!(names(&mut app, "/c"), ["compact"]);
        assert_eq!(names(&mut app, "/p"), ["plan", "permission"]);
        assert!(names(&mut app, "/missing").is_empty());
    }

    #[test]
    fn edit_current_goal_prefills_the_goal_edit_command() {
        let mut app = App::default();
        app.session
            .trajectory
            .goals
            .push(crate::trajectory::GoalRecord {
                id: "g1".into(),
                objective: "Ship it".into(),
                phase: "paused".into(),
                revision: 1,
                blocked_reason: None,
            });
        app.edit_current_goal();
        assert_eq!(app.draft.text, "/goal edit Ship it");
        app.session.trajectory.goals[0].phase = "complete".into();
        app.draft = rune::TextEdit::new("");
        app.edit_current_goal();
        assert_eq!(app.draft.text, "");
    }

    #[test]
    fn submitted_plan_requires_a_heading_title() {
        let (title, markdown) =
            crate::model::submitted_plan(r##"{"plan":"# Ship it\n\nSteps"}"##).expect("plan");
        assert_eq!(title, "Ship it");
        assert!(markdown.contains("Steps"));
        assert!(crate::model::submitted_plan(r##"{"plan":"no heading"}"##).is_none());
        assert!(crate::model::submitted_plan("not json").is_none());
    }

    #[test]
    fn bare_at_lists_recent_reference_paths_first() {
        let mut app = App {
            files: vec![
                crate::workspace_files::FileEntry {
                    name: "a.rs".into(),
                    relative: "src/a.rs".into(),
                    dir: false,
                    depth: 0,
                    bytes: 1,
                },
                crate::workspace_files::FileEntry {
                    name: "b.rs".into(),
                    relative: "src/b.rs".into(),
                    dir: false,
                    depth: 0,
                    bytes: 1,
                },
            ],
            ..App::default()
        };
        app.session.turn_mut(1, 100).changed_files = vec!["src/b.rs".into()];
        app.draft = rune::TextEdit::new("@");
        let paths: Vec<&str> = app
            .matching_files()
            .iter()
            .map(|file| file.relative.as_str())
            .collect();
        assert_eq!(paths, ["src/b.rs", "src/a.rs"]);
    }

    #[test]
    fn completing_a_reference_inserts_a_pill_chip() {
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.draft = rune::TextEdit::new("check @src/a");
        app.complete_reference("src/a.rs", &mut tx);
        assert_eq!(app.draft.text, "check @src/a.rs ");
        let pills: Vec<&str> = app.draft.pills().map(|(_, id)| id).collect();
        assert_eq!(pills, ["src/a.rs"]);
    }

    #[test]
    fn session_tab_close_parks_saved_and_open_saved_swaps() {
        let mut app = App::default();
        let mut current = crate::model::Session::new("session-a", "/work");
        current.title = "A".into();
        current.turn_mut(1, 100);
        let mut saved_b = crate::model::Session::new("session-b", "/work");
        saved_b.title = "B".into();
        saved_b.turn_mut(1, 100);
        let mut saved_c = crate::model::Session::new("session-c", "/work");
        saved_c.title = "C".into();
        saved_c.turn_mut(1, 100);
        app.session = current;
        app.saved = vec![saved_b, saved_c];
        app.close_session_tab(0);
        assert_eq!(app.saved.len(), 1);
        assert_eq!(app.saved[0].id, "session-c");
        app.close_session_tab(9);
        assert_eq!(app.saved.len(), 1);
        app.open_saved(0);
        assert_eq!(app.session.id, "session-c");
        assert_eq!(app.saved[0].id, "session-a");
        app.open_saved(0);
        assert_eq!(app.session.id, "session-a");
    }

    #[test]
    fn open_extensions_sets_view_and_tab_together() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = App::default();
        for tab in [
            ExtensionsTab::Installed,
            ExtensionsTab::Discover,
            ExtensionsTab::Connectors,
            ExtensionsTab::Skills,
            ExtensionsTab::Profile,
        ] {
            app.open_extensions(tab);
            assert_eq!(app.view, View::Extensions);
            assert_eq!(app.extensions_tab, tab);
        }
        assert_eq!(View::Extensions.title(), "Extensions");
        assert_eq!(ExtensionsTab::Installed.label(), "Installed");
        assert_eq!(ExtensionsTab::Discover.label(), "Discover");
        assert_eq!(ExtensionsTab::Connectors.label(), "Connectors");
        assert_eq!(ExtensionsTab::Skills.label(), "Skills");
        assert_eq!(ExtensionsTab::Profile.label(), "Profile");
        crate::i18n::set_locale("");
    }

    #[test]
    fn activity_drill_down_selects_a_step_and_returns_to_the_overview() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = App::default();
        assert_eq!(app.activity_drill_down, ActivityDrillDown::Overview);
        app.set_activity_drill_down(ActivityDrillDown::Step { turn: 1, step: 2 });
        assert_eq!(app.session_tab, SessionTab::Activity);
        assert_eq!(
            app.activity_drill_down,
            ActivityDrillDown::Step { turn: 1, step: 2 }
        );
        app.set_activity_drill_down(ActivityDrillDown::Overview);
        assert_eq!(app.activity_drill_down, ActivityDrillDown::Overview);
        assert_eq!(app.session_tab, SessionTab::Activity);
        assert_eq!(SessionTab::Activity.label(), "Activity");
        crate::i18n::set_locale("");
    }

    #[test]
    fn legacy_view_names_land_on_extensions_tabs() {
        let mut app = App::default();
        for (name, tab) in [
            ("plugins", ExtensionsTab::Installed),
            ("discover", ExtensionsTab::Discover),
            ("skills", ExtensionsTab::Skills),
            ("connectors", ExtensionsTab::Connectors),
            ("profile", ExtensionsTab::Profile),
        ] {
            assert!(app.open_view_name(name), "{name}");
            assert_eq!(app.view, View::Extensions);
            assert_eq!(app.extensions_tab, tab, "{name}");
        }
        assert!(app.open_view_name("workspaces"));
        assert_eq!(app.view, View::Workspaces);
        assert!(!app.open_view_name("missing-view"));
    }

    #[test]
    fn deep_links_route_legacy_views_to_extensions_tabs() {
        let mut app = App::default();
        app.open_deep_link("dsh://discover");
        assert_eq!(app.view, View::Extensions);
        assert_eq!(app.extensions_tab, ExtensionsTab::Discover);
        app.open_deep_link("dsh://extensions/skills");
        assert_eq!(app.extensions_tab, ExtensionsTab::Skills);
        app.open_deep_link("dsh://plugins");
        assert_eq!(app.extensions_tab, ExtensionsTab::Installed);
        app.open_deep_link("dsh://session/session-abc");
        assert_eq!(app.pending_session.as_deref(), Some("session-abc"));
    }

    #[test]
    fn open_plugin_config_opens_the_matching_detail() {
        let mut app = App::default();
        let namespace = |ns: &str| crate::settings_form::SettingsNamespace {
            ns: ns.to_string(),
            revision: 1,
            value: serde_json::json!({}),
            base: serde_json::json!({}),
            user: None,
            secrets: Vec::new(),
            schema: serde_json::json!({}),
        };
        app.settings_namespaces = Some(vec![namespace("agent"), namespace("office-kit")]);
        app.open_plugin_config("office-kit", "@deepseek-ai/dsh-office-kit");
        assert_eq!(app.view, View::Extensions);
        assert_eq!(app.extensions_tab, ExtensionsTab::Installed);
        assert!(!matches!(app.overlay, Overlay::Settings));
        let detail = app.extensions_detail.as_ref().expect("detail open");
        assert_eq!(detail.title, "office-kit");
        assert_eq!(detail.namespaces, ["office-kit"]);
        assert_eq!(app.settings_pending_ns.as_deref(), Some("office-kit"));
    }

    #[test]
    fn plugin_detail_seeds_edits_close_preserves_and_reopen_reseeds() {
        let mut app = App {
            settings_namespaces: Some(crate::model::fixtures::settings_namespaces()),
            ..App::default()
        };
        app.open_plugin_detail("ui-settings", "ui-settings", vec!["ui-settings".into()]);
        assert!(app.extensions_detail.is_some());
        app.edit_settings_field("ui-settings:mode", "two");
        app.close_plugin_detail();
        assert!(app.extensions_detail.is_none());
        assert_eq!(
            app.settings_edits["ui-settings:mode"].text, "two",
            "closing keeps drafts"
        );
        app.open_plugin_detail("ui-settings", "ui-settings", vec!["ui-settings".into()]);
        assert_eq!(
            app.settings_edits["ui-settings:mode"].text, "one",
            "reopening re-seeds from describe"
        );
    }

    #[test]
    fn save_settings_namespace_reports_bad_number_without_a_request() {
        let mut app = App {
            settings_namespaces: Some(crate::model::fixtures::settings_namespaces()),
            ..App::default()
        };
        app.open_plugin_detail("shell", "shell", vec!["shell".into()]);
        app.edit_settings_field("shell:timeoutMs", "nope");
        let mut tx = rune::Tx::default();
        app.save_settings_namespace("shell", &mut tx);
        assert!(app.settings_error.is_some());
        assert!(app.settings_save_request.is_none());
    }

    #[test]
    fn fixture_namespaces_are_all_reachable_from_the_installed_groups() {
        let mut app = App {
            profile: Some(crate::model::fixtures::panel_profile()),
            settings_namespaces: Some(crate::model::fixtures::settings_namespaces()),
            ..App::default()
        };
        app.sdk_plugins = Some(crate::model::fixtures::sdk_plugins());
        let owners = app.settings_plugin_owners();
        let rows = app.settings_namespaces.as_ref().unwrap();
        let (groups, advanced) = crate::settings_form::group_namespaces(rows, &owners);
        let mut listed: Vec<String> = groups
            .iter()
            .flat_map(|group| group.namespaces.clone())
            .chain(advanced)
            .collect();
        listed.sort();
        let mut described: Vec<String> = rows.iter().map(|row| row.ns.clone()).collect();
        described.sort();
        assert_eq!(listed, described);
        assert!(groups.iter().any(|group| group.owner.id == "agent"));
    }

    #[test]
    fn settings_reset_then_edit_unstages_and_secret_never_resets() {
        let mut app = App {
            settings_namespaces: Some(crate::model::fixtures::settings_namespaces()),
            ..App::default()
        };
        app.seed_settings_edits();
        app.toggle_settings_reset("ui-settings:mode");
        assert!(app.settings_resets.contains("ui-settings:mode"));
        assert_eq!(app.settings_edits["ui-settings:mode"].text, "two");
        app.edit_settings_field("ui-settings:mode", "one");
        assert!(app.settings_resets.is_empty());
        assert_eq!(app.settings_edits["ui-settings:mode"].text, "one");
        app.toggle_settings_reset("ui-settings:apiKey");
        assert!(
            app.settings_resets.is_empty(),
            "secret fields never stage a reset"
        );
    }

    #[test]
    fn permission_danger_selection_is_two_step() {
        let mut app = App {
            settings_namespaces: Some(vec![crate::model::fixtures::permission_namespace()]),
            ..App::default()
        };
        let mut tx = rune::Tx::default();
        app.select_permission_default("danger-full-access", &mut tx);
        assert!(
            app.permission_confirm_danger,
            "first click only arms confirmation"
        );
        assert!(app.settings_save_request.is_none(), "nothing written yet");
        app.select_permission_default("read-only", &mut tx);
        assert!(
            !app.permission_confirm_danger,
            "other preset disarms and proceeds"
        );
    }
    #[test]
    fn permission_menu_current_selection_runs_slash_command_and_closes() {
        let mut app = App {
            overlay: Overlay::PermissionMenu,
            ..App::default()
        };
        app.session.permission = Some("workspace-write".into());
        let mut tx = rune::Tx::default();
        app.select_current_permission_preset("read-only", &mut tx);
        assert!(
            matches!(app.overlay, Overlay::None),
            "menu closes on select"
        );
        assert_eq!(app.draft.text, "/permission read-only");
        assert_eq!(
            app.session.permission.as_deref(),
            Some("workspace-write"),
            "the slash command applies server-side; local state waits for its event"
        );
    }

    #[test]
    fn permission_menu_default_selection_keeps_current_session() {
        let mut app = App {
            settings_namespaces: Some(vec![crate::model::fixtures::permission_namespace()]),
            overlay: Overlay::PermissionMenu,
            ..App::default()
        };
        app.session.permission = Some("workspace-write".into());
        let mut tx = rune::Tx::default();
        app.select_permission_default_from_menu("read-only", &mut tx);
        assert!(
            matches!(app.overlay, Overlay::None),
            "menu closes once the write proceeds"
        );
        assert_eq!(app.session.permission.as_deref(), Some("workspace-write"));
        assert!(
            app.toast.is_some(),
            "the durable write entered the mutate path"
        );
    }

    #[test]
    fn permission_menu_danger_default_stays_open_until_confirmed() {
        let mut app = App {
            settings_namespaces: Some(vec![crate::model::fixtures::permission_namespace()]),
            overlay: Overlay::PermissionMenu,
            ..App::default()
        };
        app.session.permission = Some("workspace-write".into());
        let mut tx = rune::Tx::default();
        app.select_permission_default_from_menu("danger-full-access", &mut tx);
        assert!(
            matches!(app.overlay, Overlay::PermissionMenu),
            "first click only arms confirmation"
        );
        assert!(app.permission_confirm_danger);
        assert_eq!(app.session.permission.as_deref(), Some("workspace-write"));
        app.select_permission_default_from_menu("danger-full-access", &mut tx);
        assert!(
            matches!(app.overlay, Overlay::None),
            "confirmed write closes the menu"
        );
        assert!(!app.permission_confirm_danger);
        assert_eq!(app.session.permission.as_deref(), Some("workspace-write"));
    }

    #[test]
    fn permission_menu_reset_to_base_keeps_current_session() {
        let mut app = App {
            settings_namespaces: Some(vec![crate::model::fixtures::permission_namespace()]),
            overlay: Overlay::PermissionMenu,
            ..App::default()
        };
        app.session.permission = Some("workspace-write".into());
        let mut tx = rune::Tx::default();
        app.reset_permission_default_from_menu(&mut tx);
        assert!(matches!(app.overlay, Overlay::None));
        assert_eq!(app.session.permission.as_deref(), Some("workspace-write"));
        assert!(app.toast.is_some(), "the reset entered the mutate path");
    }

    #[test]
    fn plugin_dialog_retains_state_on_failure_and_retry_clears_it() {
        let mut app = App {
            plugin_field: rune::TextEdit::new("@acme/dsh-tools"),
            plugin_enabled_choice: false,
            overlay: Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add,
            },
            ..App::default()
        };
        app.fail_plugin_change(
            crate::dsh_state::PluginAction::Add,
            "pnpm install failed: ETARGET".into(),
        );
        assert_eq!(app.plugin_field.text, "@acme/dsh-tools");
        assert!(!app.plugin_enabled_choice, "enabled choice retained");
        assert!(matches!(
            app.overlay,
            Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add
            }
        ));
        assert_eq!(
            app.plugin_failure.as_deref(),
            Some("pnpm install failed: ETARGET")
        );
        let mut tx = rune::Tx::default();
        app.retry_plugin_change(crate::dsh_state::PluginAction::Add, &mut tx);
        assert!(
            app.plugin_failure.is_none(),
            "retry submit clears the detail"
        );
    }

    #[test]
    fn plugin_remove_dialog_needs_confirmation_before_submit() {
        let mut app = App {
            plugin_field: rune::TextEdit::new("@acme/dsh-tools"),
            ..App::default()
        };
        let mut tx = rune::Tx::default();
        app.submit_plugin_dialog(crate::dsh_state::PluginAction::Remove, &mut tx);
        assert!(app.plugin_confirm_remove, "first remove submit only arms");
        assert!(app.plugin_busy.is_none(), "nothing submitted yet");
        app.submit_plugin_dialog(crate::dsh_state::PluginAction::Remove, &mut tx);
        assert!(
            !app.plugin_confirm_remove,
            "second submit proceeds and disarms"
        );
    }
    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello\n"), "aGVsbG8K");
    }

    #[test]
    fn open_edit_queued_seeds_editor_and_overlay() {
        let mut app = App::default();
        app.session.queued = Some("later".into());
        app.queued_id = Some("q1".into());
        let mut tx = rune::Tx::default();
        app.open_edit_queued(&mut tx);
        assert!(matches!(&app.overlay, Overlay::EditQueued { item } if item == "q1"));
        assert_eq!(app.queued_edit.text, "later");
        assert_eq!(app.queued_edit_item.as_deref(), Some("q1"));
    }

    #[test]
    fn open_edit_queued_without_queued_prompt_is_noop() {
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.open_edit_queued(&mut tx);
        assert!(matches!(app.overlay, Overlay::None));
        assert_eq!(app.queued_edit.text, "");
    }

    #[test]
    fn save_queued_edit_rejects_empty_text() {
        let mut app = App::default();
        app.session.queued = Some("later".into());
        app.queued_id = Some("q1".into());
        let mut tx = rune::Tx::default();
        app.open_edit_queued(&mut tx);
        app.queued_edit = rune::TextEdit::new("  ");
        app.save_queued_edit(&mut tx);
        assert!(app.toast.is_some());
        assert!(matches!(app.overlay, Overlay::EditQueued { .. }));
        assert_eq!(app.session.queued.as_deref(), Some("later"));
    }

    #[test]
    fn save_queued_edit_updates_queued_and_closes_overlay() {
        let mut app = App::default();
        app.session.queued = Some("later".into());
        app.queued_id = Some("q1".into());
        let mut tx = rune::Tx::default();
        app.open_edit_queued(&mut tx);
        app.queued_edit = rune::TextEdit::new("edited");
        app.save_queued_edit(&mut tx);
        assert_eq!(app.session.queued.as_deref(), Some("edited"));
        assert!(matches!(app.overlay, Overlay::None));
    }

    #[test]
    fn remove_queued_clears_queued_state_and_toasts() {
        let mut app = App::default();
        app.session.queued = Some("later".into());
        app.queued_id = Some("q1".into());
        app.overlay = Overlay::EditQueued { item: "q1".into() };
        let mut tx = rune::Tx::default();
        app.remove_queued(&mut tx);
        assert_eq!(app.session.queued, None);
        assert_eq!(app.queued_id, None);
        assert!(matches!(app.overlay, Overlay::None));
        assert!(app.toast.is_some());
    }

    #[test]
    fn steer_queued_without_bridge_leaves_queued_untouched() {
        let mut app = App::default();
        app.session.queued = Some("later".into());
        app.queued_id = Some("q1".into());
        let mut tx = rune::Tx::default();
        app.steer_queued(&mut tx);
        assert_eq!(app.session.queued.as_deref(), Some("later"));
        assert_eq!(app.queued_id.as_deref(), Some("q1"));
    }

    #[test]
    fn edit_prompt_at_missing_turn_toasts_no_editable() {
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.edit_prompt_at(5, &mut tx);
        assert!(app.toast.is_some());
        assert!(matches!(app.overlay, Overlay::None));
    }

    #[test]
    fn edit_prompt_at_running_turn_waits() {
        let mut app = App::default();
        app.session.turns.push(crate::model::Turn {
            index: 1,
            status: crate::model::TurnStatus::Running,
            prompt: Some("fix it".into()),
            ..Default::default()
        });
        let mut tx = rune::Tx::default();
        app.edit_prompt_at(0, &mut tx);
        assert!(app.toast.is_some());
        assert!(matches!(app.overlay, Overlay::None));
    }

    #[test]
    fn edit_prompt_at_completed_turn_opens_editor() {
        let mut app = App::default();
        app.session.turns.push(crate::model::Turn {
            index: 1,
            status: crate::model::TurnStatus::Completed,
            end_seq: Some(41),
            ..Default::default()
        });
        app.session.turns.push(crate::model::Turn {
            index: 2,
            status: crate::model::TurnStatus::Completed,
            prompt: Some("fix it".into()),
            ..Default::default()
        });
        let mut tx = rune::Tx::default();
        app.edit_prompt_at(1, &mut tx);
        assert!(matches!(app.overlay, Overlay::EditPrompt));
        assert_eq!(app.prompt_edit.text, "fix it");
        assert_eq!(app.fork_boundary, Some(41));
    }

    #[test]
    fn regenerate_turn_at_missing_turn_toasts() {
        let mut app = App::default();
        let mut tx = rune::Tx::default();
        app.regenerate_turn_at(5, &mut tx);
        assert!(app.toast.is_some());
        assert!(matches!(app.overlay, Overlay::None));
    }

    #[test]
    fn regenerate_turn_at_completed_without_session_id_toasts_start_before_edit() {
        let mut app = App::default();
        app.session.turns.push(crate::model::Turn {
            index: 1,
            status: crate::model::TurnStatus::Completed,
            prompt: Some("fix it".into()),
            ..Default::default()
        });
        let mut tx = rune::Tx::default();
        app.regenerate_turn_at(0, &mut tx);
        assert!(app.toast.is_some());
        assert_eq!(app.fork_prompt, None);
    }

    #[test]
    fn fork_response_without_prompt_marks_child_pending_for_history_open() {
        let mut app = App::default();
        app.session.id = "parent".into();
        app.session.title = "Parent".into();
        app.fork_request = Some(7);
        let mut tx = rune::Tx::default();
        assert!(app.handle_session_response(
            7,
            Ok(serde_json::json!({"sessionId": "child-1"})),
            &mut tx,
        ));
        assert_eq!(app.session.id, "child-1");
        assert_eq!(app.pending_session.as_deref(), Some("child-1"));
        assert_eq!(app.fork_request, None);
    }

    #[test]
    fn fork_response_for_other_parent_keeps_current_session() {
        let mut app = App::default();
        app.session.id = "current".into();
        app.session.title = "Current".into();
        app.fork_request = Some(7);
        app.fork_parent = Some("other".into());
        let mut tx = rune::Tx::default();
        assert!(app.handle_session_response(
            7,
            Ok(serde_json::json!({"sessionId": "child-9"})),
            &mut tx,
        ));
        assert_eq!(app.session.id, "current");
        assert_eq!(app.fork_parent, None);
        assert_eq!(app.fork_request, None);
    }

    #[test]
    fn fork_response_with_prompt_replays_on_child_and_marks_pending() {
        let mut app = App::default();
        app.session.id = "parent".into();
        app.session.title = "Parent".into();
        app.fork_request = Some(7);
        app.fork_prompt = Some("edited prompt".into());
        let mut tx = rune::Tx::default();
        assert!(app.handle_session_response(
            7,
            Ok(serde_json::json!({"sessionId": "child-2"})),
            &mut tx,
        ));
        assert_eq!(app.session.id, "child-2");
        assert_eq!(app.session.title, "Parent (fork)");
        assert_eq!(app.pending_session.as_deref(), Some("child-2"));
        assert_eq!(app.fork_prompt, None);
        assert_eq!(app.session.status, crate::model::RunStatus::Idle);
    }

    #[test]
    fn regenerate_turn_at_completed_with_session_id_and_no_bridge_is_quiet_noop() {
        let mut app = App::default();
        app.session.id = "s1".into();
        app.session.turns.push(crate::model::Turn {
            index: 1,
            status: crate::model::TurnStatus::Completed,
            prompt: Some("fix it".into()),
            ..Default::default()
        });
        let mut tx = rune::Tx::default();
        app.regenerate_turn_at(0, &mut tx);
        assert_eq!(app.fork_prompt, None);
        assert!(matches!(app.overlay, Overlay::None));
        assert!(app.toast.is_none());
    }
}
