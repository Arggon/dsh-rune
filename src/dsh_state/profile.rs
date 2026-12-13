use super::*;

use crate::runtime::launch_bundle::{AuxRoot, resolve_aux_root};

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

/// Read the plugin inventory of `profile` by composing it through the DSH CLI.
///
/// Runs the config dump with `repo_root` as the working directory and
/// parses stdout. The dump carries the same launch overlays the runtime
/// spawns with (source patch, Rune patch, and the per-profile Rune
/// overlay when present), so entries only those layers insert appear
/// with their effective state. `home` names the harness home the dump
/// reads; when present it is also exported as `DSH_HOME`. The CLI's
/// stderr, or the exit code when it printed nothing, becomes the error.
pub fn read_profile(
    repo_root: &Path,
    home: Option<&Path>,
    profile: &str,
) -> Result<ProfileInventory, String> {
    let aux = resolve_aux(repo_root)?;
    let mut command = Command::new("node");
    command
        .args(dump_overlay_args(&aux, home, profile))
        .current_dir(&aux.root);
    aux.apply_env(&mut command);
    if let Some(home) = home {
        let absolute = std::path::absolute(home).unwrap_or_else(|_| home.to_path_buf());
        command.env("DSH_HOME", absolute);
    }
    let output = command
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
    let mut section_rune = false;
    let mut pending: Option<Entry> = None;
    for line in dump.lines().take(MAX_DUMP_LINES) {
        if let Some(rest) = line.strip_prefix("# == ") {
            if let Some(entry) = pending.take() {
                entries.push(entry);
            }
            let token = rest.split(',').next().unwrap_or_default().trim();
            section_rune = token.ends_with("sdk-rune.cordis.patch.yml");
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
                rune_patch: section_rune,
                body: Vec::new(),
            });
            continue;
        }
        let Some(entry) = pending.as_mut() else {
            continue;
        };
        entry.body.push(line.to_owned());
        if entry.package.is_empty()
            && let Some(rest) = line.strip_prefix("  name:")
        {
            entry.package = scalar(rest);
            continue;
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
            rune_patch: entry.rune_patch,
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
    Ok(ProfileInventory {
        sections,
        plugins,
        routes,
        default_provider,
        default_model,
    })
}

/// Resolve the auxiliary launch root for a caller hint against the process
/// environment and the process working directory (the same fallback the
/// runtime config uses). The typed launch error becomes the panel error so
/// a missing checkout/bundle names its first missing part instead of a
/// downstream `tsx` module failure.
fn resolve_aux(hint: &Path) -> Result<AuxRoot, String> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| hint.to_path_buf());
    resolve_aux_root(hint, &cwd, &crate::runtime::launch::ProcessEnvironment)
        .map_err(|error| error.to_string())
}

/// Arguments for the inventory dump: the profile plus the launch overlays
/// the runtime spawns with, in launch order. The per-profile Rune overlay
/// joins only when its file exists, matching launch resolution.
fn dump_overlay_args(aux: &AuxRoot, home: Option<&Path>, profile: &str) -> Vec<String> {
    let mut args = aux.profile_args(profile, &["--dump-config"]);
    // Insert the per-profile overlay before --dump-config (last patch slot),
    // matching launch order where the overlay applies above every patch.
    if let Some(overlay) = home.map(|home| crate::profile_config::rune_overlay_path(home, profile))
        && overlay.exists()
    {
        args.pop();
        args.push("--patch".to_owned());
        args.push(overlay.to_string_lossy().into_owned());
        args.push("--dump-config".to_owned());
    }
    args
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
    let aux = resolve_aux(repo_root)?;
    let mut args = aux.cli_args();
    args.extend(
        ["plugin", "--profile", profile, verb, package]
            .iter()
            .map(|arg| (*arg).to_owned()),
    );
    let mut plugin_command = Command::new("node");
    plugin_command.args(&args).current_dir(&aux.root);
    aux.apply_env(&mut plugin_command);
    let output = plugin_command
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
pub(super) struct Entry {
    id: String,
    package: String,
    state: PluginState,
    section: String,
    rune_patch: bool,
    body: Vec<String>,
}

/// Provider routes contributed by enabled adapters, deduplicated by provider.
pub(super) fn provider_routes(entries: &[Entry]) -> Vec<ProviderRoute> {
    const DEEPSEEK_MODELS: [&str; 2] = ["deepseek-flash", "deepseek-v4-pro"];
    let mut routes = Vec::new();
    for entry in entries {
        if entry.state != PluginState::Enabled {
            continue;
        }
        let owned: Vec<ProviderRoute> = match entry.package.as_str() {
            "@deepseek-ai/dsh-llm-deepseek-api-key" => vec![ProviderRoute {
                provider: "deepseek-official".to_owned(),
                label: "DeepSeek API".to_owned(),
                models: DEEPSEEK_MODELS
                    .iter()
                    .map(|model| (*model).to_owned())
                    .collect(),
                model_efforts: deepseek_model_efforts(&DEEPSEEK_MODELS),
            }],
            "@deepseek-ai/dsh-llm-deepseek-account" => vec![ProviderRoute {
                provider: "deepseek-account".to_owned(),
                label: "DeepSeek account".to_owned(),
                models: DEEPSEEK_MODELS
                    .iter()
                    .map(|model| (*model).to_owned())
                    .collect(),
                model_efforts: deepseek_model_efforts(&DEEPSEEK_MODELS),
            }],
            "@deepseek-ai/dsh-llm-pi-ai" => pi_ai_routes(entry).unwrap_or_else(|| {
                vec![{
                    let (models, model_efforts) = pi_ai_models(entry);
                    ProviderRoute {
                        provider: "pi-ai".to_owned(),
                        label: "Pi AI".to_owned(),
                        models,
                        model_efforts,
                    }
                }]
            }),
            _ => Vec::new(),
        };
        for route in owned {
            if routes.len() >= MAX_ROUTES
                || routes
                    .iter()
                    .any(|existing: &ProviderRoute| existing.provider == route.provider)
            {
                continue;
            }
            routes.push(route);
        }
    }
    routes
}

/// One route per entry of the `providers` dict in an `llm-pi-ai`
/// config dump, in dict order. The dict key is the route id and its
/// `displayName` (defaulting to the key, as the adapter resolves it)
/// is the label, so a provider added in Settings > Models appears in
/// the picker under its own id instead of a merged pi-ai row. Returns
/// `None` when the dump carries no `providers:` mapping at all (the
/// caller then keeps the legacy merged row), and an empty list for the
/// dormant inline `providers: {}`.
pub(super) fn pi_ai_routes(entry: &Entry) -> Option<Vec<ProviderRoute>> {
    let at = entry
        .body
        .iter()
        .position(|line| indent_of(line) == 4 && line.trim_start().starts_with("providers:"))?;
    let rest = entry.body[at]
        .trim_start()
        .strip_prefix("providers:")?
        .trim();
    if rest.starts_with('{') {
        return Some(Vec::new());
    }
    let mut routes: Vec<ProviderRoute> = Vec::new();
    let mut index = at + 1;
    while index < entry.body.len() {
        let line = &entry.body[index];
        if !line.trim().is_empty() && indent_of(line) <= 4 {
            break;
        }
        index += 1;
        if indent_of(line) != 6 {
            continue;
        }
        let Some(key) = line.trim().strip_suffix(':') else {
            continue;
        };
        let provider = scalar(key);
        if provider.is_empty() {
            continue;
        }
        let start = index;
        let mut end = index;
        while end < entry.body.len() {
            let block_line = &entry.body[end];
            if !block_line.trim().is_empty() && indent_of(block_line) <= 6 {
                break;
            }
            end += 1;
        }
        let block = &entry.body[start..end];
        let display = block.iter().find_map(|block_line| {
            if indent_of(block_line) != 8 {
                return None;
            }
            block_line
                .trim_start()
                .strip_prefix("displayName:")
                .map(scalar)
        });
        let mut models = Vec::new();
        let mut model_efforts = std::collections::BTreeMap::new();
        collect_route_models(block, &mut models, &mut model_efforts);
        routes.push(ProviderRoute {
            provider: provider.clone(),
            label: display.filter(|name| !name.is_empty()).unwrap_or(provider),
            models,
            model_efforts,
        });
        index = end;
    }
    Some(routes)
}

/// Model ids and declared reasoning efforts from one pi-ai route
/// block's `models:` list.
pub(super) fn collect_route_models(
    block: &[String],
    models: &mut Vec<String>,
    model_efforts: &mut std::collections::BTreeMap<String, Vec<String>>,
) {
    let Some(at) = block
        .iter()
        .position(|line| indent_of(line) == 8 && line.trim_start().starts_with("models:"))
    else {
        return;
    };
    let rest = block[at].trim_start().strip_prefix("models:").unwrap_or("");
    let inline = rest.trim();
    let models_indent = indent_of(&block[at]);
    if !inline.is_empty() {
        if let Some(items) = inline
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
        {
            for item in items.split(',') {
                push_model(models, scalar(item));
            }
        }
        return;
    }
    let mut end = at + 1;
    while end < block.len() {
        let line = &block[end];
        if !line.trim().is_empty() && indent_of(line) <= models_indent {
            break;
        }
        end += 1;
    }
    collect_model_items(&block[at + 1..end], models, model_efforts);
}
/// Model ids and declared reasoning efforts listed by an
/// `llm-pi-ai` config, across all provider rows.
pub(super) fn pi_ai_models(
    entry: &Entry,
) -> (Vec<String>, std::collections::BTreeMap<String, Vec<String>>) {
    let mut models = Vec::new();
    let mut model_efforts = std::collections::BTreeMap::new();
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
        collect_model_items(&entry.body[start..end], &mut models, &mut model_efforts);
        index = end;
    }
    (models, model_efforts)
}

/// Collect model ids and declared reasoning efforts from a `models:`
/// list block.
pub(super) fn collect_model_items(
    block: &[String],
    models: &mut Vec<String>,
    model_efforts: &mut std::collections::BTreeMap<String, Vec<String>>,
) {
    let Some(list_indent) = block
        .iter()
        .filter(|line| line.trim_start().starts_with("- "))
        .map(|line| indent_of(line))
        .min()
    else {
        return;
    };
    let field_indent = list_indent + 2;
    let mut item: Option<(bool, String)> = None;
    let mut item_efforts: Vec<String> = Vec::new();
    let mut in_efforts = false;
    for line in block {
        let indent = indent_of(line);
        let trimmed = line.trim_start();
        if indent == list_indent && trimmed.starts_with("- ") {
            flush_model_item(item.take(), &mut item_efforts, models, model_efforts);
            in_efforts = false;
            let rest = trimmed[2..].trim();
            item = Some(if let Some(value) = rest.strip_prefix("id:") {
                (true, scalar(value))
            } else if rest.contains(':') {
                (false, String::new())
            } else {
                (true, scalar(rest))
            });
            if let Some(value) = rest.strip_prefix("reasoningEfforts:") {
                in_efforts = parse_reasoning_efforts(value, &mut item_efforts);
            }
            continue;
        }
        if in_efforts && indent > field_indent {
            push_effort_level(trimmed, &mut item_efforts);
            continue;
        }
        if indent <= field_indent {
            in_efforts = false;
        }
        if indent == field_indent {
            if let Some((found, value)) = item.as_mut()
                && !*found
                && let Some(raw) = trimmed.strip_prefix("id:")
            {
                *found = true;
                *value = scalar(raw);
                continue;
            }
            if let Some(value) = trimmed.strip_prefix("reasoningEfforts:") {
                in_efforts = parse_reasoning_efforts(value, &mut item_efforts);
            }
        }
    }
    flush_model_item(item, &mut item_efforts, models, model_efforts);
}

/// Record one finished `models:` item: its id joins the catalog and
/// its declared efforts, when any, join the per-model map.
fn flush_model_item(
    item: Option<(bool, String)>,
    item_efforts: &mut Vec<String>,
    models: &mut Vec<String>,
    model_efforts: &mut std::collections::BTreeMap<String, Vec<String>>,
) {
    if let Some((found, value)) = item
        && found
    {
        push_model(models, value.clone());
        if models.contains(&value) && !item_efforts.is_empty() {
            model_efforts.insert(value, std::mem::take(item_efforts));
            return;
        }
    }
    item_efforts.clear();
}

/// Read the value after `reasoningEfforts:` on one dump line into
/// `efforts`. Returns whether following deeper-indented lines are the
/// block-dict form. `false`, an inline empty dict, and any other
/// inline scalar declare no efforts here; the block form collects
/// one level per `level: wire` line.
fn parse_reasoning_efforts(value: &str, efforts: &mut Vec<String>) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return true;
    }
    if let Some(inner) = value.strip_prefix('{').and_then(|v| v.strip_suffix('}')) {
        for pair in inner.split(',') {
            push_effort_level(pair, efforts);
        }
    }
    false
}

/// Append one declared effort level from a `level: wire` fragment.
/// A level with no wire value counts only for `off`, which the picker
/// reads as the provider default; other valueless levels declare
/// nothing selectable.
fn push_effort_level(fragment: &str, efforts: &mut Vec<String>) {
    let Some((level, wire)) = fragment.split_once(':') else {
        return;
    };
    let level = scalar(level);
    let wire = wire.trim();
    if level.is_empty() || efforts.contains(&level) {
        return;
    }
    let declared = !wire.is_empty() && wire != "null" && wire != "~";
    if declared || level == "off" {
        efforts.push(level);
    }
}

/// Efforts supported by every DeepSeek route model, keyed by model id.
fn deepseek_model_efforts(models: &[&str]) -> std::collections::BTreeMap<String, Vec<String>> {
    models
        .iter()
        .map(|model| {
            (
                (*model).to_string(),
                DEEPSEEK_EFFORTS
                    .iter()
                    .map(|effort| (*effort).to_string())
                    .collect(),
            )
        })
        .collect()
}

/// Append one deduplicated model id, within the route bound.
pub(super) fn push_model(models: &mut Vec<String>, value: String) {
    if value.is_empty() || models.len() >= MAX_MODELS || models.contains(&value) {
        return;
    }
    models.push(value);
}

/// Read a scalar `key:` value from an entry's top-level `config:` block.
pub(super) fn config_scalar(entry: &Entry, key: &str) -> Option<String> {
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
pub(super) fn section_display(token: &str) -> String {
    let token = token.trim();
    if token.is_empty() {
        return String::new();
    }
    let base = token.strip_prefix("@deepseek-ai/dsh-").map_or_else(
        || token.rsplit('/').next().unwrap_or(token).to_owned(),
        str::to_owned,
    );
    base.strip_suffix(".cordis.patch.yml")
        .unwrap_or(&base)
        .to_owned()
}

/// Interpret an entry's `disabled:` value.
pub(super) fn disabled_state(raw: &str) -> PluginState {
    match raw.trim() {
        "true" => PluginState::Disabled,
        "false" => PluginState::Enabled,
        _ => PluginState::Conditional,
    }
}

/// Strip surrounding YAML quotes from one scalar value.
pub(super) fn scalar(raw: &str) -> String {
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
pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Package specifiers accepted by the plugin commands.
pub(super) fn valid_package(package: &str) -> bool {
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
pub(super) fn failure_detail(detail: &str, code: Option<i32>, fallback: &str) -> String {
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
    use super::*;
    use std::path::PathBuf;

    fn checkout_aux() -> AuxRoot {
        AuxRoot {
            root: PathBuf::from("/nonexistent"),
            bundle: false,
        }
    }

    #[test]
    fn dump_args_always_carry_the_launch_patches() {
        let args = dump_overlay_args(&checkout_aux(), None, "sdk");
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--patch", crate::runtime::launch::SOURCE_PATCH])
        );
        assert!(args.windows(2).any(|pair| pair
            == [
                "--patch",
                crate::runtime::launch::rune_patch_arg(Path::new("/nonexistent")).as_str()
            ]));
        assert_eq!(args.last().map(String::as_str), Some("--dump-config"));
    }

    #[test]
    fn dump_args_add_the_rune_overlay_only_when_it_exists() {
        let home = std::env::temp_dir().join(format!("dsh-rune-dump-args-{}", std::process::id()));
        let overlay = crate::profile_config::rune_overlay_path(&home, "sdk");
        let _ = std::fs::remove_file(&overlay);
        let text = overlay.to_string_lossy().into_owned();
        let args = dump_overlay_args(&checkout_aux(), Some(&home), "sdk");
        assert!(!args.iter().any(|arg| arg == &text));

        std::fs::create_dir_all(overlay.parent().expect("overlay dir")).expect("create dirs");
        std::fs::write(&overlay, "[]\n").expect("write overlay");
        let args = dump_overlay_args(&checkout_aux(), Some(&home), "sdk");
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--patch", text.as_str()])
        );
        let _ = std::fs::remove_dir_all(&home);
    }
}
