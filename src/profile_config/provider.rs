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

/// The route protocol a written entry must carry so every model on it
/// resolves at initialize, or the refusal naming the model it cannot
/// serve. Derivation order: the spec's own protocol, the replaced
/// entry's protocol, the provider template's protocol, then the
/// protocol every catalog-described sibling agrees on. Sibling
/// derivation rescues a catalog-unknown model only when the entry
/// also carries an endpoint for it. `Ok(None)` keeps the catalog's
/// per-model protocols (the historical behaviour for providers Rune
/// holds no catalog facts for).
///
/// # Errors
///
/// Returns a refusal when a catalog-unknown model (for a provider
/// whose catalog Rune describes completely) has no derivable
/// protocol, or has one but the entry carries no endpoint.
pub fn resolve_route_api(
    spec: &ProviderSpec,
    existing: Option<&ProviderSpec>,
) -> Result<Option<String>, RouteApiRefusal> {
    let provider = spec.provider.trim();
    let refusal = |model: &str| RouteApiRefusal { provider: provider.to_string(), model: model.to_string() };
    let nonempty = |value: Option<&str>| {
        value.map(str::trim).filter(|value| !value.is_empty()).map(str::to_string)
    };
    let has_base = nonempty(spec.base_url.as_deref()).is_some();
    let mut sibling_api: Option<&'static str> = None;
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
                }
            }
            Some(_) => disagrees = true,
            None => {
                unaccounted = unaccounted.or(Some(model));
            }
        }
    }
    let template_api = crate::provider_templates::provider_templates()
        .iter()
        .find(|template| template.provider == provider)
        .and_then(|template| template.api.map(str::to_string));
    let candidate = nonempty(spec.api.as_deref())
        .or_else(|| existing.and_then(|entry| nonempty(entry.api.as_deref())))
        .or(template_api);
    if let Some(api) = candidate {
        // Proven only where Rune describes the whole catalog.
        if !has_base
            && crate::provider_templates::catalog_models_complete(provider)
            && let Some(model) = unaccounted
        {
            return Err(refusal(model));
        }
        return Ok(Some(api));
    }
    if let Some(model) = unaccounted {
        if !disagrees && let Some(api) = sibling_api {
            if has_base {
                return Ok(Some(api.to_string()));
            }
            return Err(refusal(model));
        }
        if crate::provider_templates::catalog_models_complete(provider) {
            return Err(refusal(model));
        }
    }
    Ok(None)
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
    for model in &spec.models {
        lines.push(format!("          - id: {}", json_string(model.trim())));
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
    match resolve_route_api(spec, existing) {
        Ok(Some(api)) => effective.api = Some(api),
        Ok(None) => {}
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
mod tests {
    use super::*;

    fn moonshot() -> ProviderSpec {
        ProviderSpec {
            provider: "moonshotai".to_owned(),
            display_name: "Moonshot AI".to_owned(),
            api: None,
            base_url: Some("https://api.moonshot.ai/v1".to_owned()),
            api_key_env: "MOONSHOT_API_KEY".to_owned(),
            models: vec!["kimi-k3".to_owned()],
        }
    }

    #[test]
    fn append_to_an_empty_patch_creates_the_pi_ai_override() {
        let out = append_provider("[]\n", &moonshot()).expect("append provider");
        assert!(out.contains("- id: llm-pi-ai\n"));
        assert!(out.contains("  config:\n    providers:\n"));
        assert!(out.contains("      moonshotai:\n"));
        assert!(out.contains("        displayName: \"Moonshot AI\"\n"));
        assert!(out.contains("        baseURL: \"https://api.moonshot.ai/v1\"\n"));
        assert!(out.contains("        apiKeyEnv: \"MOONSHOT_API_KEY\"\n"));
        assert!(out.contains("          - id: \"kimi-k3\"\n"));
        assert!(provider_present(&out, "moonshotai"));
    }

    #[test]
    fn append_into_inline_empty_providers_and_beside_a_route() {
        let inline = append_provider(
            "# header\n- id: llm-pi-ai\n  config:\n    providers: {}\n",
            &moonshot(),
        )
        .expect("append into inline dict");
        assert!(inline.starts_with("# header\n"));
        assert!(!inline.contains("providers: {}"));
        assert!(provider_present(&inline, "moonshotai"));

        let mut groq = moonshot();
        groq.provider = "groq".to_owned();
        groq.display_name = "Groq".to_owned();
        let both = append_provider(&inline, &groq).expect("append second");
        assert!(provider_present(&both, "moonshotai"));
        assert!(provider_present(&both, "groq"));
        assert!(
            both.find("moonshotai:").expect("first") < both.find("groq:").expect("second")
        );
    }

    #[test]
    fn append_refuses_a_duplicate_route_and_invalid_specs() {
        let text = append_provider("[]\n", &moonshot()).expect("append");
        let error = append_provider(&text, &moonshot()).expect_err("duplicate");
        assert!(error.contains("raw editor"));
        assert!(error.contains("moonshotai"));

        let bad = |spec: ProviderSpec| append_provider("[]\n", &spec).is_err();
        let mut spec = moonshot();
        spec.provider = "bad provider".to_owned();
        assert!(bad(spec), "space in id");
        let mut spec = moonshot();
        spec.provider = "-leading".to_owned();
        assert!(bad(spec), "leading dash");
        let mut spec = moonshot();
        spec.provider = String::new();
        assert!(bad(spec), "empty id");
        let mut spec = moonshot();
        spec.models.clear();
        assert!(bad(spec), "no models");
        let mut spec = moonshot();
        spec.models = vec!["kimi-k3".to_owned(), "kimi-k3".to_owned()];
        assert!(bad(spec), "duplicate model");
        let mut spec = moonshot();
        spec.base_url = Some("api.moonshot.ai/v1".to_owned());
        assert!(bad(spec), "scheme-less url");
        let mut spec = moonshot();
        spec.api = Some("carrier-pigeon".to_owned());
        assert!(bad(spec), "unknown protocol");
        let mut spec = moonshot();
        spec.api_key_env = "BAD KEY".to_owned();
        assert!(bad(spec), "bad credential ref");
        let mut spec = moonshot();
        spec.provider = "a".repeat(65);
        assert!(bad(spec), "overlong id");
    }

    #[test]
    fn replace_changes_fields_and_preserves_neighbours() {
        let before = "# header\n- id: first\n  name: '@x/first'\n";
        let after = "- id: last\n  name: '@x/last'\n";
        let mut groq = moonshot();
        groq.provider = "groq".to_owned();
        let with_groq =
            append_provider(&append_provider(before, &moonshot()).expect("append"), &groq)
                .expect("append groq");
        let text = format!("{with_groq}{after}");
        let mut edited = moonshot();
        edited.display_name = "Moonshot".to_owned();
        edited.base_url = None;
        edited.models = vec!["kimi-k3".to_owned(), "kimi-k2".to_owned()];
        let out = replace_provider(&text, "moonshotai", &edited).expect("replace");
        assert!(out.starts_with(before), "neighbour before preserved:\n{out}");
        assert!(out.ends_with(after), "neighbour after preserved:\n{out}");
        assert!(out.contains("displayName: \"Moonshot\""));
        assert_eq!(out.matches("baseURL:").count(), 1, "only the groq neighbour keeps one");
        assert!(out.contains("- id: \"kimi-k2\""));
        assert!(provider_present(&out, "groq"));
    }

    #[test]
    fn replace_refuses_rename_collision_and_missing_route() {
        let mut groq = moonshot();
        groq.provider = "groq".to_owned();
        let text =
            append_provider(&append_provider("[]\n", &moonshot()).expect("append"), &groq)
                .expect("append groq");
        let mut collide = moonshot();
        collide.provider = "groq".to_owned();
        assert!(replace_provider(&text, "moonshotai", &collide).is_err());
        assert!(replace_provider(&text, "missing", &moonshot()).is_err());
        assert!(replace_provider("[]\n", "moonshotai", &moonshot()).is_err());
    }

    #[test]
    fn remove_preserves_neighbours_and_collapses_the_last_route() {
        let before = "- id: first\n  name: '@x/first'\n";
        let after = "- id: last\n  name: '@x/last'\n";
        let text = append_provider(before, &moonshot()).expect("append");
        let text = format!("{text}{after}");
        let out = remove_provider(&text, "moonshotai").expect("remove");
        assert_eq!(
            out,
            "- id: first\n  name: '@x/first'\n- id: llm-pi-ai\n  config:\n    providers: {}\n- id: last\n  name: '@x/last'\n"
        );
        assert!(remove_provider(&out, "moonshotai").is_err());
    }

    #[test]
    fn remove_one_of_two_routes_keeps_the_other() {
        let mut groq = moonshot();
        groq.provider = "groq".to_owned();
        let text =
            append_provider(&append_provider("[]\n", &moonshot()).expect("append"), &groq)
                .expect("append groq");
        let out = remove_provider(&text, "moonshotai").expect("remove");
        assert!(!provider_present(&out, "moonshotai"));
        assert!(provider_present(&out, "groq"));
        assert!(!out.contains("providers: {}"));
    }

    #[test]
    fn parse_round_trips_an_appended_provider() {
        let mut spec = moonshot();
        spec.api = Some("openai-completions".to_owned());
        let text = append_provider("[]\n", &spec).expect("append");
        let parsed = parse_provider_block(&text, "moonshotai").expect("parse");
        assert_eq!(parsed, spec);
        assert!(parse_provider_block(&text, "groq").is_err());
    }

    #[test]
    fn parse_omits_absent_optional_fields() {
        let mut spec = moonshot();
        spec.display_name.clear();
        spec.base_url = None;
        spec.api_key_env.clear();
        let text = append_provider("[]\n", &spec).expect("append");
        let parsed = parse_provider_block(&text, "moonshotai").expect("parse");
        assert_eq!(parsed, spec);
    }

    #[test]
    fn removal_of_the_current_provider_is_refused() {
        assert!(removal_refused("moonshotai", "moonshotai"));
        assert!(!removal_refused("deepseek-official", "moonshotai"));
        assert!(!removal_refused("moonshotai", ""));
    }

    #[test]
    fn custom_route_carries_its_protocol() {
        let mut spec = moonshot();
        spec.provider = "my-gateway".to_owned();
        spec.api = Some("anthropic-messages".to_owned());
        let out = append_provider("[]\n", &spec).expect("append custom");
        assert!(out.contains("        api: \"anthropic-messages\"\n"));
        assert_eq!(
            parse_provider_block(&out, "my-gateway").expect("parse").api,
            spec.api
        );
    }
}
