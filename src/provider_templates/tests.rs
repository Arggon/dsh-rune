use super::*;
use crate::profile_config::{
    append_provider, parse_provider_block, replace_provider, resolve_route,
};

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
    assert!(already_configured(
        &routes,
        template_by_id("moonshotai").unwrap()
    ));
    assert!(!already_configured(
        &routes,
        template_by_id("groq").unwrap()
    ));
    assert!(!already_configured(
        &routes,
        template_by_id("custom").unwrap()
    ));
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
        rows.iter()
            .any(|row| row.entry.provider == "moonshotai" && row.entry.model == "kimi-k2"),
        "added provider model is listed (favorite and provider sections)"
    );
    assert!(
        rows.iter().all(|row| row.entry.model != "kimi-k3"),
        "hidden model of the added provider stays excluded everywhere"
    );
    assert!(
        rows.iter()
            .any(|row| row.entry.provider == "deepseek-official"),
        "existing routes are untouched"
    );
}
#[test]
fn opencode_templates_round_trip_through_the_patch() {
    let cases = [
        (
            "opencode-go",
            None,
            None,
            "deepseek-v4.1-flash",
            "OPENCODE_GO_API_KEY",
        ),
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
    for model in ["deepseek-v4.1-flash", "hy4-flash-free", "deepseek-v4-pro"] {
        assert_eq!(
            catalog_model_api("opencode-go", model),
            Some("openai-completions"),
            "{model}"
        );
    }
    assert_eq!(
        catalog_model_api("opencode-go", "claude-haiku-5-5"),
        Some("anthropic-messages")
    );
    assert_eq!(
        catalog_model_api("opencode-go", "muse-ember-1.1-free"),
        Some("openai-responses")
    );
    assert_eq!(catalog_model_api("moonshotai", "kimi-k3"), None);
    assert!(catalog_models_complete("opencode-go"));
    assert!(!catalog_models_complete("moonshotai"));
}
#[test]
fn catalog_ids_carry_a_protocol_and_an_endpoint() {
    let ids = catalog_model_ids("opencode-go");
    assert!(!ids.is_empty());
    for model in ids {
        assert!(
            catalog_model_api("opencode-go", model).is_some(),
            "{model} api"
        );
        assert!(
            catalog_model_base_url("opencode-go", model).is_some(),
            "{model} base"
        );
    }
    assert_eq!(
        catalog_model_base_url("opencode-go", "deepseek-v4.1-flash"),
        Some("https://opencode.ai/inference/go/openai/v1")
    );
    assert_eq!(
        catalog_model_base_url("opencode-go", "muse-ember-1.1-free"),
        Some("https://opencode.ai/inference/go/openai/v1")
    );
    // The table mirrors the installed pi-ai catalog (opencode.json) at the
    // current pin: every id resolves, ids are unique and in name order, and
    // ids the catalog does not describe resolve to None. Drift from the
    // installed catalog is the failure this test exists to catch; refresh
    // the table from opencode.json when the pin moves (see the 2026-12-15
    // master re-pin, which found 16 stale ids and 58 missing ones).
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    assert_eq!(ids, sorted.as_slice(), "catalog ids in name order");
    sorted.dedup();
    assert_eq!(ids.len(), sorted.len(), "catalog ids unique");
    assert_eq!(catalog_model_api("opencode-go", "beam-contributor"), None);
    assert_eq!(catalog_model_api("opencode-go", "step-5"), None);
    assert!(catalog_model_ids("moonshotai").is_empty());
    assert!(is_catalog_template(
        template_by_id("opencode-go").expect("template")
    ));
    assert!(!is_catalog_template(
        template_by_id("moonshotai").expect("template")
    ));
    assert!(!is_catalog_template(
        template_by_id("custom").expect("template")
    ));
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
    assert!(
        !text.contains("api:"),
        "no route protocol is written:\n{text}"
    );
    let resolution = resolve_route(&spec, None).expect("catalog model resolves");
    assert_eq!(resolution.api, None);
    assert_eq!(resolution.base_url, None);
}

#[test]
fn added_go_model_writes_a_per_model_route() {
    let shipped = opencode_go(
        &["deepseek-v4.1-flash", "hy4-flash-free"],
        Some("https://opencode.ai/zen/go/v1"),
    );
    let text = append_provider("[]\n", &shipped).expect("append shipped entry");
    assert!(
        !text.contains("api:"),
        "shipped entry carries no route protocol"
    );
    let mut edited = shipped.clone();
    edited.models.push("some-model-with-no-catalog-entry".to_owned());
    let out =
        replace_provider(&text, "opencode-go", &edited).expect("replace writes per-model route");
    assert!(
        !out.contains("\n        api:"),
        "no route protocol is written:\n{out}"
    );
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
    assert_eq!(
        parsed.base_url.as_deref(),
        Some("https://opencode.ai/zen/go/v1")
    );
}

#[test]
fn mixed_siblings_write_the_unaccounted_model_per_model() {
    let shipped = opencode_go(
        &["deepseek-v4.1-flash", "claude-haiku-5-5"],
        Some("https://opencode.ai/zen/go/v1"),
    );
    let text = append_provider("[]\n", &shipped).expect("append shipped entry");
    let mut edited = shipped.clone();
    edited.models.push("some-model-with-no-catalog-entry".to_owned());
    let resolution =
        resolve_route(&edited, Some(&shipped)).expect("mixed entry resolves per model");
    assert_eq!(
        resolution.api, None,
        "no single route protocol fits every model"
    );
    let out =
        replace_provider(&text, "opencode-go", &edited).expect("replace writes per-model route");
    assert!(
        out.contains("            api: \"openai-completions\"\n"),
        "the catalog-unknown model names its own protocol:\n{out}"
    );
    let parsed = parse_provider_block(&out, "opencode-go").expect("parse back");
    assert_eq!(
        parsed.models,
        [
            "deepseek-v4.1-flash",
            "claude-haiku-5-5",
            "some-model-with-no-catalog-entry"
        ]
    );
}

#[test]
fn unaccounted_model_writes_its_live_route_per_model() {
    let spec = opencode_go(
        &["deepseek-v4.1-flash", "some-model-with-no-catalog-entry"],
        None,
    );
    let text = append_provider("[]\n", &spec).expect("append with per-model route");
    assert!(
        !text.contains("\n        api:"),
        "no route protocol:\n{text}"
    );
    assert!(
        text.contains("            baseURL: \"https://opencode.ai/inference/go/openai/v1\"\n"),
        "the live endpoint is written on the model:\n{text}"
    );
    let parsed = parse_provider_block(&text, "opencode-go").expect("parse back");
    assert_eq!(parsed.api, None);
    assert_eq!(parsed.base_url, None);
    assert_eq!(
        parsed.models,
        ["deepseek-v4.1-flash", "some-model-with-no-catalog-entry"]
    );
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
        &["some-model-with-no-catalog-entry".to_string()],
    );
    let patch = append_provider("[]\n", &spec).expect("append unaccounted model alone");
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
    assert_eq!(parsed.models, ["some-model-with-no-catalog-entry"]);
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
        &[
            "deepseek-v4.1-flash".to_string(),
            "claude-haiku-5-5".to_string(),
        ],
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
    assert!(
        text.contains("        api: \"openai-completions\"\n"),
        "{text}"
    );
}

#[test]
fn unknown_model_on_an_unfactored_provider_keeps_historical_behaviour() {
    let mut spec = opencode_go(&["kimi-k3", "kimi-new"], Some("https://api.moonshot.ai/v1"));
    spec.provider = "moonshotai".to_owned();
    spec.api_key_env = "MOONSHOT_API_KEY".to_owned();
    let text = append_provider("[]\n", &spec).expect("append moonshot");
    assert!(
        !text.contains("api:"),
        "no route protocol is invented:\n{text}"
    );
}
#[test]
fn catalog_unknown_go_model_resolves_via_the_live_derivation() {
    let spec = opencode_go(&["some-model-with-no-catalog-entry"], None);
    let resolution = resolve_route(&spec, None).expect("the live derivation serves it per model");
    assert_eq!(
        resolution.api, None,
        "the route itself names no single protocol"
    );
    assert_eq!(
        live_model_route("opencode-go", "some-model-with-no-catalog-entry"),
        Some((
            "openai-completions",
            "https://opencode.ai/inference/go/openai/v1"
        ))
    );
    assert_eq!(
        live_model_route("opencode-go", "muse-ember-1.1-free"),
        Some((
            "openai-responses",
            "https://opencode.ai/inference/go/openai/v1"
        ))
    );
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
