use super::entries::{duplicate_message, scalar_value, valid_env_key, validate_label};

mod upgrade;
mod yaml;

pub use self::yaml::provider_present;
pub(super) use self::yaml::{
    indent_of, insert_route, pi_ai_range, provider_lines, providers_end, providers_line,
    route_api_of, route_key_of, route_range, splice,
};

use upgrade::models_needing_route_upgrade;

const PI_AI_ENTRY_ID: &str = "llm-pi-ai";
const MAX_PROVIDER_CHARS: usize = 64;
const MAX_DISPLAY_CHARS: usize = 120;

pub const SUPPORTED_APIS: [&str; 4] = [
    "openai-completions",
    "openai-responses",
    "anthropic-messages",
    "google-generative-ai",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderSpec {
    pub provider: String,
    pub display_name: String,
    pub api: Option<String>,
    pub base_url: Option<String>,
    pub api_key_env: String,
    pub models: Vec<String>,
}

impl ProviderSpec {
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

pub fn removal_refused(current_provider: &str, target: &str) -> bool {
    !target.is_empty() && current_provider == target
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteApiRefusal {
    pub provider: String,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteResolution {
    pub api: Option<String>,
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
        value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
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
    let template_evidence = template
        .and_then(|template| template.model)
        .and_then(|model| {
            let api = crate::provider_templates::catalog_model_api(provider, model)?;
            SUPPORTED_APIS.contains(&api).then_some((
                api,
                crate::provider_templates::catalog_model_base_url(provider, model),
            ))
        });
    let evidence = if disagrees {
        None
    } else {
        sibling_api
            .map(|api| (api, sibling_base))
            .or(template_evidence)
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
        return Ok(RouteResolution {
            api: Some(api),
            base_url: fill_base,
        });
    }
    if let Some(model) = unaccounted {
        if let Some((api, base)) = evidence {
            let fill_base = if spec_base.is_none() {
                base.map(str::to_string)
            } else {
                None
            };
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
    Ok(RouteResolution {
        api: None,
        base_url: None,
    })
}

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

pub fn append_provider(text: &str, spec: &ProviderSpec) -> Result<String, String> {
    spec.validate()?;
    if provider_present(text, spec.provider.trim()) {
        return Err(duplicate_message(spec.provider.trim()));
    }
    let effective = effective_spec(spec, None)?;
    Ok(insert_route(text, provider_lines(&effective)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderMergeOutcome {
    Added {
        provider: String,
        added_models: Vec<String>,
    },
    AlreadyConnected {
        provider: String,
    },
}

pub fn merge_provider(
    text: &str,
    spec: &ProviderSpec,
) -> Result<(String, ProviderMergeOutcome), String> {
    spec.validate()?;
    let provider = spec.provider.trim().to_string();
    if !provider_present(text, &provider) {
        let added_models: Vec<String> = spec
            .models
            .iter()
            .map(|model| model.trim().to_string())
            .collect();
        let text = append_provider(text, spec)?;
        return Ok((
            text,
            ProviderMergeOutcome::Added {
                provider,
                added_models,
            },
        ));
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
        return Ok((
            text.to_string(),
            ProviderMergeOutcome::AlreadyConnected { provider },
        ));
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
    Ok((
        text,
        ProviderMergeOutcome::Added {
            provider,
            added_models,
        },
    ))
}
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

pub fn remove_provider(text: &str, provider: &str) -> Result<String, String> {
    if !valid_provider(provider) {
        return Err("The provider id is invalid".to_string());
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        return Err(format!(
            "The patch has no {PI_AI_ENTRY_ID:?} entry to remove from"
        ));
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
    Ok(splice(
        &removed,
        (at, end),
        &["    providers: {}".to_string()],
    ))
}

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
