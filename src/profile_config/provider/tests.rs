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
