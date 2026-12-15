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

mod live;

pub use live::{
    GO_LIVE_MODELS_URL, has_live_model_list, live_model_route, merge_live_model_ids,
    submit_refused_as_configured,
};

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
    provider_templates()
        .iter()
        .find(|template| template.id == id)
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
        models: models
            .iter()
            .map(|model| model.trim().to_string())
            .collect(),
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
        "amazon-ergo-1.0"
        | "big-pickle"
        | "deepseek-v4-pro"
        | "deepseek-v4.1-flash"
        | "deepseek-v4.1-flash-free"
        | "deepseek-v4.1-flash-ultra-fast"
        | "flint-v1.1-free"
        | "glm-5.3"
        | "glm-5.3-flash"
        | "hy4-flash-free"
        | "iceman-free"
        | "kimi-k3"
        | "kimi-k3.1-pro"
        | "mimo-v2.6-flash-free"
        | "minimax-m2.5"
        | "minimax-m2.7"
        | "minimax-m3"
        | "mistral-large-4"
        | "nemotron-3.5-lightning-free"
        | "nemotron-3.5-super-vl-free"
        | "qwen3.8-max"
        | "qwen3.8-omni-flash"
        | "seaglass-alpha-free"
        | "tidepool-alpha-free" => "openai-completions",
        "claude-fable-5"
        | "claude-fable-5-1"
        | "claude-fable-5-2"
        | "claude-haiku-4-5"
        | "claude-haiku-5-5"
        | "claude-opus-4-5"
        | "claude-opus-4-6"
        | "claude-opus-4-7"
        | "claude-opus-4-8"
        | "claude-opus-5"
        | "claude-opus-5-5"
        | "claude-sonnet-4-6"
        | "claude-sonnet-5"
        | "claude-sonnet-5-5"
        | "qwen3.5-plus"
        | "qwen3.6-plus"
        | "qwen3.8-flash" => "anthropic-messages",
        "gpt-5"
        | "gpt-5-codex"
        | "gpt-5-nano"
        | "gpt-5.1"
        | "gpt-5.1-codex"
        | "gpt-5.1-codex-max"
        | "gpt-5.1-codex-mini"
        | "gpt-5.2"
        | "gpt-5.2-codex"
        | "gpt-5.3-codex"
        | "gpt-5.4"
        | "gpt-5.4-mini"
        | "gpt-5.4-nano"
        | "gpt-5.4-pro"
        | "gpt-5.5"
        | "gpt-5.5-pro"
        | "gpt-5.6-luna"
        | "gpt-5.6-sol"
        | "gpt-5.6-terra"
        | "gpt-6-astra"
        | "gpt-6-luna"
        | "gpt-6-sol"
        | "gpt-6.1-sol"
        | "gpt-6.2-astra"
        | "gpt-6.2-sol"
        | "gpt-6.3-astra"
        | "grok-4.5"
        | "grok-4.6"
        | "grok-4.7"
        | "grok-build-0.1"
        | "muse-ember-1.0"
        | "muse-ember-1.1-free"
        | "muse-spark-1.2"
        | "muse-spark-1.3"
        | "muse-wonder-1.0"
        | "subq-savant-1.4-free" => "openai-responses",
        "gemini-3.5-flash"
        | "gemini-3.5-flash-lite"
        | "gemini-3.6-flash"
        | "gemini-3.7-flash"
        | "gemini-3.8-flash"
        | "gemini-4-argon"
        | "gemini-4-carbon"
        | "gemini-4-hydrogen"
        | "gemini-4-neon" => "google-generative-ai",
        "gemini-decision-1"
        | "gpt-6-luna-decision"
        | "jev-1.13"
        | "jev-1.13-free"
        | "jev-1.14" => "typesafe-system-one",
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
        "amazon-ergo-1.0",
        "big-pickle",
        "claude-fable-5",
        "claude-fable-5-1",
        "claude-fable-5-2",
        "claude-haiku-4-5",
        "claude-haiku-5-5",
        "claude-opus-4-5",
        "claude-opus-4-6",
        "claude-opus-4-7",
        "claude-opus-4-8",
        "claude-opus-5",
        "claude-opus-5-5",
        "claude-sonnet-4-6",
        "claude-sonnet-5",
        "claude-sonnet-5-5",
        "deepseek-v4-pro",
        "deepseek-v4.1-flash",
        "deepseek-v4.1-flash-free",
        "deepseek-v4.1-flash-ultra-fast",
        "flint-v1.1-free",
        "gemini-3.5-flash",
        "gemini-3.5-flash-lite",
        "gemini-3.6-flash",
        "gemini-3.7-flash",
        "gemini-3.8-flash",
        "gemini-4-argon",
        "gemini-4-carbon",
        "gemini-4-hydrogen",
        "gemini-4-neon",
        "gemini-decision-1",
        "glm-5.3",
        "glm-5.3-flash",
        "gpt-5",
        "gpt-5-codex",
        "gpt-5-nano",
        "gpt-5.1",
        "gpt-5.1-codex",
        "gpt-5.1-codex-max",
        "gpt-5.1-codex-mini",
        "gpt-5.2",
        "gpt-5.2-codex",
        "gpt-5.3-codex",
        "gpt-5.4",
        "gpt-5.4-mini",
        "gpt-5.4-nano",
        "gpt-5.4-pro",
        "gpt-5.5",
        "gpt-5.5-pro",
        "gpt-5.6-luna",
        "gpt-5.6-sol",
        "gpt-5.6-terra",
        "gpt-6-astra",
        "gpt-6-luna",
        "gpt-6-luna-decision",
        "gpt-6-sol",
        "gpt-6.1-sol",
        "gpt-6.2-astra",
        "gpt-6.2-sol",
        "gpt-6.3-astra",
        "grok-4.5",
        "grok-4.6",
        "grok-4.7",
        "grok-build-0.1",
        "hy4-flash-free",
        "iceman-free",
        "jev-1.13",
        "jev-1.13-free",
        "jev-1.14",
        "kimi-k3",
        "kimi-k3.1-pro",
        "mimo-v2.6-flash-free",
        "minimax-m2.5",
        "minimax-m2.7",
        "minimax-m3",
        "mistral-large-4",
        "muse-ember-1.0",
        "muse-ember-1.1-free",
        "muse-spark-1.2",
        "muse-spark-1.3",
        "muse-wonder-1.0",
        "nemotron-3.5-lightning-free",
        "nemotron-3.5-super-vl-free",
        "qwen3.5-plus",
        "qwen3.6-plus",
        "qwen3.8-flash",
        "qwen3.8-max",
        "qwen3.8-omni-flash",
        "seaglass-alpha-free",
        "subq-savant-1.4-free",
        "tidepool-alpha-free",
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

#[cfg(test)]
pub(crate) fn route(provider: &str) -> ProviderRoute {
    ProviderRoute {
        provider: provider.to_string(),
        label: provider.to_string(),
        models: vec!["m".to_string()],
        model_efforts: std::collections::BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests;
