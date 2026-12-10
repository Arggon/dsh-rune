//! Authoritative DSH state readers for the Rune panels.
//!
//! The readers cover the Host workspace store, the Host schedule store, and a
//! profile's composed plugin configuration. Every entry point is safe on a
//! background thread: each one only reads what it is given, bounds how much it
//! parses, and reports missing or malformed state as an empty result or a typed
//! error instead of panicking.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

// Every bound keeps one damaged store or dump from stalling the panel thread.
const MAX_STATE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_DUMP_BYTES: usize = 32 * 1024 * 1024;
const MAX_DUMP_LINES: usize = 200_000;
const MAX_ENTRIES: usize = 20_000;
const MAX_SECTIONS: usize = 512;
const MAX_WORKSPACES: usize = 10_000;
const MAX_SESSIONS: usize = 100_000;
const MAX_TASKS: usize = 20_000;
const MAX_ROUTES: usize = 64;
const MAX_MODELS: usize = 512;
const MAX_DIAGNOSTIC_CHARS: usize = 4_000;

/// One Host workspace row, ordered as the workspace store lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    /// Durable workspace identity.
    pub id: String,
    /// Display title, falling back to the workspace directory name.
    pub title: String,
    /// Absolute workspace directory.
    pub path: String,
    /// Saved sessions that belong to this workspace, in stored order.
    pub session_ids: Vec<String>,
    /// Whether the workspace store names this workspace as the default.
    pub is_default: bool,
}

/// One Host automation task row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutomationTask {
    /// Durable task identity.
    pub id: String,
    /// Stored task title; empty only for a malformed or legacy row.
    pub title: String,
    /// Prompt delivered on each occurrence.
    pub prompt: String,
    /// Schedule rule discriminator: `after`, `at`, `every`, `daily`, `weekly`, `cron`, or `rrule`.
    pub kind: String,
    /// Delivery state: `active`, `paused`, or `ended`.
    pub status: String,
    /// Next or final occurrence as a canonical UTC instant.
    pub scheduled_at: Option<String>,
    /// Human label for the delivery destination.
    pub target: String,
    /// Canonical UTC time of the latest stored change.
    pub updated_at: Option<String>,
}

/// Whether a profile plugin contributes to the running composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginState {
    /// The entry is enabled, including an explicit `disabled: false`.
    Enabled,
    /// The entry is disabled for every run.
    Disabled,
    /// The entry's `disabled:` value is a `!!js` expression evaluated at load.
    Conditional,
}

/// One plugin entry from a composed profile dump.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginRow {
    /// Bundle heading the entry belongs to, for example `base` from `# == @deepseek-ai/dsh-base`.
    pub section: String,
    /// Entry identity inside the composed profile.
    pub id: String,
    /// NPM package the entry loads.
    pub package: String,
    /// Whether the entry is enabled.
    pub state: PluginState,
    /// Whether the shipped Rune launch patch inserts this entry. Its
    /// toggle writes the per-profile Rune overlay above that patch
    /// instead of the profile user patch.
    pub rune_patch: bool,
}

/// One model provider route offered by an enabled adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderRoute {
    /// Provider discriminator, for example `deepseek-official`.
    pub provider: String,
    /// Provider display name.
    pub label: String,
    /// Known model catalog; empty when the route supplies none.
    pub models: Vec<String>,
    /// Reasoning efforts declared for each model id in this route, in
    /// declaration order. A model absent here declares no selectable
    /// effort and offers only the provider default; the llm seam rejects
    /// any explicit effort for such a model.
    pub model_efforts: BTreeMap<String, Vec<String>>,
}

/// Efforts the DeepSeek route models support, in picker order.
pub const DEEPSEEK_EFFORTS: [&str; 4] = ["off", "low", "high", "max"];

impl ProviderRoute {
    /// Route whose every listed model supports each of `efforts`.
    pub fn with_model_efforts(
        provider: String,
        label: String,
        models: Vec<String>,
        efforts: &[&str],
    ) -> Self {
        let effort_values: Vec<String> = efforts.iter().map(|effort| effort.to_string()).collect();
        let model_efforts = models
            .iter()
            .map(|model| (model.clone(), effort_values.clone()))
            .collect();
        Self { provider, label, models, model_efforts }
    }
}

/// Plugin and provider inventory of one composed profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileInventory {
    /// Bundle headings in dump order, each appearing once.
    pub sections: Vec<String>,
    /// Every plugin entry in dump order.
    pub plugins: Vec<PluginRow>,
    /// Enabled provider routes in dump order, one row per provider.
    pub routes: Vec<ProviderRoute>,
    /// Default model provider from `agent-default-model`, when configured.
    pub default_provider: Option<String>,
    /// Default model id from `agent-default-model`, when configured.
    pub default_model: Option<String>,
}

/// A profile plugin dependency change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginAction {
    /// Declare the package as a profile plugin dependency.
    Add,
    /// Remove the package from the profile plugin dependencies.
    Remove,
}

/// Replace one store file after serializing it.
fn write_state_file(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|_| "cannot encode workspace store".to_string())?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|_| "cannot write workspace store".to_string())?;
    fs::rename(&temp, path).map_err(|_| "cannot replace workspace store".to_string())
}

/// Read and parse one JSON state file, refusing files beyond the size bound.
fn read_state_file(path: &Path) -> Option<Value> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() > MAX_STATE_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Whether the store envelope names one known unit and version.
fn unit_matches(value: &Value, name: &str, versions: &[u64]) -> bool {
    let Some(unit) = value.get("unit") else {
        return false;
    };
    let Some(unit_name) = unit.get("name").and_then(Value::as_str) else {
        return false;
    };
    let Some(version) = unit.get("version").and_then(Value::as_u64) else {
        return false;
    };
    unit_name == name && versions.contains(&version)
}

/// Last non-empty segment of a workspace path, or the path itself.
fn directory_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map_or_else(|| path.to_owned(), str::to_owned)
}

mod automation;
mod profile;
mod workspaces;

pub use self::automation::read_automation;
pub use self::profile::{change_plugin, read_plugin_versions, read_profile};
pub use self::workspaces::*;
#[cfg(test)]
use self::profile::*;

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    /// Create a unique temporary DSH home with a `storages` directory.
    fn temp_home(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let counter = NEXT_TEMP.fetch_add(1, AtomicOrdering::Relaxed);
        let home = std::env::temp_dir().join(format!(
            "dsh-rune-state-{tag}-{}-{nanos}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(home.join("storages")).expect("create temp home");
        home
    }

    /// Write one storage file and remove the whole temporary home afterwards.
    fn store(home: &Path, name: &str, document: &Value) {
        fs::write(home.join("storages").join(name), document.to_string())
            .expect("write storage file");
    }

    #[test]
    fn workspaces_follow_global_order_and_mark_default() {
        let home = temp_home("workspaces");
        store(
            &home,
            "workspace.json",
            &json!({
                "unit": {"name": "workspace", "version": 2},
                "global": {"workspaceIds": ["first", "second", "missing"], "defaultWorkspaceId": "second"},
                "tables": {"workspaces": {
                    "first": {"path": "/projects/alpha", "title": "Alpha", "sessionIds": ["s1", "s2"]},
                    "second": {"path": "/projects/beta", "sessionIds": []}
                }}
            }),
        );
        let workspaces = read_workspaces(&home);
        assert_eq!(
            workspaces.iter().map(|workspace| workspace.id.as_str()).collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert_eq!(workspaces[0].title, "Alpha");
        assert_eq!(workspaces[0].session_ids, ["s1", "s2"]);
        assert!(!workspaces[0].is_default);
        assert_eq!(workspaces[1].title, "beta");
        assert!(workspaces[1].is_default);
        fs::remove_dir_all(&home).expect("remove temp home");
    }

    #[test]
    fn create_workspace_appends_and_preserves_the_store() {
        let home = temp_home("workspaces-create");
        fs::create_dir_all(home.join("storages")).expect("storages");
        store(
            &home,
            "workspace.json",
            &json!({
                "unit": {"name": "workspace", "version": 2},
                "global": {"workspaceIds": ["first"], "defaultWorkspaceId": "first"},
                "tables": {"workspaces": {
                    "first": {"path": "/projects/alpha", "title": "Alpha", "sessionIds": ["s1"]}
                }}
            }),
        );
        let added = create_workspace(&home, &home, "Beta").expect("create");
        let workspaces = read_workspaces(&home);
        assert_eq!(workspaces.len(), 2);
        assert_eq!(workspaces[1].id, added.id);
        assert_eq!(workspaces[1].title, "Beta");
        assert!(workspaces[0].is_default);
        assert_eq!(workspaces[0].session_ids, ["s1"]);
        fs::remove_dir_all(&home).expect("remove temp home");
    }

    #[test]
    fn rename_and_delete_workspace_update_order_and_default() {
        let home = temp_home("workspaces-edit");
        fs::create_dir_all(home.join("storages")).expect("storages");
        store(
            &home,
            "workspace.json",
            &json!({
                "unit": {"name": "workspace", "version": 2},
                "global": {"workspaceIds": ["first", "second"], "defaultWorkspaceId": "second"},
                "tables": {"workspaces": {
                    "first": {"path": "/projects/alpha", "title": "Alpha", "sessionIds": []},
                    "second": {"path": "/projects/beta", "title": "Beta", "sessionIds": []}
                }}
            }),
        );
        rename_workspace(&home, "first", "Renamed").expect("rename");
        assert_eq!(read_workspaces(&home)[0].title, "Renamed");
        delete_workspace(&home, "second").expect("delete");
        let workspaces = read_workspaces(&home);
        assert_eq!(workspaces.len(), 1);
        assert_eq!(workspaces[0].id, "first");
        assert!(!workspaces[0].is_default);
        fs::remove_dir_all(&home).expect("remove temp home");
    }

    #[test]
    fn workspaces_ignore_missing_and_wrong_unit_files() {
        let home = temp_home("workspaces-missing");
        assert!(read_workspaces(&home).is_empty());
        store(
            &home,
            "workspace.json",
            &json!({"unit": {"name": "schedule", "version": 2}, "tables": {}}),
        );
        assert!(read_workspaces(&home).is_empty());
        fs::remove_dir_all(&home).expect("remove temp home");
    }

    #[test]
    fn automation_maps_status_targets_and_order() {
        let home = temp_home("automation");
        store(
            &home,
            "schedule.json",
            &json!({
                "unit": {"name": "schedule", "version": 2},
                "global": null,
                "tables": {"tasks": {
                    "ended": {
                        "record": {"id": "ended", "title": "Ended", "prompt": "p", "kind": "cron", "scheduledAt": "2026-03-01T00:00:00.000Z"},
                        "status": "ended",
                        "target": {"kind": "new"},
                        "updatedAt": "2026-03-02T00:00:00.000Z"
                    },
                    "active-late": {
                        "record": {"id": "active-late", "title": "Late", "prompt": "p", "kind": "daily", "scheduledAt": "2026-02-01T00:00:00.000Z"},
                        "status": "active",
                        "target": {"kind": "session", "sessionId": "s9"}
                    },
                    "active-early": {
                        "record": {"id": "active-early", "title": "Early", "prompt": "p", "kind": "every", "scheduledAt": "2026-01-15T00:00:00.000Z"},
                        "status": "active",
                        "target": {"kind": "new_once", "sessionId": "s3"}
                    },
                    "paused": {
                        "record": {"id": "paused", "title": "Paused", "prompt": "p", "kind": "weekly", "scheduledAt": "2025-12-01T00:00:00.000Z"},
                        "status": "paused",
                        "target": {"kind": "session", "sessionId": "s1"}
                    },
                    "inactive": {
                        "record": {"id": "inactive", "title": "Inactive", "prompt": "p", "kind": "rrule", "scheduledAt": "2025-01-01T00:00:00.000Z"},
                        "status": "inactive"
                    },
                    "active-no-instant": {
                        "record": {"id": "active-no-instant", "title": "No instant", "prompt": "p", "kind": "at"},
                        "status": "active"
                    },
                    "broken": {"record": {"title": "Broken", "prompt": "p"}},
                    "broken-status": {
                        "record": {"id": "broken-status", "title": "Unknown", "prompt": "p", "kind": "cron"},
                        "status": "exploded"
                    }
                }}
            }),
        );
        let tasks = read_automation(&home);
        assert_eq!(
            tasks.iter().map(|task| task.id.as_str()).collect::<Vec<_>>(),
            ["active-early", "active-late", "active-no-instant", "paused", "inactive", "ended"]
        );
        assert_eq!(tasks[0].target, "New session once");
        assert_eq!(tasks[1].target, "Session s9");
        assert_eq!(tasks[2].target, "New session once");
        assert_eq!(tasks[3].target, "Session s1");
        assert_eq!(tasks[4].target, "New session once");
        assert_eq!(tasks[5].target, "New session each run");
        assert_eq!(tasks[5].status, "ended");
        assert_eq!(tasks[5].updated_at.as_deref(), Some("2026-03-02T00:00:00.000Z"));
        assert_eq!(tasks[2].scheduled_at, None);
        fs::remove_dir_all(&home).expect("remove temp home");
    }

    #[test]
    fn automation_reads_version_one_rows_and_missing_files() {
        let home = temp_home("automation-v1");
        assert!(read_automation(&home).is_empty());
        store(
            &home,
            "schedule.json",
            &json!({
                "unit": {"name": "schedule", "version": 1},
                "global": null,
                "tables": {"tasks": {
                    "legacy": {
                        "record": {"id": "legacy", "title": "Legacy", "prompt": "p", "kind": "after", "scheduledAt": "2026-01-01T00:00:00.000Z"},
                        "sessionId": "s7",
                        "status": "active"
                    }
                }}
            }),
        );
        let tasks = read_automation(&home);
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].target, "Session s7");
        fs::remove_dir_all(&home).expect("remove temp home");
    }

    const DUMP: &str = r#"# == @deepseek-ai/dsh-base, patched by @deepseek-ai/dsh-sdk-app
- id: tool-plugin-manager
  name: '@deepseek-ai/dsh-plugin-manager/tools'
  disabled: false
# == @deepseek-ai/dsh-base
- id: timer
  name: '@deepseek-ai/cordis-plugin-timer'
- id: agent-default-model
  name: '@deepseek-ai/dsh-agent-default-model'
  config:
    provider: deepseek-official
    model: deepseek-flash
- id: llm-deepseek
  name: '@deepseek-ai/dsh-llm-deepseek-api-key'
- id: llm-deepseek-account
  name: '@deepseek-ai/dsh-llm-deepseek-account'
- id: llm-pi-ai
  name: '@deepseek-ai/dsh-llm-pi-ai'
  config:
    providers:
      opencode-go:
        models:
          - id: beam-contributor
            name: Beam Contributor
          - id: deepseek-v4.1-flash
            name: DeepSeek V4.1 Flash
        apiKeyEnv: OPENCODE_GO_API_KEY
- id: system-prompt
  name: '@deepseek-ai/dsh-system-prompt'
  config:
    personaPrefix: |
      line one
      - id: not-an-entry
- id: desktop
  name: '@deepseek-ai/dsh-client-desktop'
  config:
    desktopPlatform: !!js "ctx.get('profileContext')?.name === 'desktop' &&
      ['darwin', 'win32'].includes(process.platform) ? process.platform : null"
# == @deepseek-ai/dsh-sdk-app
- id: hmr
  name: '@deepseek-ai/dsh-hmr'
  disabled: true
  config:
    root: []
- id: tool-bash
  name: '@deepseek-ai/dsh-tool-bash'
  disabled: !!js "!ctx.get('profileContext')"
- id: windows-only
  name: '@deepseek-ai/dsh-tool-windows-only'
  disabled: !!js process.platform === 'win32'
- id: after-nameless
  name: '@deepseek-ai/dsh-after-nameless'
"#;

    #[test]
    fn profile_dump_parses_sections_plugins_routes_and_defaults() {
        let profile = parse_profile_dump(DUMP).expect("parse dump");
        assert_eq!(profile.sections, ["base", "sdk-app"]);
        assert!(profile.plugins.iter().all(|plugin| plugin.id != "not-an-entry"));
        let state = |id: &str| {
            profile
                .plugins
                .iter()
                .find(|plugin| plugin.id == id)
                .map(|plugin| plugin.state)
        };
        assert_eq!(state("tool-plugin-manager"), Some(PluginState::Enabled));
        assert_eq!(state("hmr"), Some(PluginState::Disabled));
        assert_eq!(state("tool-bash"), Some(PluginState::Conditional));
        assert_eq!(state("windows-only"), Some(PluginState::Conditional));
        assert_eq!(state("desktop"), Some(PluginState::Enabled));
        assert_eq!(state("after-nameless"), Some(PluginState::Enabled));
        let section = |id: &str| {
            profile
                .plugins
                .iter()
                .find(|plugin| plugin.id == id)
                .map(|plugin| plugin.section.as_str())
        };
        assert_eq!(section("tool-plugin-manager"), Some("base"));
        assert_eq!(section("after-nameless"), Some("sdk-app"));
        assert_eq!(profile.default_provider.as_deref(), Some("deepseek-official"));
        assert_eq!(profile.default_model.as_deref(), Some("deepseek-flash"));
        assert_eq!(
            profile.routes[0].model_efforts.get("deepseek-flash").cloned(),
            Some(vec!["off".to_string(), "low".to_string(), "high".to_string(), "max".to_string()]),
            "deepseek route models carry their supported efforts"
        );
        assert!(
            profile.routes[2].model_efforts.is_empty(),
            "id-only pi-ai models declare no efforts"
        );
        assert_eq!(
            profile
                .routes
                .iter()
                .map(|route| route.provider.as_str())
                .collect::<Vec<_>>(),
            ["deepseek-official", "deepseek-account", "opencode-go"]
        );
        assert_eq!(profile.routes[0].label, "DeepSeek API");
        assert_eq!(profile.routes[1].label, "DeepSeek account");
        assert_eq!(profile.routes[2].label, "opencode-go");
        assert_eq!(profile.routes[2].models, ["beam-contributor", "deepseek-v4.1-flash"]);
        assert_eq!(profile.routes[0].models, ["deepseek-flash", "deepseek-v4-pro"]);
    }

    #[test]
    fn profile_dump_skips_disabled_routes() {
        let dump = r"# == @deepseek-ai/dsh-base
- id: llm-pi-ai
  name: '@deepseek-ai/dsh-llm-pi-ai'
  config:
    models: []
- id: llm-deepseek
  name: '@deepseek-ai/dsh-llm-deepseek-api-key'
  disabled: true
";
        let profile = parse_profile_dump(dump).expect("parse dump");
        assert_eq!(profile.routes.len(), 1);
        assert_eq!(profile.routes[0].provider, "pi-ai");
        assert!(profile.routes[0].models.is_empty());
        assert!(profile.routes[0].model_efforts.is_empty());
        assert_eq!(profile.default_provider, None);
    }

    #[test]
    fn profile_dump_splits_pi_ai_providers_per_route() {
        let dump = r"# == @deepseek-ai/dsh-base
- id: llm-pi-ai
  name: '@deepseek-ai/dsh-llm-pi-ai'
  config:
    providers:
      moonshotai:
        displayName: Moonshot AI
        apiKeyEnv: MOONSHOT_API_KEY
        models:
          - id: kimi-k3
      groq:
        models:
          - id: llama-3.3-70b
";
        let profile = parse_profile_dump(dump).expect("parse dump");
        assert_eq!(
            profile
                .routes
                .iter()
                .map(|route| (route.provider.as_str(), route.label.as_str()))
                .collect::<Vec<_>>(),
            [("moonshotai", "Moonshot AI"), ("groq", "groq")]
        );
        assert_eq!(profile.routes[0].models, ["kimi-k3"]);
        assert_eq!(profile.routes[1].models, ["llama-3.3-70b"]);
    }

    #[test]
    fn profile_dump_parses_declared_pi_ai_reasoning_efforts_per_model() {
        let dump = r"# == @deepseek-ai/dsh-base
- id: llm-pi-ai
  name: '@deepseek-ai/dsh-llm-pi-ai'
  config:
    providers:
      custom:
        models:
          - id: reasoning-model
            reasoningEfforts:
              low: low
              max: max
          - id: plain-model
          - id: inline-model
            reasoningEfforts: { high: high }
          - id: disabled-model
            reasoningEfforts: false
";
        let profile = parse_profile_dump(dump).expect("parse dump");
        assert_eq!(profile.routes.len(), 1);
        let route = &profile.routes[0];
        assert_eq!(route.provider, "custom");
        assert_eq!(
            route.models,
            ["reasoning-model", "plain-model", "inline-model", "disabled-model"]
        );
        assert_eq!(
            route.model_efforts.get("reasoning-model").cloned(),
            Some(vec!["low".to_string(), "max".to_string()]),
            "block reasoningEfforts are captured per model"
        );
        assert_eq!(
            route.model_efforts.get("inline-model").cloned(),
            Some(vec!["high".to_string()]),
            "inline reasoningEfforts are captured per model"
        );
        assert!(!route.model_efforts.contains_key("plain-model"), "id-only model declares no efforts");
        assert!(!route.model_efforts.contains_key("disabled-model"), "reasoningEfforts false declares no efforts");
    }
    #[test]
    fn profile_dump_dormant_pi_ai_providers_emit_no_route() {
        let dump = r"# == @deepseek-ai/dsh-base
- id: llm-pi-ai
  name: '@deepseek-ai/dsh-llm-pi-ai'
  config:
    providers: {}
";
        let profile = parse_profile_dump(dump).expect("parse dump");
        assert!(profile.routes.is_empty());
    }
    #[test]
    fn profile_dump_rejects_empty_and_nameless_documents() {
        assert!(parse_profile_dump("").is_err());
        assert!(parse_profile_dump("# == @deepseek-ai/dsh-base\n- id: nameless\n").is_err());
    }

    #[test]
    fn profile_dump_marks_rune_patch_rows_and_sections_them() {
        let dump = r"# == @deepseek-ai/dsh-base, patched by /repo/apps/rune/sdk-rune.cordis.patch.yml
- id: agent-preset-registry
  name: '@deepseek-ai/dsh-agent-preset-registry'
  disabled: false
# == /repo/apps/rune/sdk-rune.cordis.patch.yml
- id: llm-zen-proxy
  name: '@deepseek-ai/dsh-llm-zen-proxy'
  disabled: true
  config:
    port: 8787
- id: rune-webserver
  name: '@deepseek-ai/dsh-host-webserver'
";
        let profile = parse_profile_dump(dump).expect("parse dump");
        let zen: Vec<_> = profile.plugins.iter().filter(|plugin| plugin.id == "llm-zen-proxy").collect();
        assert_eq!(zen.len(), 1);
        assert_eq!(zen[0].state, PluginState::Disabled);
        assert!(zen[0].rune_patch);
        assert_eq!(zen[0].section, "sdk-rune");
        let registry: Vec<_> = profile.plugins.iter().filter(|plugin| plugin.id == "agent-preset-registry").collect();
        assert_eq!(registry.len(), 1);
        assert_eq!(registry[0].state, PluginState::Enabled);
        assert!(!registry[0].rune_patch);
        let webserver = profile.plugins.iter().find(|plugin| plugin.id == "rune-webserver").expect("webserver row");
        assert_eq!(webserver.state, PluginState::Enabled);
        assert!(webserver.rune_patch);
    }

    #[test]
    fn plugin_packages_reject_shell_and_traversal_forms() {
        assert!(valid_package("@scope/name"));
        assert!(valid_package("dsh-plugin"));
        assert!(!valid_package(""));
        assert!(!valid_package("--foo"));
        assert!(!valid_package("-pkg"));
        assert!(!valid_package("a b"));
        assert!(!valid_package("../x"));
        assert!(!valid_package("@scope/../x"));
        assert!(!valid_package("a//b"));
        let error = change_plugin(Path::new("."), "sdk", PluginAction::Add, "--foo")
            .expect_err("invalid package is rejected");
        assert!(error.contains("invalid plugin package"));
    }
}
