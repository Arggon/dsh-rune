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


    fn shipped_go() -> ProviderSpec {
        ProviderSpec {
            provider: "opencode-go".to_owned(),
            display_name: "OpenCode Go".to_owned(),
            api: None,
            base_url: Some("https://opencode.ai/zen/go/v1".to_owned()),
            api_key_env: "OPENCODE_API_KEY".to_owned(),
            models: vec!["deepseek-v4.1-flash".to_owned(), "hy4-flash".to_owned()],
        }
    }

    fn go_template_spec(models: &[&str]) -> ProviderSpec {
        ProviderSpec {
            provider: "opencode-go".to_owned(),
            display_name: "OpenCode Go".to_owned(),
            api: None,
            base_url: None,
            api_key_env: "OPENCODE_GO_API_KEY".to_owned(),
            models: models.iter().map(|model| model.to_string()).collect(),
        }
    }

    #[test]
    fn merge_adds_models_and_preserves_the_existing_entry() {
        let text = append_provider("# header\n[]\n", &shipped_go()).expect("append shipped");
        let (out, outcome) = merge_provider(
            &text,
            &go_template_spec(&["deepseek-v4.1-flash", "muse-ember-1.1-free"]),
        )
        .expect("merge muse");
        assert_eq!(
            outcome,
            ProviderMergeOutcome::Added {
                provider: "opencode-go".to_owned(),
                added_models: vec!["muse-ember-1.1-free".to_owned()],
            }
        );
        assert!(out.starts_with("# header\n"), "neighbouring lines preserved:\n{out}");
        let parsed = parse_provider_block(&out, "opencode-go").expect("parse merged");
        assert_eq!(parsed.api_key_env, "OPENCODE_API_KEY", "credential reference preserved");
        assert_eq!(
            parsed.base_url.as_deref(),
            Some("https://opencode.ai/zen/go/v1"),
            "existing endpoint preserved"
        );
        assert_eq!(
            parsed.models,
            ["deepseek-v4.1-flash", "hy4-flash", "muse-ember-1.1-free"],
            "existing models kept, new model joined"
        );
        assert!(
            out.contains("            api: \"openai-completions\"\n"),
            "the new model carries its per-model protocol:\n{out}"
        );
    }

    #[test]
    fn merge_with_nothing_new_reports_already_connected() {
        let text = append_provider("[]\n", &shipped_go()).expect("append shipped");
        let (out, outcome) =
            merge_provider(&text, &go_template_spec(&["hy4-flash", "deepseek-v4.1-flash"]))
                .expect("merge duplicate");
        assert_eq!(
            outcome,
            ProviderMergeOutcome::AlreadyConnected {
                provider: "opencode-go".to_owned()
            }
        );
        assert_eq!(out, text, "patch text is untouched");
    }

    #[test]
    fn merge_upgrades_a_reselected_plain_catalog_unknown_model() {
        let text = "- id: llm-pi-ai\n  config:\n    providers:\n      opencode-go:\n        baseURL: \"https://opencode.ai/zen/go/v1\"\n        apiKeyEnv: \"OPENCODE_API_KEY\"\n        models:\n          - deepseek-v4.1-flash\n          - hy4-flash\n          - muse-ember-1.1-free\n";
        let (out, outcome) =
            merge_provider(text, &go_template_spec(&["muse-ember-1.1-free"])).expect("merge");
        assert_eq!(
            outcome,
            ProviderMergeOutcome::Added {
                provider: "opencode-go".to_owned(),
                added_models: vec!["muse-ember-1.1-free".to_owned()],
            }
        );
        assert!(out.contains("          - id: \"muse-ember-1.1-free\"\n            api: \"openai-completions\"\n            baseURL: \"https://opencode.ai/inference/go/openai/v1\"\n"), "reselected plain model gains its per-model route:\n{out}");
        assert!(!out.contains("- muse-ember-1.1-free\n"), "plain entry remains:\n{out}");
        let parsed = parse_provider_block(&out, "opencode-go").expect("parse merged");
        assert_eq!(parsed.api_key_env, "OPENCODE_API_KEY");
        assert_eq!(parsed.base_url.as_deref(), Some("https://opencode.ai/zen/go/v1"));
        assert_eq!(
            parsed.models,
            ["deepseek-v4.1-flash", "hy4-flash", "muse-ember-1.1-free"]
        );
    }

    #[test]
    fn merge_reselecting_a_routed_catalog_unknown_model_stays_unchanged() {
        let text = "- id: llm-pi-ai\n  config:\n    providers:\n      opencode-go:\n        baseURL: \"https://opencode.ai/zen/go/v1\"\n        apiKeyEnv: \"OPENCODE_API_KEY\"\n        models:\n          - id: \"deepseek-v4.1-flash\"\n          - id: \"muse-ember-1.1-free\"\n            api: \"openai-completions\"\n            baseURL: \"https://opencode.ai/inference/go/openai/v1\"\n";
        let (out, outcome) =
            merge_provider(text, &go_template_spec(&["muse-ember-1.1-free"])).expect("merge");
        assert_eq!(
            outcome,
            ProviderMergeOutcome::AlreadyConnected {
                provider: "opencode-go".to_owned()
            }
        );
        assert_eq!(out, text, "already-routed entry is untouched");
    }

    #[test]
    fn merge_into_an_absent_route_appends_it() {
        let (out, outcome) = merge_provider("[]\n", &go_template_spec(&["muse-ember-1.1-free"]))
            .expect("merge appends");
        assert_eq!(
            outcome,
            ProviderMergeOutcome::Added {
                provider: "opencode-go".to_owned(),
                added_models: vec!["muse-ember-1.1-free".to_owned()],
            }
        );
        assert!(provider_present(&out, "opencode-go"));
    }

    #[test]
    fn merge_refuses_a_model_outside_the_declared_route_protocol() {
        let mut declared = shipped_go();
        declared.api = Some("openai-completions".to_owned());
        declared.base_url = Some("https://opencode.ai/inference/go/openai/v1".to_owned());
        let text = append_provider("[]\n", &declared).expect("append declared");
        let error = merge_provider(&text, &go_template_spec(&["claude-haiku-5-5"]))
            .expect_err("anthropic model cannot merge into an openai route")
            .to_string();
        assert!(error.contains("claude-haiku-5-5"), "{error}");
        assert!(error.contains("anthropic-messages"), "{error}");
        assert!(error.contains("openai-completions"), "{error}");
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
