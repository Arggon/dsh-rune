//! Add-provider templates for the integrations dialog.
//!
//! Every catalog template names a provider the installed pi-ai catalog
//! already describes (`packages/llm/llm-pi-ai/src/provider-data.generated.ts`,
//! generated from `@earendil-works/pi-ai/providers/all`): the catalog
//! supplies its endpoint, protocol, and full model list, so the patch
//! entry only needs a credential reference and the models the user
//! starts from. Templates whose authentication the profile shape
//! cannot express are deliberately absent; see the module note in
//! [`provider_templates`].

use crate::dsh_state::ProviderRoute;
use crate::profile_config::ProviderSpec;

/// Which integrations section a template lists under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateSection {
    /// Widely used catalog providers.
    Popular,
    /// Further catalog providers.
    Services,
    /// A hand-declared route (protocol, endpoint, and models spelled out).
    Custom,
}

/// One add-provider template: prefill facts for the form, derived only
/// from repertoire the pi-ai adapter already serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderTemplate {
    /// Stable template id the UI keys selection on.
    pub id: &'static str,
    /// Section the template lists under.
    pub section: TemplateSection,
    /// Prefilled route id (the `providers` dict key).
    pub provider: &'static str,
    /// Prefilled display name.
    pub display_name: &'static str,
    /// Prefilled endpoint, when the catalog records a fixed one.
    pub base_url: Option<&'static str>,
    /// Prefilled wire protocol; always `None` for catalog templates,
    /// which keep their catalog protocol.
    pub api: Option<&'static str>,
    /// Prefilled credential reference name.
    pub api_key_env: &'static str,
    /// Prefilled initial model id, when a shipped fixture evidences one.
    pub model: Option<&'static str>,
    /// Whether the route id is hand-declared rather than catalog-backed.
    pub custom: bool,
}

/// The templates the integrations dialog offers, in display order.
///
/// Deliberately unlisted, with the wall for each:
/// - `deepseek` (pi-ai): repertoire-valid, but it duplicates the shipped
///   `deepseek-official` route (same upstream, same `DEEPSEEK_API_KEY`)
///   that the base profile already mounts; listing it would put two
///   DeepSeek routes in the picker for one account.
/// - `azure`, `amazon-bedrock`, `google-vertex`, `cloudflare-*`:
///   need provider environment beyond one credential reference (resource
///   name, region, account id); the adapter's own protocol table notes
///   this configuration shape cannot express them.
/// - `github-copilot`, `openai-codex`: OAuth sign-in, no api-key
///   reference to write.
/// - `deepseek-official`, `deepseek-account`: shipped base entries, not
///   addable routes; they already appear under Connected.
pub fn provider_templates() -> &'static [ProviderTemplate] {
    static TEMPLATES: &[ProviderTemplate] = &[
        ProviderTemplate {
            id: "openai",
            section: TemplateSection::Popular,
            provider: "openai",
            display_name: "OpenAI",
            base_url: Some("https://api.openai.com/v1"),
            api: None,
            api_key_env: "OPENAI_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "anthropic",
            section: TemplateSection::Popular,
            provider: "anthropic",
            display_name: "Anthropic",
            base_url: Some("https://api.anthropic.com"),
            api: None,
            api_key_env: "ANTHROPIC_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "google",
            section: TemplateSection::Popular,
            provider: "google",
            display_name: "Google Gemini",
            base_url: Some("https://generativelanguage.googleapis.com/v1beta"),
            api: None,
            api_key_env: "GEMINI_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "moonshotai",
            section: TemplateSection::Popular,
            provider: "moonshotai",
            display_name: "Moonshot AI",
            base_url: Some("https://api.moonshot.ai/v1"),
            api: None,
            api_key_env: "MOONSHOT_API_KEY",
            // Evidenced by apps/cli pi-ai fixtures, which route kimi-k3
            // through the moonshotai catalog provider.
            model: Some("kimi-k3"),
            custom: false,
        },
        ProviderTemplate {
            id: "openrouter",
            section: TemplateSection::Popular,
            provider: "openrouter",
            display_name: "OpenRouter",
            base_url: Some("https://openrouter.ai/api/v1"),
            api: None,
            api_key_env: "OPENROUTER_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "opencode-go",
            section: TemplateSection::Popular,
            provider: "opencode-go",
            display_name: "OpenCode Go",
            // Catalog route: pi-ai serves each model's own protocol and
            // endpoint (inference/go/...), so no route endpoint is written.
            // The shipped Go entry and the live-verified Go route name
            // this reference, not the Zen reference the pi-ai auth probe
            // records for the catalog provider.
            base_url: None,
            api: None,
            api_key_env: "OPENCODE_GO_API_KEY",
            // Evidenced by the opencode-go models the rune profile
            // fixtures route (deepseek-v4.1-flash).
            model: Some("deepseek-v4.1-flash"),
            custom: false,
        },
        ProviderTemplate {
            id: "opencode-zen",
            section: TemplateSection::Popular,
            provider: "opencode-zen",
            display_name: "OpenCode Zen",
            // The route id is not the pi-ai catalog key (opencode), so
            // the route declares its openai-completions endpoint itself.
            base_url: Some("https://opencode.ai/inference/openai/v1"),
            api: Some("openai-completions"),
            api_key_env: "OPENCODE_API_KEY",
            model: Some("deepseek-v4.1-flash"),
            custom: false,
        },
        ProviderTemplate {
            id: "opencode-zen-proxy",
            section: TemplateSection::Popular,
            provider: "opencode-zen-proxy",
            display_name: "OpenCode Zen (proxy)",
            // Loopback llm-zen-proxy endpoint; like opencode-zen, the
            // route id is not a pi-ai catalog key, so the route declares
            // its openai-completions endpoint itself.
            base_url: Some("http://127.0.0.1:8787/v1"),
            api: Some("openai-completions"),
            api_key_env: "OPENCODE_API_KEY",
            model: Some("muse-ember-1.1-free"),
            custom: false,
        },
        ProviderTemplate {
            id: "groq",
            section: TemplateSection::Services,
            provider: "groq",
            display_name: "Groq",
            base_url: Some("https://api.groq.com/openai/v1"),
            api: None,
            api_key_env: "GROQ_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "mistral",
            section: TemplateSection::Services,
            provider: "mistral",
            display_name: "Mistral AI",
            base_url: Some("https://api.mistral.ai"),
            api: None,
            api_key_env: "MISTRAL_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "together",
            section: TemplateSection::Services,
            provider: "together",
            display_name: "Together AI",
            base_url: Some("https://api.together.ai/v1"),
            api: None,
            api_key_env: "TOGETHER_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "xai",
            section: TemplateSection::Services,
            provider: "xai",
            display_name: "xAI",
            base_url: Some("https://api.x.ai/v1"),
            api: None,
            api_key_env: "XAI_API_KEY",
            model: None,
            custom: false,
        },
        ProviderTemplate {
            id: "custom",
            section: TemplateSection::Custom,
            provider: "",
            display_name: "",
            base_url: None,
            api: Some("openai-completions"),
            api_key_env: "",
            model: None,
            custom: true,
        },
    ];
    TEMPLATES
}

/// The template with `id`, when listed.
pub fn template_by_id(id: &str) -> Option<&'static ProviderTemplate> {
    provider_templates().iter().find(|template| template.id == id)
}

/// Whether a template matches the integrations search text: a
/// case-insensitive substring of its display name, template id, or
/// route id. An empty query matches every template.
pub fn template_matches(template: &ProviderTemplate, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || template.display_name.to_lowercase().contains(&needle)
        || template.id.contains(&needle)
        || template.provider.to_lowercase().contains(&needle)
}

/// The conventional credential reference for a provider route, matching
/// the web Models page derivation: the route upper-cased with every
/// non-alphanumeric run collapsed to one underscore, suffixed
/// `_API_KEY` (for example `minimax-cn` -> `MINIMAX_CN_API_KEY`).
/// Catalog templates instead prefill the env name the catalog records
/// for the provider, which need not be the derived one.
pub fn derive_key_ref(provider: &str) -> String {
    let mut out = String::with_capacity(provider.len() + 8);
    let mut last_underscore = false;
    for ch in provider.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
            last_underscore = false;
        } else if !out.is_empty() && !last_underscore {
            out.push('_');
            last_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    format!("{out}_API_KEY")
}

/// Whether `routes` already configures the template's route id.
pub fn already_configured(routes: &[ProviderRoute], template: &ProviderTemplate) -> bool {
    !template.provider.is_empty()
        && routes
            .iter()
            .any(|route| route.provider == template.provider)
}

/// The spec a filled form submits: the template facts with the form's
/// route id, display name, endpoint, credential reference, protocol,
/// and model ids. Catalog templates keep `api: None` unless the form
/// carries one; the custom template requires its protocol.
pub fn template_spec(
    template: &ProviderTemplate,
    provider: &str,
    display_name: &str,
    base_url: Option<&str>,
    api: Option<&str>,
    api_key_env: &str,
    models: &[String],
) -> ProviderSpec {
    ProviderSpec {
        provider: provider.trim().to_string(),
        display_name: display_name.trim().to_string(),
        api: api
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .or_else(|| template.api.map(str::to_string)),
        base_url: base_url
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        api_key_env: api_key_env.trim().to_string(),
        models: models.iter().map(|model| model.trim().to_string()).collect(),
    }
}

/// The wire protocol the installed pi-ai catalog records for one
/// `opencode-go` model, or `None` when the catalog does not describe
/// the model (or the provider is not `opencode-go`).
///
/// `opencode-go` is the one catalog route whose models span several
/// wire protocols, so llm-pi-ai can derive no route protocol for it:
/// a model the catalog has not caught up with needs the route to name
/// one. These facts are the installed catalog's per-model protocols
/// for that provider (`opencode-go.json` in the installed pi-ai
/// catalog), held here so the provider form can derive the route
/// protocol from sibling models already on the entry instead of
/// writing a model no protocol resolves to.
pub fn catalog_model_api(provider: &str, model: &str) -> Option<&'static str> {
    if provider != "opencode-go" {
        return None;
    }
    Some(match model {
        "beam-contributor" | "deepseek-v4-pro" | "deepseek-v4.1-flash" | "glm-5.3"
        | "glm-5.3-flash" | "glm-5.4" | "hy3" | "hy4" | "hy4-flash" | "hy4-preview"
        | "iceman-contributor-free" | "kimi-k3" | "kimi-k3.1-pro" | "longcat-2.5"
        | "mimo-v2.6-flash" | "mimo-v2.6-pro" | "minimax-m3.1-flash" | "step-5" => {
            "openai-completions"
        }
        "claude-haiku-5-5" | "minimax-m3" | "qwen3.7-plus" | "qwen3.8-flash"
        | "qwen3.8-max" | "qwen4-max" => "anthropic-messages",
        "gpt-5.6-luna" | "gpt-6-luna" | "grok-4.7" | "muse-spark-1.2-contributor"
        | "muse-spark-1.3-contributor" => "openai-responses",
        "gemini-4-argon" => "google-generative-ai",
        "gemini-decision-1" | "gpt-6-luna-decision" | "jev-1.14" => "typesafe-system-one",
        _ => return None,
    })
}

/// Whether [`catalog_model_api`] describes every catalog model of
/// `provider`, so a model with no fact is one the installed catalog
/// does not describe. Only `opencode-go` carries a complete table.
pub fn catalog_models_complete(provider: &str) -> bool {
    provider == "opencode-go"
}

/// Every model id the installed pi-ai catalog describes for `provider`
/// (`opencode-go.json`), in name order. Empty for providers Rune holds
/// no complete catalog table for.
pub fn catalog_model_ids(provider: &str) -> &'static [&'static str] {
    if provider != "opencode-go" {
        return &[];
    }
    &[
        "beam-contributor", "claude-haiku-5-5", "deepseek-v4-pro", "deepseek-v4.1-flash",
        "gemini-4-argon", "gemini-decision-1", "glm-5.3", "glm-5.3-flash", "glm-5.4",
        "gpt-5.6-luna", "gpt-6-luna", "gpt-6-luna-decision", "grok-4.7", "hy3", "hy4",
        "hy4-flash", "hy4-preview", "iceman-contributor-free", "jev-1.14", "kimi-k3",
        "kimi-k3.1-pro", "longcat-2.5", "mimo-v2.6-flash", "mimo-v2.6-pro", "minimax-m3",
        "minimax-m3.1-flash", "muse-spark-1.2-contributor", "muse-spark-1.3-contributor",
        "qwen3.7-plus", "qwen3.8-flash", "qwen3.8-max", "qwen4-max", "step-5",
    ]
}

/// The catalog endpoint for one `opencode-go` model, or `None` when the catalog does not describe it.
pub fn catalog_model_base_url(provider: &str, model: &str) -> Option<&'static str> {
    Some(match catalog_model_api(provider, model)? {
        "anthropic-messages" => "https://opencode.ai/inference/go/anthropic",
        "google-generative-ai" => "https://opencode.ai/inference/go/google/v1beta",
        "typesafe-system-one" => "https://opencode.ai/inference/go/systemone/v1",
        _ => "https://opencode.ai/inference/go/openai/v1",
    })
}

/// Whether `template` adds a catalog-listed route; only `opencode-go` qualifies today.
pub fn is_catalog_template(template: &ProviderTemplate) -> bool {
    !template.custom && !catalog_model_ids(template.provider).is_empty()
}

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
/// llm-pi-ai would refuse at initialize.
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
    use crate::profile_config::{
        append_provider, parse_provider_block, replace_provider, resolve_route,
    };

    fn route(provider: &str) -> ProviderRoute {
        ProviderRoute {
            provider: provider.to_string(),
            label: provider.to_string(),
            models: vec!["m".to_string()],
            model_efforts: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn every_template_builds_a_valid_patch_entry() {
        for template in provider_templates() {
            let provider = if template.custom {
                "my-gateway"
            } else {
                template.provider
            };
            let derived;
            let key_ref = if template.api_key_env.is_empty() {
                derived = derive_key_ref(provider);
                derived.as_str()
            } else {
                template.api_key_env
            };
            let spec = template_spec(
                template,
                provider,
                template.display_name,
                template.base_url,
                template.api,
                key_ref,
                &[template.model.unwrap_or("some-model").to_string()],
            );
            spec.validate()
                .unwrap_or_else(|error| panic!("template {} invalid: {error}", template.id));
            let patch = append_provider("[]\n", &spec)
                .unwrap_or_else(|error| panic!("template {} append: {error}", template.id));
            assert!(crate::profile_config::provider_present(&patch, provider));
        }
    }

    #[test]
    fn catalog_templates_name_no_protocol_and_custom_does() {
        for template in provider_templates() {
            // opencode-zen and opencode-zen-proxy declare a protocol
            // because their route ids are not pi-ai catalog keys; a
            // route pi-ai does not ship must name one (llm-pi-ai
            // config). Catalog routes keep None.
            if template.custom || template.id == "opencode-zen" || template.id == "opencode-zen-proxy" {
                assert!(template.api.is_some(), "{}", template.id);
            } else {
                assert!(template.api.is_none(), "{}", template.id);
            }
            if !template.custom {
                assert!(!template.provider.is_empty(), "{}", template.id);
                assert!(!template.api_key_env.is_empty(), "{}", template.id);
            }
        }
    }

    #[test]
    fn search_matches_name_id_and_route_case_insensitively() {
        let moonshot = template_by_id("moonshotai").expect("template");
        assert!(template_matches(moonshot, ""));
        assert!(template_matches(moonshot, "MOON"));
        assert!(template_matches(moonshot, "moonshot ai"));
        assert!(!template_matches(moonshot, "groq"));
        let custom = template_by_id("custom").expect("custom");
        assert!(template_matches(custom, "custom"));
    }

    #[test]
    fn derive_key_ref_matches_the_web_page_rule() {
        assert_eq!(derive_key_ref("moonshotai"), "MOONSHOTAI_API_KEY");
        assert_eq!(derive_key_ref("minimax-cn"), "MINIMAX_CN_API_KEY");
        assert_eq!(derive_key_ref("google"), "GOOGLE_API_KEY");
    }

    #[test]
    fn already_configured_reads_the_route_list() {
        let routes = vec![route("deepseek-official"), route("moonshotai")];
        assert!(already_configured(&routes, template_by_id("moonshotai").unwrap()));
        assert!(!already_configured(&routes, template_by_id("groq").unwrap()));
        assert!(!already_configured(&routes, template_by_id("custom").unwrap()));
    }

    #[test]
    fn freshly_added_provider_flows_into_picker_rows() {
        use std::collections::BTreeSet;
        let template = template_by_id("moonshotai").expect("template");
        let spec = template_spec(
            template,
            template.provider,
            template.display_name,
            template.base_url,
            template.api,
            template.api_key_env,
            &["kimi-k3".to_string(), "kimi-k2".to_string()],
        );
        let patch = append_provider("[]\n", &spec).expect("append provider");
        let parsed = crate::profile_config::parse_provider_block(&patch, "moonshotai")
            .expect("parse added provider");
        let routes = vec![
            route("deepseek-official"),
            ProviderRoute {
                provider: parsed.provider.clone(),
                label: parsed.display_name.clone(),
                models: parsed.models.clone(),
                model_efforts: std::collections::BTreeMap::new(),
            },
        ];
        let favorites = BTreeSet::from([crate::model_picker::model_key("moonshotai", "kimi-k2")]);
        let hidden = BTreeSet::from([crate::model_picker::model_key("moonshotai", "kimi-k3")]);
        let rows = crate::model_picker::display_rows(&routes, &favorites, &[], &hidden, "");
        assert!(
            rows.iter().any(|row| row.entry.provider == "moonshotai" && row.entry.model == "kimi-k2"),
            "added provider model is listed (favorite and provider sections)"
        );
        assert!(
            rows.iter().all(|row| row.entry.model != "kimi-k3"),
            "hidden model of the added provider stays excluded everywhere"
        );
        assert!(
            rows.iter().any(|row| row.entry.provider == "deepseek-official"),
            "existing routes are untouched"
        );
    }
    #[test]
    fn opencode_templates_round_trip_through_the_patch() {
        let cases = [
            ("opencode-go", None, None, "deepseek-v4.1-flash", "OPENCODE_GO_API_KEY"),
            (
                "opencode-zen",
                Some("openai-completions"),
                Some("https://opencode.ai/inference/openai/v1"),
                "deepseek-v4.1-flash",
                "OPENCODE_API_KEY",
            ),
            (
                "opencode-zen-proxy",
                Some("openai-completions"),
                Some("http://127.0.0.1:8787/v1"),
                "muse-ember-1.1-free",
                "OPENCODE_API_KEY",
            ),
        ];
        for (id, api, base_url, model, key_ref) in cases {
            let template = template_by_id(id).unwrap_or_else(|| panic!("template {id}"));
            assert_eq!(template.provider, id);
            let spec = template_spec(
                template,
                template.provider,
                template.display_name,
                template.base_url,
                template.api,
                template.api_key_env,
                &[template.model.expect("model hint").to_string()],
            );
            spec.validate().expect("template spec validates");
            let patch = append_provider("[]\n", &spec).expect("append provider");
            assert!(crate::profile_config::provider_present(&patch, id));
            let parsed = crate::profile_config::parse_provider_block(&patch, id)
                .unwrap_or_else(|error| panic!("parse {id}: {error}"));
            assert_eq!(parsed.provider, id);
            assert_eq!(parsed.display_name, template.display_name);
            assert_eq!(parsed.api.as_deref(), api);
            assert_eq!(parsed.base_url.as_deref(), base_url);
            assert_eq!(parsed.api_key_env, key_ref);
            assert_eq!(parsed.models, [model]);
            assert!(append_provider(&patch, &spec).is_err(), "{id} duplicate");
        }
    }

    #[test]
    fn opencode_go_catalog_facts_cover_the_shipped_siblings() {
        for model in ["deepseek-v4.1-flash", "hy4-flash", "beam-contributor"] {
            assert_eq!(catalog_model_api("opencode-go", model), Some("openai-completions"), "{model}");
        }
        assert_eq!(catalog_model_api("opencode-go", "claude-haiku-5-5"), Some("anthropic-messages"));
        assert_eq!(catalog_model_api("opencode-go", "muse-ember-1.1-free"), None);
        assert_eq!(catalog_model_api("moonshotai", "kimi-k3"), None);
        assert!(catalog_models_complete("opencode-go"));
        assert!(!catalog_models_complete("moonshotai"));
    }
    #[test]
    fn catalog_ids_carry_a_protocol_and_an_endpoint() {
        let ids = catalog_model_ids("opencode-go");
        assert_eq!(ids.len(), 33);
        let mut sorted = ids.to_vec();
        sorted.sort_unstable();
        assert_eq!(ids, sorted.as_slice(), "ids are listed in name order");
        for model in ids {
            assert!(catalog_model_api("opencode-go", model).is_some(), "{model} api");
            assert!(catalog_model_base_url("opencode-go", model).is_some(), "{model} base");
        }
        assert_eq!(
            catalog_model_base_url("opencode-go", "deepseek-v4.1-flash"),
            Some("https://opencode.ai/inference/go/openai/v1")
        );
        assert_eq!(
            catalog_model_base_url("opencode-go", "claude-haiku-5-5"),
            Some("https://opencode.ai/inference/go/anthropic")
        );
        assert_eq!(catalog_model_base_url("opencode-go", "muse-ember-1.1-free"), None);
        assert!(catalog_model_ids("moonshotai").is_empty());
        assert!(is_catalog_template(template_by_id("opencode-go").expect("template")));
        assert!(!is_catalog_template(template_by_id("moonshotai").expect("template")));
        assert!(!is_catalog_template(template_by_id("custom").expect("template")));
    }

    fn opencode_go(models: &[&str], base_url: Option<&str>) -> ProviderSpec {
        ProviderSpec {
            provider: "opencode-go".to_owned(),
            display_name: "OpenCode Go".to_owned(),
            api: None,
            base_url: base_url.map(str::to_string),
            api_key_env: "OPENCODE_GO_API_KEY".to_owned(),
            models: models.iter().map(|model| model.to_string()).collect(),
        }
    }

    #[test]
    fn catalog_models_keep_catalog_protocols_without_derivation() {
        let spec = opencode_go(&["deepseek-v4.1-flash"], None);
        let text = append_provider("[]\n", &spec).expect("append catalog model");
        assert!(!text.contains("api:"), "no route protocol is written:\n{text}");
                let resolution = resolve_route(&spec, None).expect("catalog model resolves");
        assert_eq!(resolution.api, None);
        assert_eq!(resolution.base_url, None);
    }

    #[test]
    fn added_go_model_writes_a_per_model_route() {
        let shipped = opencode_go(
            &["deepseek-v4.1-flash", "hy4-flash"],
            Some("https://opencode.ai/zen/go/v1"),
        );
        let text = append_provider("[]\n", &shipped).expect("append shipped entry");
        assert!(!text.contains("api:"), "shipped entry carries no route protocol");
        let mut edited = shipped.clone();
        edited.models.push("muse-ember-1.1-free".to_owned());
        let out = replace_provider(&text, "opencode-go", &edited).expect("replace writes per-model route");
        assert!(!out.contains("\n        api:"), "no route protocol is written:\n{out}");
        assert!(
            out.contains("            api: \"openai-completions\"\n"),
            "per-model protocol beside the catalog siblings:\n{out}"
        );
        assert!(
            out.contains("            baseURL: \"https://opencode.ai/inference/go/openai/v1\"\n"),
            "{out}"
        );
        let parsed = parse_provider_block(&out, "opencode-go").expect("parse back");
        assert_eq!(parsed.api, None);
        assert_eq!(parsed.models.len(), 3);
        assert_eq!(parsed.base_url.as_deref(), Some("https://opencode.ai/zen/go/v1"));
    }

    #[test]
    fn mixed_siblings_write_the_unaccounted_model_per_model() {
        let shipped = opencode_go(
            &["deepseek-v4.1-flash", "claude-haiku-5-5"],
            Some("https://opencode.ai/zen/go/v1"),
        );
        let text = append_provider("[]\n", &shipped).expect("append shipped entry");
        let mut edited = shipped.clone();
        edited.models.push("muse-ember-1.1-free".to_owned());
        let resolution = resolve_route(&edited, Some(&shipped)).expect("mixed entry resolves per model");
        assert_eq!(resolution.api, None, "no single route protocol fits every model");
        let out = replace_provider(&text, "opencode-go", &edited).expect("replace writes per-model route");
        assert!(
            out.contains("            api: \"openai-completions\"\n"),
            "the catalog-unknown model names its own protocol:\n{out}"
        );
        let parsed = parse_provider_block(&out, "opencode-go").expect("parse back");
        assert_eq!(parsed.models, ["deepseek-v4.1-flash", "claude-haiku-5-5", "muse-ember-1.1-free"]);
    }

    #[test]
    fn unaccounted_model_writes_its_live_route_per_model() {
        let spec = opencode_go(&["deepseek-v4.1-flash", "muse-ember-1.1-free"], None);
        let text = append_provider("[]\n", &spec).expect("append with per-model route");
        assert!(!text.contains("\n        api:"), "no route protocol:\n{text}");
        assert!(
            text.contains("            baseURL: \"https://opencode.ai/inference/go/openai/v1\"\n"),
            "the live endpoint is written on the model:\n{text}"
        );
        let parsed = parse_provider_block(&text, "opencode-go").expect("parse back");
        assert_eq!(parsed.api, None);
        assert_eq!(parsed.base_url, None);
        assert_eq!(parsed.models, ["deepseek-v4.1-flash", "muse-ember-1.1-free"]);
    }

    #[test]
    fn template_add_of_an_unaccounted_go_model_writes_a_per_model_route() {
        let template = template_by_id("opencode-go").expect("template");
        assert_eq!(template.api_key_env, "OPENCODE_GO_API_KEY");
        assert_eq!(template.base_url, None);
        assert_eq!(template.api, None);
        let spec = template_spec(
            template,
            template.provider,
            template.display_name,
            template.base_url,
            template.api,
            template.api_key_env,
            &["muse-ember-1.1-free".to_string()],
        );
        let patch = append_provider("[]\n", &spec).expect("append muse alone");
        assert!(
            patch.contains("            api: \"openai-completions\"\n"),
            "the model names its protocol:\n{patch}"
        );
        assert!(
            patch.contains("            baseURL: \"https://opencode.ai/inference/go/openai/v1\"\n"),
            "{patch}"
        );
        let parsed = parse_provider_block(&patch, "opencode-go").expect("parse back");
        assert_eq!(parsed.api, None);
        assert_eq!(parsed.base_url, None);
        assert_eq!(parsed.api_key_env, "OPENCODE_GO_API_KEY");
        assert_eq!(parsed.models, ["muse-ember-1.1-free"]);
    }

    #[test]
    fn template_add_of_catalog_go_models_writes_no_route_protocol_or_endpoint() {
        let template = template_by_id("opencode-go").expect("template");
        let spec = template_spec(
            template,
            template.provider,
            template.display_name,
            template.base_url,
            template.api,
            template.api_key_env,
            &["deepseek-v4.1-flash".to_string(), "claude-haiku-5-5".to_string()],
        );
        let patch = append_provider("[]\n", &spec).expect("append catalog models");
        let parsed = parse_provider_block(&patch, "opencode-go").expect("parse back");
        assert_eq!(parsed.api, None);
        assert_eq!(parsed.base_url, None);
        assert_eq!(parsed.models, ["deepseek-v4.1-flash", "claude-haiku-5-5"]);
    }

    #[test]
    fn template_protocol_is_derived_for_a_declaring_template() {
        let mut spec = opencode_go(&["some-new-model"], Some("https://example.com/v1"));
        spec.provider = "opencode-zen".to_owned();
        let text = append_provider("[]\n", &spec).expect("append zen entry");
        assert!(text.contains("        api: \"openai-completions\"\n"), "{text}");
    }

    #[test]
    fn unknown_model_on_an_unfactored_provider_keeps_historical_behaviour() {
        let mut spec = opencode_go(&["kimi-k3", "kimi-new"], Some("https://api.moonshot.ai/v1"));
        spec.provider = "moonshotai".to_owned();
        spec.api_key_env = "MOONSHOT_API_KEY".to_owned();
        let text = append_provider("[]\n", &spec).expect("append moonshot");
        assert!(!text.contains("api:"), "no route protocol is invented:\n{text}");
    }
    #[test]
    fn live_model_route_prefers_the_catalog_then_derives_the_go_endpoint() {
        assert_eq!(
            live_model_route("opencode-go", "claude-haiku-5-5"),
            Some(("anthropic-messages", "https://opencode.ai/inference/go/anthropic"))
        );
        assert_eq!(
            live_model_route("opencode-go", "jev-1.14"),
            Some(("typesafe-system-one", "https://opencode.ai/inference/go/systemone/v1"))
        );
        assert_eq!(
            live_model_route("opencode-go", "muse-ember-1.1-free"),
            Some(("openai-completions", "https://opencode.ai/inference/go/openai/v1"))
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
            "muse-ember-1.1-free".to_string(),
            "muse-ember-1.1-free".to_string(),
        ];
        let merged = merge_live_model_ids(&current, &live);
        assert_eq!(merged.len(), current.len() + 1);
        assert!(merged.contains(&"muse-ember-1.1-free".to_string()));
        assert_eq!(merged[..current.len()], current[..]);
        assert_eq!(merged.last().map(String::as_str), Some("muse-ember-1.1-free"));
    }

    #[test]
    fn go_submit_merges_where_a_hand_declared_route_refuses() {
        let routes = vec![route("opencode-go"), route("moonshotai")];
        assert!(already_configured(&routes, template_by_id("opencode-go").expect("go template")));
        assert!(!submit_refused_as_configured(&routes, template_by_id("opencode-go").expect("go template")));
        assert!(submit_refused_as_configured(&routes, template_by_id("moonshotai").expect("moonshot template")));
    }

    #[test]
    fn catalog_unknown_go_model_resolves_via_the_live_derivation() {
        let spec = opencode_go(&["some-model-with-no-catalog-entry"], None);
        let resolution = resolve_route(&spec, None).expect("the live derivation serves it per model");
        assert_eq!(resolution.api, None, "the route itself names no single protocol");
        assert_eq!(
            live_model_route("opencode-go", "some-model-with-no-catalog-entry"),
            Some(("openai-completions", "https://opencode.ai/inference/go/openai/v1"))
        );
        assert_eq!(live_model_route("opencode-go", "muse-ember-1.1-free"), Some(("openai-completions", "https://opencode.ai/inference/go/openai/v1")));
    }

    #[test]
    fn templates_stay_inside_the_pi_ai_repertoire() {
        // OAuth-only and multi-env providers the profile shape cannot
        // express must never be listed as addable.
        for walled in [
            "azure",
            "amazon-bedrock",
            "google-vertex",
            "github-copilot",
            "openai-codex",
            "cloudflare-ai-gateway",
            "deepseek",
            "deepseek-official",
            "deepseek-account",
        ] {
            assert!(
                template_by_id(walled).is_none(),
                "{walled} cannot be added end-to-end by one apiKeyEnv route"
            );
        }
        assert!(template_by_id("opencode-go").is_some());
        assert!(template_by_id("opencode-zen").is_some());
        assert!(template_by_id("opencode-zen-proxy").is_some());
    }
}
