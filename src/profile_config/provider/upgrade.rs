//! Detection of submitted models an existing provider entry carries
//! without a route they can resolve through, so a merge can rewrite
//! those entries with a per-model route instead of leaving them plain.

use super::super::entries::scalar_value;
use super::{indent_of, pi_ai_range, route_api_of, route_range};

/// Submitted models already on the entry as plain or `id`-only lines
/// with no per-model `api`, where
/// [`crate::provider_templates::live_model_route`] supplies a route and
/// no route `api` covers them. Catalog models resolve from the catalog
/// and never need this upgrade; a model already carrying a per-model
/// `api` is likewise left alone.
pub(super) fn models_needing_route_upgrade(
    text: &str,
    provider: &str,
    submitted: &[String],
) -> Vec<String> {
    if route_api_of(text, provider).is_some() {
        return Vec::new();
    }
    let needs_upgrade = |model: &str, has_api: bool| {
        !has_api
            && submitted.iter().any(|seen| seen.trim() == model)
            && crate::provider_templates::catalog_model_api(provider, model).is_none()
            && crate::provider_templates::live_model_route(provider, model).is_some()
    };
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        return Vec::new();
    };
    let Some(route) = route_range(&lines, range, provider) else {
        return Vec::new();
    };
    let block = &lines[route.0..route.1];
    let Some(at) = block
        .iter()
        .position(|line| indent_of(line) == 8 && line.trim() == "models:")
    else {
        return Vec::new();
    };
    let mut upgraded: Vec<String> = Vec::new();
    let mut current: Option<(String, bool)> = None;
    for line in &block[at + 1..] {
        if indent_of(line) <= 8 && !line.trim().is_empty() {
            break;
        }
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("- ") {
            if let Some((model, has_api)) = current.take()
                && needs_upgrade(&model, has_api)
            {
                upgraded.push(model);
            }
            let rest = rest.trim();
            let model = rest
                .strip_prefix("id:")
                .and_then(|value| scalar_value(value.trim()))
                .or_else(|| scalar_value(rest));
            current = model.map(|model| (model, false));
        } else if trimmed.starts_with("api:")
            && let Some((_, has_api)) = &mut current
        {
            *has_api = true;
        }
    }
    if let Some((model, has_api)) = current
        && needs_upgrade(&model, has_api)
    {
        upgraded.push(model);
    }
    upgraded
}
