//! Authoritative DSH state readers for the Rune panels.
//!
//! The readers cover the Host workspace store, the Host schedule store, and a
//! profile's composed plugin configuration. Every entry point is safe on a
//! background thread: each one only reads what it is given, bounds how much it
//! parses, and reports missing or malformed state as an empty result or a typed
//! error instead of panicking.

use std::cmp::Ordering;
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
    /// Reasoning efforts offered for DeepSeek routes.
    pub efforts: Vec<String>,
}

/// A profile plugin dependency change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginAction {
    /// Declare the package as a profile plugin dependency.
    Add,
    /// Remove the package from the profile plugin dependencies.
    Remove,
}

/// Read the Host workspace store from `<home>/storages/workspace.json`.
///
/// Returns the workspaces in the store's global order. A missing, unreadable,
/// or malformed file yields an empty list, and rows without a stored path are
/// skipped.
pub fn read_workspaces(home: &Path) -> Vec<Workspace> {
    let Some(value) = read_state_file(&home.join("storages").join("workspace.json")) else {
        return Vec::new();
    };
    if !unit_matches(&value, "workspace", &[2]) {
        return Vec::new();
    }
    let Some(global) = value.get("global") else {
        return Vec::new();
    };
    let Some(ids) = global.get("workspaceIds").and_then(Value::as_array) else {
        return Vec::new();
    };
    let Some(table) = value
        .get("tables")
        .and_then(|tables| tables.get("workspaces"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let default_id = global.get("defaultWorkspaceId").and_then(Value::as_str);
    let mut workspaces = Vec::new();
    for id in ids.iter().filter_map(Value::as_str).take(MAX_WORKSPACES) {
        let Some(row) = table.get(id) else {
            continue;
        };
        let Some(path) = row.get("path").and_then(Value::as_str) else {
            continue;
        };
        let title = row
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| !title.is_empty())
            .map_or_else(|| directory_name(path), str::to_owned);
        let session_ids = row
            .get("sessionIds")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .take(MAX_SESSIONS)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        workspaces.push(Workspace {
            id: id.to_owned(),
            title,
            path: path.to_owned(),
            session_ids,
            is_default: default_id == Some(id),
        });
    }
    workspaces
}

/// Add one directory to the Host workspace store.
///
/// The store is written atomically with a new workspace id appended to the
/// global order. Existing tables, sessions, and the default workspace are
/// preserved.
pub fn create_workspace(home: &Path, path: &Path, title: &str) -> Result<Workspace, String> {
    let file = home.join("storages").join("workspace.json");
    let mut value = read_state_file(&file).ok_or_else(|| "workspace store is unavailable".to_string())?;
    if !unit_matches(&value, "workspace", &[2]) {
        return Err("workspace store has an unsupported format".to_string());
    }
    let path = path
        .canonicalize()
        .map_err(|_| "directory is unavailable".to_string())?;
    if !path.is_dir() {
        return Err("not a directory".to_string());
    }
    let path_text = path.display().to_string();
    let title = if title.trim().is_empty() {
        directory_name(&path_text)
    } else {
        title.trim().to_string()
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let id = format!("workspace-{nanos:032x}");
    let tables = value
        .get_mut("tables")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace store has no tables".to_string())?;
    let workspaces = tables
        .entry("workspaces")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    let rows = workspaces
        .as_object_mut()
        .ok_or_else(|| "workspace store has malformed tables".to_string())?;
    rows.insert(
        id.clone(),
        serde_json::json!({
            "path": path_text,
            "title": title,
            "sessionIds": [],
        }),
    );
    let global = value
        .get_mut("global")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace store has no global order".to_string())?;
    let ids = global
        .entry("workspaceIds")
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(ids) = ids.as_array_mut() else {
        return Err("workspace order is malformed".to_string());
    };
    ids.push(Value::String(id.clone()));
    write_state_file(&file, &value)?;
    Ok(Workspace {
        id,
        title,
        path: path.display().to_string(),
        session_ids: Vec::new(),
        is_default: false,
    })
}

/// Replace one store file after serializing it.
fn write_state_file(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|_| "cannot encode workspace store".to_string())?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, text).map_err(|_| "cannot write workspace store".to_string())?;
    fs::rename(&temp, path).map_err(|_| "cannot replace workspace store".to_string())
}

/// Rename one workspace in the Host store.
pub fn rename_workspace(home: &Path, id: &str, title: &str) -> Result<(), String> {
    let file = home.join("storages").join("workspace.json");
    let mut value = read_state_file(&file).ok_or_else(|| "workspace store is unavailable".to_string())?;
    if !unit_matches(&value, "workspace", &[2]) {
        return Err("workspace store has an unsupported format".to_string());
    }
    let title = title.trim();
    if title.is_empty() {
        return Err("a workspace needs a title".to_string());
    }
    let row = value
        .pointer_mut("/tables/workspaces")
        .and_then(Value::as_object_mut)
        .and_then(|rows| rows.get_mut(id))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace not found".to_string())?;
    row.insert("title".to_string(), Value::String(title.to_string()));
    write_state_file(&file, &value)
}

/// Remove one workspace from the Host store and its global order.
pub fn delete_workspace(home: &Path, id: &str) -> Result<(), String> {
    let file = home.join("storages").join("workspace.json");
    let mut value = read_state_file(&file).ok_or_else(|| "workspace store is unavailable".to_string())?;
    if !unit_matches(&value, "workspace", &[2]) {
        return Err("workspace store has an unsupported format".to_string());
    }
    let rows = value
        .pointer_mut("/tables/workspaces")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace store has malformed tables".to_string())?;
    if rows.remove(id).is_none() {
        return Err("workspace not found".to_string());
    }
    if let Some(global) = value.get_mut("global").and_then(Value::as_object_mut) {
        if let Some(ids) = global.get_mut("workspaceIds").and_then(Value::as_array_mut) {
            ids.retain(|candidate| candidate.as_str() != Some(id));
        }
        if global.get("defaultWorkspaceId").and_then(Value::as_str) == Some(id) {
            global.insert("defaultWorkspaceId".to_string(), Value::Null);
        }
    }
    write_state_file(&file, &value)
}

/// Read the Host schedule store from `<home>/storages/schedule.json`.
///
/// Tasks are ordered active first by next occurrence, then paused, then ended;
/// a missing occurrence sorts after every present one. A missing, unreadable,
/// or malformed file yields an empty list, and malformed rows are skipped.
pub fn read_automation(home: &Path) -> Vec<AutomationTask> {
    let Some(value) = read_state_file(&home.join("storages").join("schedule.json")) else {
        return Vec::new();
    };
    if !unit_matches(&value, "schedule", &[1, 2]) {
        return Vec::new();
    }
    let Some(tasks) = value
        .get("tables")
        .and_then(|tables| tables.get("tasks"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let mut automation: Vec<AutomationTask> = tasks
        .iter()
        .take(MAX_TASKS)
        .filter_map(|(key, task)| automation_task(key, task))
        .collect();
    automation.sort_by(|left, right| {
        status_rank(&left.status)
            .cmp(&status_rank(&right.status))
            .then_with(|| scheduled_order(&left.scheduled_at, &right.scheduled_at))
    });
    automation
}

/// Read the plugin inventory of `profile` by composing it through the DSH CLI.
///
/// Runs `node --import tsx/esm apps/cli/src/bin.ts --profile <profile>
/// --dump-config` with `repo_root` as the working directory and parses stdout.
/// The CLI's stderr, or the exit code when it printed nothing, becomes the error.

/// Read installed package versions for one composed profile's plugin entries.
///
/// Resolves each package below `node_modules` and reads its manifest. Missing or
/// malformed manifests are skipped; version display must not fail the panel.
pub fn read_plugin_versions(
    repo_root: &Path,
    profile: &ProfileInventory,
) -> std::collections::BTreeMap<String, String> {
    let mut versions = std::collections::BTreeMap::new();
    for plugin in &profile.plugins {
        if versions.contains_key(&plugin.package) {
            continue;
        }
        let manifest = repo_root
            .join("node_modules")
            .join(&plugin.package)
            .join("package.json");
        let Some(value) = std::fs::read_to_string(manifest)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        else {
            continue;
        };
        if let Some(version) = value.get("version").and_then(serde_json::Value::as_str) {
            versions.insert(plugin.package.clone(), version.to_string());
        }
    }
    versions
}

pub fn read_profile(repo_root: &Path, profile: &str) -> Result<ProfileInventory, String> {
    let output = Command::new("node")
        .args([
            "--import",
            "tsx/esm",
            "apps/cli/src/bin.ts",
            "--profile",
            profile,
            "--dump-config",
        ])
        .current_dir(repo_root)
        .env("TSX_TSCONFIG_PATH", "apps/cli/tsconfig.json")
        .output()
        .map_err(|error| format!("cannot run node: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(failure_detail(
            detail,
            output.status.code(),
            "config dump failed",
        ));
    }
    if stdout.len() > MAX_DUMP_BYTES {
        return Err(format!("config dump is too large: {} bytes", stdout.len()));
    }
    parse_profile_dump(&stdout)
}

/// Parse a composed profile dump into its plugin and provider inventory.
///
/// The parser reads the line-oriented YAML the DSH CLI prints: `# == <bundle>`
/// comments start sections, column-zero `- id:` lines start entries, and the
/// following `name:` and `disabled:` values belong to that entry. Nested lists,
/// block strings, and multi-line `!!js` values therefore never start an entry.
///
/// # Errors
///
/// Returns an error when the dump is empty, contains no plugin entries, or
/// contains entries but none names a package.
pub fn parse_profile_dump(dump: &str) -> Result<ProfileInventory, String> {
    if dump.trim().is_empty() {
        return Err("config dump is empty".to_owned());
    }
    let mut sections: Vec<String> = Vec::new();
    let mut entries: Vec<Entry> = Vec::new();
    let mut section = String::new();
    let mut pending: Option<Entry> = None;
    for line in dump.lines().take(MAX_DUMP_LINES) {
        if let Some(rest) = line.strip_prefix("# == ") {
            if let Some(entry) = pending.take() {
                entries.push(entry);
            }
            let token = rest.split(',').next().unwrap_or_default().trim();
            let display = section_display(token);
            if !display.is_empty() {
                if sections.len() < MAX_SECTIONS && !sections.contains(&display) {
                    sections.push(display.clone());
                }
                section = display;
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("- id:") {
            if let Some(entry) = pending.take() {
                entries.push(entry);
            }
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            pending = Some(Entry {
                id: scalar(rest),
                package: String::new(),
                state: PluginState::Enabled,
                section: section.clone(),
                body: Vec::new(),
            });
            continue;
        }
        let Some(entry) = pending.as_mut() else {
            continue;
        };
        entry.body.push(line.to_owned());
        if entry.package.is_empty() {
            if let Some(rest) = line.strip_prefix("  name:") {
                entry.package = scalar(rest);
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("  disabled:") {
            entry.state = disabled_state(rest);
        }
    }
    if let Some(entry) = pending.take() {
        entries.push(entry);
    }
    if entries.is_empty() {
        return Err("config dump contains no plugin entries".to_owned());
    }
    let plugins: Vec<PluginRow> = entries
        .iter()
        .filter(|entry| !entry.package.is_empty())
        .map(|entry| PluginRow {
            section: entry.section.clone(),
            id: entry.id.clone(),
            package: entry.package.clone(),
            state: entry.state,
        })
        .collect();
    if plugins.is_empty() {
        return Err("config dump contains no named plugin entries".to_owned());
    }
    let routes = provider_routes(&entries);
    let default_entry = entries
        .iter()
        .find(|entry| entry.id == "agent-default-model");
    let default_provider = default_entry.and_then(|entry| config_scalar(entry, "provider"));
    let default_model = default_entry.and_then(|entry| config_scalar(entry, "model"));
    let efforts = if routes
        .iter()
        .any(|route| route.provider.starts_with("deepseek-"))
    {
        ["off", "low", "high", "max"]
            .iter()
            .map(|effort| (*effort).to_owned())
            .collect()
    } else {
        Vec::new()
    };
    Ok(ProfileInventory {
        sections,
        plugins,
        routes,
        default_provider,
        default_model,
        efforts,
    })
}

/// Validate `package` and change one profile plugin dependency through the DSH CLI.
///
/// Runs `node --import tsx/esm apps/cli/src/bin.ts plugin --profile <profile>
/// add|remove <package>` with `repo_root` as the working directory. This starts
/// a package manager subprocess and can take a while, so callers run it on a
/// worker thread.
///
/// # Errors
///
/// Returns an error for a package that is not a plain npm specifier, when node
/// cannot be started, or when the command exits unsuccessfully. Failure details
/// combine the command's stderr (else stdout) with its exit code.
pub fn change_plugin(
    repo_root: &Path,
    profile: &str,
    action: PluginAction,
    package: &str,
) -> Result<String, String> {
    if !valid_package(package) {
        return Err(format!("invalid plugin package: {package}"));
    }
    let verb = match action {
        PluginAction::Add => "add",
        PluginAction::Remove => "remove",
    };
    let output = Command::new("node")
        .args([
            "--import",
            "tsx/esm",
            "apps/cli/src/bin.ts",
            "plugin",
            "--profile",
            profile,
            verb,
            package,
        ])
        .current_dir(repo_root)
        .env("TSX_TSCONFIG_PATH", "apps/cli/tsconfig.json")
        .output()
        .map_err(|error| format!("cannot run node: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        return Ok(stdout.trim().to_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let detail = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    Err(failure_detail(
        detail,
        output.status.code(),
        &format!("plugin {verb} failed"),
    ))
}

/// One parsed profile entry and the raw lines that follow its `- id:` line.
struct Entry {
    id: String,
    package: String,
    state: PluginState,
    section: String,
    body: Vec<String>,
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

/// Parse one stored schedule row, or `None` when it is malformed.
fn automation_task(key: &str, task: &Value) -> Option<AutomationTask> {
    let record = task.get("record")?;
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .unwrap_or(key);
    let kind = record.get("kind").and_then(Value::as_str)?;
    if !matches!(
        kind,
        "after" | "at" | "every" | "daily" | "weekly" | "cron" | "rrule"
    ) {
        return None;
    }
    let status = match task.get("status").and_then(Value::as_str).unwrap_or("active") {
        "active" => "active",
        "paused" => "paused",
        "inactive" | "ended" => "ended",
        _ => return None,
    };
    Some(AutomationTask {
        id: id.to_owned(),
        title: record
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        prompt: record
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        kind: kind.to_owned(),
        status: status.to_owned(),
        scheduled_at: instant(record.get("scheduledAt")),
        target: target_label(task)?,
        updated_at: instant(task.get("updatedAt")),
    })
}

/// Human label for a stored delivery destination.
fn target_label(task: &Value) -> Option<String> {
    let Some(target) = task.get("target").and_then(Value::as_object) else {
        return Some(match task.get("sessionId").and_then(Value::as_str) {
            Some(session) => format!("Session {session}"),
            None => "New session once".to_owned(),
        });
    };
    match target.get("kind").and_then(Value::as_str)? {
        "session" => Some(match target.get("sessionId").and_then(Value::as_str) {
            Some(session) => format!("Session {session}"),
            None => "Session".to_owned(),
        }),
        "new_once" => Some("New session once".to_owned()),
        "new" => Some("New session each run".to_owned()),
        _ => None,
    }
}

/// A non-empty stored instant string.
fn instant(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|instant| !instant.is_empty())
        .map(str::to_owned)
}

/// Ordering group for the automation list.
fn status_rank(status: &str) -> u8 {
    match status {
        "active" => 0,
        "paused" => 1,
        _ => 2,
    }
}

/// Ascending occurrence order with a missing occurrence after every present one.
fn scheduled_order(left: &Option<String>, right: &Option<String>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => left.cmp(right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Provider routes contributed by enabled adapters, deduplicated by provider.
fn provider_routes(entries: &[Entry]) -> Vec<ProviderRoute> {
    const DEEPSEEK_MODELS: [&str; 2] = ["deepseek-flash", "deepseek-v4-pro"];
    let mut routes = Vec::new();
    for entry in entries {
        if entry.state != PluginState::Enabled {
            continue;
        }
        let route = match entry.package.as_str() {
            "@deepseek-ai/dsh-llm-deepseek-api-key" => Some((
                "deepseek-official",
                "DeepSeek API",
                DEEPSEEK_MODELS
                    .iter()
                    .map(|model| (*model).to_owned())
                    .collect(),
            )),
            "@deepseek-ai/dsh-llm-deepseek-account" => Some((
                "deepseek-account",
                "DeepSeek account",
                DEEPSEEK_MODELS
                    .iter()
                    .map(|model| (*model).to_owned())
                    .collect(),
            )),
            "@deepseek-ai/dsh-llm-pi-ai" => Some(("pi-ai", "Pi AI", pi_ai_models(entry))),
            _ => None,
        };
        let Some((provider, label, models)) = route else {
            continue;
        };
        if routes.len() >= MAX_ROUTES
            || routes
                .iter()
                .any(|route: &ProviderRoute| route.provider == provider)
        {
            continue;
        }
        routes.push(ProviderRoute {
            provider: provider.to_owned(),
            label: label.to_owned(),
            models,
        });
    }
    routes
}

/// Model ids listed by an `llm-pi-ai` config, across all provider rows.
fn pi_ai_models(entry: &Entry) -> Vec<String> {
    let mut models = Vec::new();
    let mut index = 0;
    while index < entry.body.len() {
        let line = &entry.body[index];
        index += 1;
        let Some(rest) = line.trim().strip_prefix("models:") else {
            continue;
        };
        if indent_of(line) < 4 {
            continue;
        }
        let inline = rest.trim();
        if !inline.is_empty() {
            if let Some(items) = inline.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                for item in items.split(',') {
                    push_model(&mut models, scalar(item));
                }
            }
            continue;
        }
        let models_indent = indent_of(line);
        let start = index;
        let mut end = index;
        while end < entry.body.len() {
            let block_line = &entry.body[end];
            if !block_line.trim().is_empty() && indent_of(block_line) <= models_indent {
                break;
            }
            end += 1;
        }
        collect_model_items(&entry.body[start..end], &mut models);
        index = end;
    }
    models
}

/// Collect model ids from a `models:` list block.
fn collect_model_items(block: &[String], models: &mut Vec<String>) {
    let Some(list_indent) = block
        .iter()
        .filter(|line| line.trim_start().starts_with("- "))
        .map(|line| indent_of(line))
        .min()
    else {
        return;
    };
    let mut item: Option<(bool, String)> = None;
    for line in block {
        let indent = indent_of(line);
        let trimmed = line.trim_start();
        if indent == list_indent && trimmed.starts_with("- ") {
            if let Some((found, value)) = item.take() {
                if found {
                    push_model(models, value);
                }
            }
            let rest = trimmed[2..].trim();
            item = Some(if let Some(value) = rest.strip_prefix("id:") {
                (true, scalar(value))
            } else if rest.contains(':') {
                (false, String::new())
            } else {
                (true, scalar(rest))
            });
            continue;
        }
        if indent == list_indent + 2 {
            if let Some((found, value)) = item.as_mut() {
                if !*found {
                    if let Some(raw) = trimmed.strip_prefix("id:") {
                        *found = true;
                        *value = scalar(raw);
                    }
                }
            }
        }
    }
    if let Some((found, value)) = item {
        if found {
            push_model(models, value);
        }
    }
}

/// Append one deduplicated model id, within the route bound.
fn push_model(models: &mut Vec<String>, value: String) {
    if value.is_empty() || models.len() >= MAX_MODELS || models.iter().any(|model| *model == value) {
        return;
    }
    models.push(value);
}

/// Read a scalar `key:` value from an entry's top-level `config:` block.
fn config_scalar(entry: &Entry, key: &str) -> Option<String> {
    let mut in_config = false;
    for line in &entry.body {
        if line == "  config:" {
            in_config = true;
            continue;
        }
        if !in_config {
            continue;
        }
        let indent = indent_of(line);
        if indent < 4 {
            in_config = false;
            continue;
        }
        if indent != 4 {
            continue;
        }
        let Some(rest) = line
            .trim_start()
            .strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(':'))
        else {
            continue;
        };
        let value = rest.trim();
        if value.is_empty() || value.starts_with("!!js") || value.starts_with("!js") {
            return None;
        }
        return Some(scalar(value));
    }
    None
}

/// Display name for one dump source bundle.
fn section_display(token: &str) -> String {
    let token = token.trim();
    if token.is_empty() {
        return String::new();
    }
    token
        .strip_prefix("@deepseek-ai/dsh-")
        .map_or_else(|| token.rsplit('/').next().unwrap_or(token).to_owned(), str::to_owned)
}

/// Interpret an entry's `disabled:` value.
fn disabled_state(raw: &str) -> PluginState {
    match raw.trim() {
        "true" => PluginState::Disabled,
        "false" => PluginState::Enabled,
        _ => PluginState::Conditional,
    }
}

/// Strip surrounding YAML quotes from one scalar value.
fn scalar(raw: &str) -> String {
    let value = raw.trim();
    for quote in ['\'', '"'] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|inner| inner.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    value.to_owned()
}

/// Leading spaces of one already-unwrapped line.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Package specifiers accepted by the plugin commands.
fn valid_package(package: &str) -> bool {
    let mut chars = package.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric() || first == '@') {
        return false;
    }
    let allowed = |character: char| {
        character.is_ascii_alphanumeric() || matches!(character, '@' | '.' | '_' | '/' | '-')
    };
    if !chars.all(allowed) {
        return false;
    }
    !package.contains("..") && !package.contains("//")
}

/// Format a failed subprocess result with bounded diagnostics and its exit code.
fn failure_detail(detail: &str, code: Option<i32>, fallback: &str) -> String {
    let detail: String = detail.chars().take(MAX_DIAGNOSTIC_CHARS).collect();
    let code = code.map_or_else(|| "signal".to_owned(), |code| code.to_string());
    if detail.trim().is_empty() {
        format!("{fallback} (exit code {code})")
    } else {
        format!("{} (exit code {code})", detail.trim())
    }
}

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
        assert_eq!(profile.efforts, ["off", "low", "high", "max"]);
        assert_eq!(
            profile
                .routes
                .iter()
                .map(|route| route.provider.as_str())
                .collect::<Vec<_>>(),
            ["deepseek-official", "deepseek-account", "pi-ai"]
        );
        assert_eq!(profile.routes[0].label, "DeepSeek API");
        assert_eq!(profile.routes[1].label, "DeepSeek account");
        assert_eq!(profile.routes[2].label, "Pi AI");
        assert_eq!(profile.routes[2].models, ["beam-contributor", "deepseek-v4.1-flash"]);
        assert_eq!(profile.routes[0].models, ["deepseek-flash", "deepseek-v4-pro"]);
    }

    #[test]
    fn profile_dump_skips_disabled_routes_and_offers_no_deepseek_efforts() {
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
        assert!(profile.efforts.is_empty());
        assert_eq!(profile.default_provider, None);
    }

    #[test]
    fn profile_dump_rejects_empty_and_nameless_documents() {
        assert!(parse_profile_dump("").is_err());
        assert!(parse_profile_dump("# == @deepseek-ai/dsh-base\n- id: nameless\n").is_err());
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
