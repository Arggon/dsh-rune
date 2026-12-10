//! Provider route entries in the profile patch: add, edit, remove, and
//! parse one pi-ai `providers` dict route under the `llm-pi-ai` entry.
//!
//! The pi-ai adapter mounts dormant in the base profile and registers a
//! route for every entry of its `providers` dict (the dict key IS the
//! route; see `packages/llm/llm-pi-ai/src/config.ts`). Rune writes those
//! entries through the same targeted-override patch shape the shipped
//! fixtures use (`- id: llm-pi-ai` plus `config.providers`), so every
//! write still goes through [`super::apply`] with dump validation,
//! backup, and rollback.

use super::entries::{
    append_entry, duplicate_message, json_string, scalar_value, valid_env_key, validate_label,
    yaml_scalar,
};

mod upgrade;

use upgrade::models_needing_route_upgrade;

/// Loader id of the pi-ai adapter entry targeted by provider overrides.
const PI_AI_ENTRY_ID: &str = "llm-pi-ai";
/// Longest accepted provider route id.
const MAX_PROVIDER_CHARS: usize = 64;
/// Longest accepted provider display name.
const MAX_DISPLAY_CHARS: usize = 120;

/// Wire protocols a hand-declared pi-ai route may name, in the adapter's
/// offered order (`supportedProtocols` in
/// `packages/llm/llm-pi-ai/src/provider.ts`).
pub const SUPPORTED_APIS: [&str; 4] = [
    "openai-completions",
    "openai-responses",
    "anthropic-messages",
    "google-generative-ai",
];

/// One pi-ai provider route to write into the patch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderSpec {
    /// Route id; the `providers` dict key a request selects.
    pub provider: String,
    /// Display name; empty omits `displayName` (the route id is the label).
    pub display_name: String,
    /// Wire protocol for a hand-declared route; `None` keeps the catalog's.
    pub api: Option<String>,
    /// Endpoint override; `None` keeps the catalog endpoint.
    pub base_url: Option<String>,
    /// Credential reference name (environment-style key); empty omits it.
    pub api_key_env: String,
    /// Model ids served by the route; at least one is required.
    pub models: Vec<String>,
}

impl ProviderSpec {
    /// Validate this spec at the profile boundary, before any patch text
    /// is built. Mirrors the connector spec checks: names are bounded
    /// tokens, scalars carry no control characters, and the model list
    /// is non-empty without duplicates.
    ///
    /// # Errors
    ///
    /// Returns an error naming the first invalid field.
    pub fn validate(&self) -> Result<(), String> {
        if !valid_provider(&self.provider) {
            return Err(
                "The provider id must be 1-64 characters of A-Z, a-z, 0-9, '_', '-', or '.', starting with a letter or digit"
                    .to_owned(),
            );
        }
        let display = self.display_name.trim();
        if display.chars().count() > MAX_DISPLAY_CHARS {
            return Err(format!(
                "The display name is longer than {MAX_DISPLAY_CHARS} characters"
            ));
        }
        if display.chars().any(char::is_control) {
            return Err("The display name contains control characters".to_owned());
        }
        let api = self
            .api
            .as_deref()
            .map(str::trim)
            .filter(|api| !api.is_empty());
        if let Some(api) = api.filter(|api| !SUPPORTED_APIS.contains(api)) {
            return Err(format!(
                "Unknown protocol {api:?}; use one of {}",
                SUPPORTED_APIS.join(", ")
            ));
        }
        if let Some(url) = self
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            validate_label("the base URL", url)?;
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err("The base URL must start with http:// or https://".to_owned());
            }
            if url.chars().any(char::is_whitespace) {
                return Err("The base URL contains whitespace".to_owned());
            }
        }
        let key = self.api_key_env.trim();
        if !key.is_empty() && !valid_env_key(key) {
            return Err(format!(
                "The credential reference {key:?} must start with a letter or '_' and contain only letters, digits, and '_'"
            ));
        }
        if self.models.is_empty() {
            return Err("The provider needs at least one model id".to_owned());
        }
        let mut seen: Vec<&str> = Vec::with_capacity(self.models.len());
        for model in &self.models {
            let model = model.trim();
            if model.is_empty() || model.chars().any(char::is_control) {
                return Err("A model id is empty or contains control characters".to_owned());
            }
            if seen.contains(&model) {
                return Err(format!("The model id {model:?} is listed more than once"));
            }
            seen.push(model);
        }
        Ok(())
    }
}

/// Whether `provider` is a usable pi-ai route id.
pub fn valid_provider(provider: &str) -> bool {
    let count = provider.chars().count();
    (1..=MAX_PROVIDER_CHARS).contains(&count)
        && provider
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
        && provider
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'))
}

/// Whether removing `target` must be refused because it is the current
/// route's provider. The caller renders the localized refusal; this is
/// the pure decision both the detail page and tests share.
pub fn removal_refused(current_provider: &str, target: &str) -> bool {
    !target.is_empty() && current_provider == target
}

/// A model a written provider entry cannot serve: the installed
/// catalog does not describe it and no route protocol is derivable,
/// so llm-pi-ai would refuse the route at initialize. The caller
/// renders the localized refusal; this is the pure decision both the
/// add form and the detail save share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteApiRefusal {
    /// Provider route the entry would be written under.
    pub provider: String,
    /// First model with no derivable route protocol.
    pub model: String,
}

/// The protocol and endpoint a written entry must carry so every
/// model on it resolves at initialize, or the refusal naming the
/// model it cannot serve. An `api` of `None` keeps the catalog's
/// per-model protocols; a `base_url` of `None` writes no endpoint
/// beyond the spec's own. Derivation order: the spec's protocol,
/// the replaced entry's protocol, the provider template's protocol,
/// then sibling evidence: the protocol every catalog-described
/// model on the entry agrees on, else the template's evidenced
/// model, with the endpoint that sibling's catalog entry records
/// when the spec carries none. Sibling evidence rescues a
/// catalog-unknown model only for a provider whose catalog Rune
/// describes completely.
///
/// # Errors
///
/// Returns a refusal when a catalog-unknown model on a completely
/// described provider has no derivable protocol, or has one but no
/// endpoint any source supplies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteResolution {
    /// Route protocol to write, when the entry must name one.
    pub api: Option<String>,
    /// Endpoint to write when the spec carries none and a model the
    /// catalog does not describe needs one; `None` writes no endpoint.
    pub base_url: Option<String>,
}

pub fn resolve_route(
    spec: &ProviderSpec,
    existing: Option<&ProviderSpec>,
) -> Result<RouteResolution, RouteApiRefusal> {
    let provider = spec.provider.trim();
    let refusal = |model: &str| RouteApiRefusal {
        provider: provider.to_string(),
        model: model.to_string(),
    };
    let nonempty = |value: Option<&str>| {
        value.map(str::trim).filter(|value| !value.is_empty()).map(str::to_string)
    };
    let spec_base = nonempty(spec.base_url.as_deref());
    let mut sibling_api: Option<&'static str> = None;
    let mut sibling_base: Option<&'static str> = None;
    let mut disagrees = false;
    let mut unaccounted: Option<&str> = None;
    for model in &spec.models {
        let model = model.trim();
        match crate::provider_templates::catalog_model_api(provider, model) {
            Some(api) if SUPPORTED_APIS.contains(&api) => {
                if sibling_api.is_some_and(|known| known != api) {
                    disagrees = true;
                } else {
                    sibling_api = Some(api);
                    sibling_base =
                        crate::provider_templates::catalog_model_base_url(provider, model);
                }
            }
            Some(_) => disagrees = true,
            None if crate::provider_templates::live_model_route(provider, model).is_some() => {}
            None => unaccounted = unaccounted.or(Some(model)),
        }
    }
    let template = crate::provider_templates::provider_templates()
        .iter()
        .find(|template| template.provider == provider);
    let template_evidence = template.and_then(|template| template.model).and_then(|model| {
        let api = crate::provider_templates::catalog_model_api(provider, model)?;
        SUPPORTED_APIS.contains(&api).then_some((
            api,
            crate::provider_templates::catalog_model_base_url(provider, model),
        ))
    });
    let evidence = if disagrees {
        None
    } else {
        sibling_api.map(|api| (api, sibling_base)).or(template_evidence)
    };
    let candidate = nonempty(spec.api.as_deref())
        .or_else(|| existing.and_then(|entry| nonempty(entry.api.as_deref())))
        .or_else(|| template.and_then(|template| template.api.map(str::to_string)));
    let complete = crate::provider_templates::catalog_models_complete(provider);
    if let Some(api) = candidate {
        let fill_base = if spec_base.is_none() {
            template
                .and_then(|template| template.base_url.map(str::to_string))
                .or_else(|| {
                    evidence
                        .filter(|(known, _)| *known == api)
                        .and_then(|(_, base)| base.map(str::to_string))
                })
        } else {
            None
        };
        if complete
            && spec_base.is_none()
            && fill_base.is_none()
            && let Some(model) = unaccounted
        {
            return Err(refusal(model));
        }
        return Ok(RouteResolution { api: Some(api), base_url: fill_base });
    }
    if let Some(model) = unaccounted {
        if let Some((api, base)) = evidence {
            let fill_base = if spec_base.is_none() { base.map(str::to_string) } else { None };
            if complete && spec_base.is_none() && fill_base.is_none() {
                return Err(refusal(model));
            }
            return Ok(RouteResolution {
                api: Some(api.to_string()),
                base_url: fill_base,
            });
        }
        if complete {
            return Err(refusal(model));
        }
    }
    Ok(RouteResolution { api: None, base_url: None })
}


/// The patch lines for one route entry at dict indentation.
fn provider_lines(spec: &ProviderSpec) -> Vec<String> {
    let mut lines = vec![format!("      {}:", yaml_scalar(spec.provider.trim()))];
    let display = spec.display_name.trim();
    if !display.is_empty() {
        lines.push(format!("        displayName: {}", json_string(display)));
    }
    if let Some(api) = spec
        .api
        .as_deref()
        .map(str::trim)
        .filter(|api| !api.is_empty())
    {
        lines.push(format!("        api: {}", json_string(api)));
    }
    if let Some(url) = spec
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    {
        lines.push(format!("        baseURL: {}", json_string(url)));
    }
    let key = spec.api_key_env.trim();
    if !key.is_empty() {
        lines.push(format!("        apiKeyEnv: {}", json_string(key)));
    }
    lines.push("        models:".to_string());
    let route_api_named = spec.api.as_deref().map(str::trim).is_some_and(|api| !api.is_empty());
    for model in &spec.models {
        let model = model.trim();
        lines.push(format!("          - id: {}", json_string(model)));
        if !route_api_named
            && crate::provider_templates::catalog_model_api(spec.provider.trim(), model).is_none()
            && let Some((api, base_url)) =
                crate::provider_templates::live_model_route(spec.provider.trim(), model)
        {
            lines.push(format!("            api: {}", json_string(api)));
            lines.push(format!("            baseURL: {}", json_string(base_url)));
        }
    }
    lines
}

/// Leading-space count of one line.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The scalar on one `- id:` entry line with at most two leading spaces.
fn entry_id_of(line: &str) -> Option<String> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 2 {
        return None;
    }
    let rest = trimmed.strip_prefix("- id:")?.strip_prefix(' ')?;
    scalar_value(rest)
}

/// Line range `[start, end)` of the `llm-pi-ai` entry block.
fn pi_ai_range(lines: &[&str]) -> Option<(usize, usize)> {
    let start = lines
        .iter()
        .position(|line| entry_id_of(line).as_deref() == Some(PI_AI_ENTRY_ID))?;
    let mut end = start + 1;
    while end < lines.len() && !lines[end].starts_with("- ") {
        end += 1;
    }
    Some((start, end))
}

/// The `providers:` line index inside the pi-ai block, and whether it is
/// the inline empty dict `providers: {}`.
fn providers_line(lines: &[&str], range: (usize, usize)) -> Option<(usize, bool)> {
    (range.0..range.1).find_map(|index| {
        let line = lines[index];
        if indent_of(line) != 4 {
            return None;
        }
        let trimmed = line.trim_start();
        let rest = trimmed.strip_prefix("providers:")?;
        Some((index, rest.trim().starts_with('{')))
    })
}

/// End of the providers mapping: the first line at or below mapping
/// indentation after the `providers:` line, or the entry block end.
fn providers_end(lines: &[&str], range: (usize, usize), at: usize) -> usize {
    let mut end = at + 1;
    while end < range.1 {
        let line = lines[end];
        if !line.trim().is_empty() && indent_of(line) <= 4 {
            break;
        }
        end += 1;
    }
    end
}

/// The route key named by one dict line at route indentation.
fn route_key_of(line: &str) -> Option<String> {
    if indent_of(line) != 6 {
        return None;
    }
    let trimmed = line.trim();
    let key = trimmed.strip_suffix(':')?;
    if key.contains(':') && !key.starts_with('"') && !key.starts_with('\'') {
        return None;
    }
    scalar_value(key)
}

/// Line range `[start, end)` of one route block inside the providers dict.
fn route_range(lines: &[&str], range: (usize, usize), provider: &str) -> Option<(usize, usize)> {
    let (at, _) = providers_line(lines, range)?;
    let end_of_dict = providers_end(lines, range, at);
    let start = (at + 1..end_of_dict)
        .find(|index| route_key_of(lines[*index]).as_deref() == Some(provider))?;
    let mut end = start + 1;
    while end < end_of_dict {
        let line = lines[end];
        if !line.trim().is_empty() && indent_of(line) <= 6 {
            break;
        }
        end += 1;
    }
    Some((start, end))
}

/// Whether the patch carries a `providers` route for `provider`.
pub fn provider_present(text: &str, provider: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    pi_ai_range(&lines).is_some_and(|range| route_range(&lines, range, provider).is_some())
}

/// Splice `replacement` over `range`, preserving outside lines exactly.
fn splice(text: &str, range: (usize, usize), replacement: &[String]) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for line in &lines[..range.0] {
        out.push_str(line);
        out.push('\n');
    }
    for line in replacement {
        out.push_str(line);
        out.push('\n');
    }
    for line in &lines[range.1..] {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Insert `block` lines into the patch, creating the `llm-pi-ai` override
/// entry, its `config:`, or its `providers:` mapping when absent.
fn insert_route(text: &str, block: Vec<String>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        let mut entry = vec![
            format!("- id: {}", yaml_scalar(PI_AI_ENTRY_ID)),
            "  config:".to_string(),
            "    providers:".to_string(),
        ];
        entry.extend(block);
        return append_entry(text, &entry.join("\n"));
    };
    if let Some((at, inline)) = providers_line(&lines, range) {
        if inline {
            let mut replacement = vec!["    providers:".to_string()];
            replacement.extend(block);
            return splice(text, (at, at + 1), &replacement);
        }
        let end = providers_end(&lines, range, at);
        return splice(text, (end, end), &block);
    }
    let has_config = (range.0..range.1)
        .any(|index| indent_of(lines[index]) == 2 && lines[index].trim() == "config:");
    if has_config {
        let mut insertion = vec!["    providers:".to_string()];
        insertion.extend(block);
        return splice(text, (range.1, range.1), &insertion);
    }
    let mut insertion = vec!["  config:".to_string(), "    providers:".to_string()];
    insertion.extend(block);
    splice(text, (range.1, range.1), &insertion)
}

/// The route protocol written in the patch block for `provider`,
/// when the block carries one. Reads the block without validating
/// the whole spec, so replacing a hand-written block stays possible.
fn route_api_of(text: &str, provider: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let range = pi_ai_range(&lines)?;
    let route = route_range(&lines, range, provider)?;
    lines[route.0..route.1].iter().find_map(|line| {
        if indent_of(line) != 8 {
            return None;
        }
        line.trim_start()
            .strip_prefix("api:")
            .and_then(scalar_value)
            .filter(|value| !value.is_empty())
    })
}

/// Resolve the protocol `spec` must be written with, refusing a model
/// no protocol resolves to. `existing` is the block being replaced.
fn effective_spec(
    spec: &ProviderSpec,
    existing: Option<&ProviderSpec>,
) -> Result<ProviderSpec, String> {
    let mut effective = spec.clone();
    match resolve_route(spec, existing) {
        Ok(resolution) => {
            if resolution.api.is_some() {
                effective.api = resolution.api;
            }
            if resolution.base_url.is_some() {
                effective.base_url = resolution.base_url;
            }
        }
        Err(refusal) => {
            return Err(format!(
                "Provider {:?} model {:?} needs an api the entry cannot supply; the installed catalog does not describe it and no sibling protocol is derivable, so remove the model id or add it through a route that declares its protocol",
                refusal.provider, refusal.model
            ));
        }
    }
    Ok(effective)
}

/// Append provider `spec` to the patch's pi-ai `providers` dict.
///
/// # Errors
///
/// Returns an error when the spec is invalid (see
/// [`ProviderSpec::validate`]) or the route is already present.
pub fn append_provider(text: &str, spec: &ProviderSpec) -> Result<String, String> {
    spec.validate()?;
    if provider_present(text, spec.provider.trim()) {
        return Err(duplicate_message(spec.provider.trim()));
    }
    let effective = effective_spec(spec, None)?;
    Ok(insert_route(text, provider_lines(&effective)))
}

/// What a merge-add of one provider into the patch did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderMergeOutcome {
    /// The route was absent and appended, the existing entry gained
    /// the listed models, or a listed model already present gained the
    /// per-model route it lacked. The patch text changed.
    Added {
        /// Route id that was merged under.
        provider: String,
        /// Model ids newly joined or newly given a per-model route, in
        /// form order.
        added_models: Vec<String>,
    },
    /// The existing entry already carried every submitted model, so
    /// the patch text is unchanged and nothing needs applying.
    AlreadyConnected {
        /// Route id that was already configured.
        provider: String,
    },
}

/// Merge `spec` models into the patch entry for the same route,
/// appending a new route when the patch carries none. An existing
/// entry keeps every field it already declares (display name, route
/// protocol, endpoint, credential reference) and every model the
/// submission did not name; submitted models the entry lacks join in
/// form order. A catalog-unknown model is written with the per-model
/// protocol and endpoint `crate::provider_templates::live_model_route`
/// derives, so a mixed-protocol entry initializes with each model on
/// its own protocol. A submitted catalog-unknown model the entry
/// already carries without a route is rewritten with that per-model
/// route instead of reporting already-connected.
///
/// # Errors
///
/// Returns an error when the spec is invalid, when the existing entry
/// declares one route protocol for all its models and a submitted
/// model speaks another (the two kinds cannot merge without rewriting
/// the declared protocol), or when the existing block cannot be parsed
/// as a provider entry.
pub fn merge_provider(
    text: &str,
    spec: &ProviderSpec,
) -> Result<(String, ProviderMergeOutcome), String> {
    spec.validate()?;
    let provider = spec.provider.trim().to_string();
    if !provider_present(text, &provider) {
        let added_models: Vec<String> =
            spec.models.iter().map(|model| model.trim().to_string()).collect();
        let text = append_provider(text, spec)?;
        return Ok((text, ProviderMergeOutcome::Added { provider, added_models }));
    }
    let existing = parse_provider_block(text, &provider).map_err(|error| {
        format!("The existing {provider:?} entry cannot be merged into: {error}")
    })?;
    let existing_api = existing
        .api
        .as_deref()
        .map(str::trim)
        .filter(|api| !api.is_empty());
    if let Some(route_api) = existing_api {
        for model in &spec.models {
            let model = model.trim();
            if let Some((model_api, _)) =
                crate::provider_templates::live_model_route(&provider, model)
                && model_api != route_api
            {
                return Err(format!(
                    "The existing {provider:?} entry declares protocol {route_api:?} for every model it serves, but {model:?} speaks {model_api:?}; this form cannot merge the two kinds into one entry, so edit the existing entry in the raw editor instead"
                ));
            }
        }
    }
    let mut models: Vec<String> = Vec::new();
    for model in existing.models.iter().chain(spec.models.iter()) {
        let model = model.trim();
        if !model.is_empty() && !models.iter().any(|seen| seen == model) {
            models.push(model.to_string());
        }
    }
    let added_models: Vec<String> = spec
        .models
        .iter()
        .map(|model| model.trim().to_string())
        .filter(|model| !existing.models.iter().any(|seen| seen.trim() == model))
        .collect();
    let upgraded_models = if added_models.is_empty() {
        models_needing_route_upgrade(text, &provider, &spec.models)
    } else {
        Vec::new()
    };
    if added_models.is_empty() && upgraded_models.is_empty() {
        return Ok((text.to_string(), ProviderMergeOutcome::AlreadyConnected { provider }));
    }
    let existing_display = existing.display_name.trim();
    let existing_key = existing.api_key_env.trim();
    let merged = ProviderSpec {
        provider: provider.clone(),
        display_name: if existing_display.is_empty() {
            spec.display_name.trim().to_string()
        } else {
            existing.display_name.clone()
        },
        api: existing.api.clone(),
        base_url: existing.base_url.clone().or_else(|| spec.base_url.clone()),
        api_key_env: if existing_key.is_empty() {
            spec.api_key_env.trim().to_string()
        } else {
            existing.api_key_env.clone()
        },
        models,
    };
    let text = replace_provider(text, &provider, &merged)?;
    let added_models = added_models.into_iter().chain(upgraded_models).collect();
    Ok((text, ProviderMergeOutcome::Added { provider, added_models }))
}
/// Replace the patch block for `original` with `spec`, preserving every
/// surrounding line. Renaming onto a route the dict already has is
/// refused.
///
/// # Errors
///
/// Returns an error when the original route is absent, the spec is
/// invalid, or the new route id collides.
pub fn replace_provider(text: &str, original: &str, spec: &ProviderSpec) -> Result<String, String> {
    spec.validate()?;
    if !valid_provider(original) {
        return Err("The original provider id is invalid".to_string());
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        return Err(format!("The patch has no {PI_AI_ENTRY_ID:?} entry to edit"));
    };
    let Some(route) = route_range(&lines, range, original) else {
        return Err(format!("The patch has no provider {original:?} to edit"));
    };
    let renamed = spec.provider.trim();
    if renamed != original && provider_present(text, renamed) {
        return Err(duplicate_message(renamed));
    }
    let existing = ProviderSpec {
        api: route_api_of(text, original),
        ..ProviderSpec::default()
    };
    let effective = effective_spec(spec, Some(&existing))?;
    Ok(splice(text, route, &provider_lines(&effective)))
}

/// Remove provider `provider` from the patch, preserving surrounding
/// lines. Removing the last route collapses the mapping to
/// `providers: {}` so the entry stays schema-valid.
///
/// # Errors
///
/// Returns an error when the patch has no such provider.
pub fn remove_provider(text: &str, provider: &str) -> Result<String, String> {
    if !valid_provider(provider) {
        return Err("The provider id is invalid".to_string());
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        return Err(format!("The patch has no {PI_AI_ENTRY_ID:?} entry to remove from"));
    };
    let Some(route) = route_range(&lines, range, provider) else {
        return Err(format!("The patch has no provider {provider:?} to remove"));
    };
    let removed = splice(text, route, &[]);
    let remaining: Vec<&str> = removed.lines().collect();
    let Some(remaining_range) = pi_ai_range(&remaining) else {
        return Ok(removed);
    };
    let Some((at, inline)) = providers_line(&remaining, remaining_range) else {
        return Ok(removed);
    };
    if inline {
        return Ok(removed);
    }
    let end = providers_end(&remaining, remaining_range, at);
    let has_route = (at + 1..end).any(|index| route_key_of(remaining[index]).is_some());
    if has_route {
        return Ok(removed);
    }
    Ok(splice(&removed, (at, end), &["    providers: {}".to_string()]))
}

/// Parse the patch block for `provider` into a spec. Only the fields the
/// provider form edits are read; a hand-written block carrying more
/// (headers, retry policy) parses but a later replace rewrites it to
/// the form's fields, exactly like the connector edit form.
///
/// # Errors
///
/// Returns an error when the patch has no such provider, or the block
/// lacks fields a valid spec requires.
pub fn parse_provider_block(text: &str, provider: &str) -> Result<ProviderSpec, String> {
    if !valid_provider(provider) {
        return Err("The provider id is invalid".to_string());
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        return Err(format!("The patch has no {PI_AI_ENTRY_ID:?} entry to edit"));
    };
    let Some(route) = route_range(&lines, range, provider) else {
        return Err(format!("The patch has no provider {provider:?} to edit"));
    };
    let block = &lines[route.0..route.1];
    let field = |key: &str| -> Option<String> {
        block.iter().find_map(|line| {
            if indent_of(line) != 8 {
                return None;
            }
            let trimmed = line.trim_start();
            trimmed
                .strip_prefix(key)
                .and_then(|rest| rest.strip_prefix(':'))
                .and_then(scalar_value)
        })
    };
    let mut spec = ProviderSpec {
        provider: provider.to_string(),
        display_name: field("displayName").unwrap_or_default(),
        api: field("api").filter(|value| !value.is_empty()),
        base_url: field("baseURL").filter(|value| !value.is_empty()),
        api_key_env: field("apiKeyEnv").unwrap_or_default(),
        models: Vec::new(),
    };
    if let Some(at) = block
        .iter()
        .position(|line| indent_of(line) == 8 && line.trim() == "models:")
    {
        for line in &block[at + 1..] {
            if indent_of(line) <= 8 && !line.trim().is_empty() {
                break;
            }
            let trimmed = line.trim_start();
            let Some(rest) = trimmed.strip_prefix("- ") else {
                continue;
            };
            let rest = rest.trim();
            if let Some(value) = rest.strip_prefix("id:") {
                if let Some(model) = scalar_value(value.trim()) {
                    spec.models.push(model);
                }
            } else if let Some(model) = scalar_value(rest) {
                spec.models.push(model);
            }
        }
    }
    spec.validate()?;
    Ok(spec)
}

#[cfg(test)]
mod tests;
