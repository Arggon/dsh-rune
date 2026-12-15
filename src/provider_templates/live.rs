//! Live OpenCode Go model listing helpers: the listing endpoint, the
//! per-model route derivation for catalog-unknown Go models, the
//! catalog/live merge, and the merge-instead-of-refuse submit rule.
//! Kept apart from the template and catalog tables it reads.

use super::{
    ProviderTemplate, already_configured, catalog_model_api, catalog_model_base_url,
    is_catalog_template,
};
use crate::dsh_state::ProviderRoute;

/// OpenAI-compatible endpoint the live OpenCode Go model listing answers
/// on, and the endpoint catalog-unknown Go models are served from. The
/// listing endpoint is the same shape the shipped Go route speaks; a
/// bearer credential alone lists the workspace models.
pub const GO_LIVE_BASE_URL: &str = "https://opencode.ai/inference/go/openai/v1";
/// Full URL of the live OpenCode Go model listing.
pub const GO_LIVE_MODELS_URL: &str = "https://opencode.ai/inference/go/openai/v1/models";

/// The wire protocol and endpoint one model resolves to when the
/// written entry must name them: the installed catalog fact when the
/// catalog describes the model, else the live-listing derivation for
/// opencode-go (the OpenAI-compatible Go endpoint above, proven live
/// for muse-ember-1.1-free). None when no source derives a route, so a
/// caller refuses the model inline instead of writing an entry
/// llm-pi-ai would refuse at initialize. (The derivation was proven live
/// for muse-ember-1.1-free before the pi-ai 1.10 catalog described it;
/// catalog-unknown ids now exercise it in tests.)
pub fn live_model_route(provider: &str, model: &str) -> Option<(&'static str, &'static str)> {
    if let Some(api) = catalog_model_api(provider, model) {
        return catalog_model_base_url(provider, model).map(|base| (api, base));
    }
    if provider == "opencode-go" {
        return Some(("openai-completions", GO_LIVE_BASE_URL));
    }
    None
}

/// Whether a template's model list is also refreshed from a live
/// listing endpoint: the catalog Go template today.
pub fn has_live_model_list(template: &ProviderTemplate) -> bool {
    is_catalog_template(template) && template.provider == "opencode-go"
}

/// Union of the currently offered model ids and a live listing, in
/// offered order first and then live-only ids in listing order. Blank
/// and duplicate ids are dropped, so the checklist never lists one id
/// twice and a live-only model (one the installed catalog has not
/// caught up with) joins the catalog ids instead of replacing them.
pub fn merge_live_model_ids(current: &[String], live: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in current.iter().chain(live.iter()) {
        let id = id.trim();
        if !id.is_empty() && !out.iter().any(|seen| seen == id) {
            out.push(id.to_string());
        }
    }
    out
}

/// Whether submitting a template must refuse because its route is
/// already configured. Catalog templates merge into the existing entry
/// instead (see profile_config merge), so only a hand-declared route
/// refuses on an existing route id.
pub fn submit_refused_as_configured(routes: &[ProviderRoute], template: &ProviderTemplate) -> bool {
    already_configured(routes, template) && !is_catalog_template(template)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider_templates::route;
    use crate::provider_templates::{catalog_model_ids, template_by_id};

    #[test]
    fn live_model_route_prefers_the_catalog_then_derives_the_go_endpoint() {
        assert_eq!(
            live_model_route("opencode-go", "claude-haiku-5-5"),
            Some((
                "anthropic-messages",
                "https://opencode.ai/inference/go/anthropic"
            ))
        );
        assert_eq!(
            live_model_route("opencode-go", "jev-1.14"),
            Some((
                "typesafe-system-one",
                "https://opencode.ai/inference/go/systemone/v1"
            ))
        );
        assert_eq!(
            live_model_route("opencode-go", "muse-ember-1.1-free"),
            Some((
                "openai-responses",
                "https://opencode.ai/inference/go/openai/v1"
            ))
        );
        assert_eq!(
            live_model_route("opencode-go", "some-model-with-no-catalog-entry"),
            Some((
                "openai-completions",
                "https://opencode.ai/inference/go/openai/v1"
            ))
        );
        assert_eq!(live_model_route("moonshotai", "kimi-new"), None);
    }

    #[test]
    fn live_listing_merges_into_the_catalog_without_duplicates() {
        let current = catalog_model_ids("opencode-go")
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>();
        let live = vec![
            "deepseek-v4.1-flash".to_string(),
            "some-model-with-no-catalog-entry".to_string(),
            "some-model-with-no-catalog-entry".to_string(),
        ];
        let merged = merge_live_model_ids(&current, &live);
        assert_eq!(merged.len(), current.len() + 1);
        assert!(merged.contains(&"some-model-with-no-catalog-entry".to_string()));
        assert_eq!(merged[..current.len()], current[..]);
        assert_eq!(
            merged.last().map(String::as_str),
            Some("some-model-with-no-catalog-entry")
        );
    }

    #[test]
    fn go_submit_merges_where_a_hand_declared_route_refuses() {
        let routes = vec![route("opencode-go"), route("moonshotai")];
        assert!(already_configured(
            &routes,
            template_by_id("opencode-go").expect("go template")
        ));
        assert!(!submit_refused_as_configured(
            &routes,
            template_by_id("opencode-go").expect("go template")
        ));
        assert!(submit_refused_as_configured(
            &routes,
            template_by_id("moonshotai").expect("moonshot template")
        ));
    }
}
