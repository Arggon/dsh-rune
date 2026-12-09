//! Phase D PART 1 fixture scenes, merged into the registry by `scenes`.

use crate::app::{Overlay, RuntimePhase, View};
use crate::model::fixtures;

use super::scenes::Scene;

/// Additional fixture scenes.
pub static EXTRA_SCENES: &[Scene] = &[
        ("settings-permissions", |app| {
            app.session = fixtures::chat();
            app.settings_namespaces = Some(vec![fixtures::permission_namespace()]);
            app.settings_tab = crate::app::SettingsTab::Permissions;
            app.overlay = Overlay::Settings;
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
];
