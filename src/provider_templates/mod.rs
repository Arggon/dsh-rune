use crate::dsh_state::ProviderRoute;
use crate::profile_config::ProviderSpec;

mod live;

pub use live::{
    GO_LIVE_MODELS_URL, has_live_model_list, live_model_route, merge_live_model_ids,
    submit_refused_as_configured,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateSection {
    Popular,
    Services,
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProviderTemplate {
    pub id: &'static str,
    pub section: TemplateSection,
    pub provider: &'static str,
    pub display_name: &'static str,
    pub base_url: Option<&'static str>,
    pub api: Option<&'static str>,
    pub api_key_env: &'static str,
    pub model: Option<&'static str>,
    pub custom: bool,
}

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
            base_url: None,
            api: None,
            api_key_env: "OPENCODE_GO_API_KEY",
            model: Some("deepseek-v4.1-flash"),
            custom: false,
        },
        ProviderTemplate {
            id: "opencode-zen",
            section: TemplateSection::Popular,
            provider: "opencode-zen",
            display_name: "OpenCode Zen",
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

pub fn template_by_id(id: &str) -> Option<&'static ProviderTemplate> {
    provider_templates()
        .iter()
        .find(|template| template.id == id)
}

pub fn template_matches(template: &ProviderTemplate, query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || template.display_name.to_lowercase().contains(&needle)
        || template.id.contains(&needle)
        || template.provider.to_lowercase().contains(&needle)
}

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

pub fn already_configured(routes: &[ProviderRoute], template: &ProviderTemplate) -> bool {
    !template.provider.is_empty()
        && routes
            .iter()
            .any(|route| route.provider == template.provider)
}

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
        "claude-fable-5" | "claude-fable-5-1" | "claude-fable-5-2" | "claude-haiku-4-5"
        | "claude-haiku-5-5" | "claude-opus-4-5" | "claude-opus-4-6" | "claude-opus-4-7"
        | "claude-opus-4-8" | "claude-opus-5" | "claude-opus-5-5" | "claude-sonnet-4-6"
        | "claude-sonnet-5" | "claude-sonnet-5-5" | "qwen3.5-plus" | "qwen3.6-plus"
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
        "gemini-decision-1" | "gpt-6-luna-decision" | "jev-1.13" | "jev-1.13-free" | "jev-1.14" => {
            "typesafe-system-one"
        }
        _ => return None,
    })
}

pub fn catalog_models_complete(provider: &str) -> bool {
    provider == "opencode-go"
}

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

pub fn catalog_model_base_url(provider: &str, model: &str) -> Option<&'static str> {
    Some(match catalog_model_api(provider, model)? {
        "anthropic-messages" => "https://opencode.ai/inference/go/anthropic",
        "google-generative-ai" => "https://opencode.ai/inference/go/google/v1beta",
        "typesafe-system-one" => "https://opencode.ai/inference/go/systemone/v1",
        _ => "https://opencode.ai/inference/go/openai/v1",
    })
}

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
