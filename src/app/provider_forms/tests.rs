    use super::*;

    fn app_with_template(template: &str) -> App {
        let mut app = App::default();
        app.open_integrations_from_picker();
        app.open_integrations_template(template);
        app
    }

    #[test]
    fn template_form_seeds_from_the_template_facts() {
        let app = app_with_template("moonshotai");
        assert_eq!(app.provider_form_provider.text, "moonshotai");
        assert_eq!(app.provider_form_api_key_env.text, "MOONSHOT_API_KEY");
        assert_eq!(app.provider_form_models.text, "kimi-k3");
        assert_eq!(app.provider_form_api, None);
    }

    #[test]
    fn go_template_form_seeds_the_catalog_checklist() {
        let app = app_with_template("opencode-go");
        assert_eq!(app.provider_form_provider.text, "opencode-go");
        assert_eq!(app.provider_form_api_key_env.text, "OPENCODE_GO_API_KEY");
        assert_eq!(app.provider_form_base_url.text, "");
        assert_eq!(app.provider_form_models.text, "");
        assert_eq!(app.provider_form_api, None);
        let ModelDetectionState::Done(ids) = &app.provider_form_detection else {
            panic!("catalog list is offered without detection");
        };
        assert_eq!(ids.len(), 33);
        assert!(ids.contains(&"deepseek-v4.1-flash".to_string()));
        assert!(ids.contains(&"claude-haiku-5-5".to_string()));
        assert!(!ids.contains(&"muse-ember-1.1-free".to_string()));
        assert_eq!(
            app.provider_form_detection_selection,
            ["deepseek-v4.1-flash".to_string()].into_iter().collect()
        );
    }

    #[test]
    fn go_effective_models_join_selection_and_manual_additions() {
        let mut app = app_with_template("opencode-go");
        app.provider_form_models = TextEdit::new("muse-ember-1.1-free");
        assert_eq!(
            app.effective_form_models(),
            ["deepseek-v4.1-flash", "muse-ember-1.1-free"]
        );
        app.select_none_detected();
        assert_eq!(app.effective_form_models(), ["muse-ember-1.1-free"]);
    }

    #[test]
    fn go_live_detection_starts_on_open_without_hiding_the_catalog() {
        let app = app_with_template("opencode-go");
        assert!(app.live_detection_pending(), "opening the Go form starts the live listing");
        assert!(
            matches!(app.provider_form_detection, ModelDetectionState::Done(_)),
            "the catalog checklist stays offered while the listing runs"
        );
        let mut app = app;
        assert!(!app.start_model_detection(false), "no second listing while one is pending");
    }

    #[test]
    fn go_live_listing_merges_into_the_catalog_checklist() {
        let mut app = app_with_template("opencode-go");
        let (tx, rx) = mpsc::channel();
        app.provider_form_detection_rx = Some(rx);
        tx.send(Ok(vec![
            "muse-ember-1.1-free".to_string(),
            "deepseek-v4.1-flash".to_string(),
        ]))
        .expect("send live listing");
        assert!(app.drain_model_detection());
        let ModelDetectionState::Done(ids) = &app.provider_form_detection else {
            panic!("merged list stays offered");
        };
        assert_eq!(ids.len(), 34, "33 catalog ids plus the live-only muse-ember");
        assert!(ids.contains(&"muse-ember-1.1-free".to_string()));
        assert_eq!(
            app.provider_form_detection_selection,
            ["deepseek-v4.1-flash".to_string()].into_iter().collect(),
            "the preselection survives the merge"
        );
        app.toggle_detected_model("muse-ember-1.1-free");
        assert_eq!(
            app.effective_form_models(),
            ["deepseek-v4.1-flash", "muse-ember-1.1-free"]
        );
    }

    #[test]
    fn go_live_failure_falls_back_to_the_catalog_with_a_warning() {
        let mut app = app_with_template("opencode-go");
        let (tx, rx) = mpsc::channel();
        app.provider_form_detection_rx = Some(rx);
        tx.send(Err(crate::model_detection::ModelDetectionError::HttpStatus(
            401,
            "/inference/go/openai/v1/models".to_string(),
        )))
        .expect("send listing failure");
        assert!(app.drain_model_detection());
        let ModelDetectionState::Done(ids) = &app.provider_form_detection else {
            panic!("catalog list stays offered after a live failure");
        };
        assert_eq!(ids.len(), 33);
        assert_eq!(
            app.provider_form_detection_selection,
            ["deepseek-v4.1-flash".to_string()].into_iter().collect(),
            "the template default stays selected after a live failure"
        );
        let warning = app.provider_form_live_warning.as_ref().expect("fallback warning");
        let text = app.detection_error_text(warning);
        assert!(text.contains("401"), "{text}");
        assert!(text.contains("/inference/go/openai/v1/models"), "{text}");
    }

    #[test]
    fn configured_go_merges_instead_of_refusing() {
        let mut app = app_with_template("opencode-go");
        app.profile = Some(crate::dsh_state::ProfileInventory {
            sections: vec![],
            plugins: vec![],
            routes: vec![crate::dsh_state::ProviderRoute {
                provider: "opencode-go".into(),
                label: "OpenCode Go".into(),
                models: vec!["deepseek-v4.1-flash".into()],
                model_efforts: std::collections::BTreeMap::new(),
            }],
            default_provider: None,
            default_model: None,
        });
        let template = crate::provider_templates::template_by_id("opencode-go").expect("go template");
        assert!(
            !crate::provider_templates::submit_refused_as_configured(
                &app.model_picker_routes(),
                template
            ),
            "the catalog Go form merges into the existing entry instead of refusing"
        );
        assert_eq!(app.provider_pending, None, "this check writes nothing");
    }

    #[test]
    fn detection_http_error_names_the_path_tried() {
        let app = app_with_template("moonshotai");
        let text = app.detection_error_text(
            &crate::model_detection::ModelDetectionError::HttpStatus(404, "/v1/models".to_string()),
        );
        assert!(text.contains("404"), "{text}");
        assert!(text.contains("/models"), "{text}");
    }

    #[test]
    fn form_spec_parses_model_ids_and_validates() {
        let mut app = app_with_template("openai");
        app.provider_form_models = TextEdit::new("gpt-a, gpt-b  gpt-c\n");
        let spec = app.provider_form_spec().expect("valid form");
        assert_eq!(spec.models, ["gpt-a", "gpt-b", "gpt-c"]);
        assert_eq!(spec.provider, "openai");
    }

    #[test]
    fn invalid_form_writes_nothing() {
        let mut app = app_with_template("openai");
        app.provider_form_models = TextEdit::new("");
        app.submit_provider_form(&mut rune::Tx::default());
        assert!(app.integrations_error.is_some(), "error stays in the dialog");
        assert_eq!(app.provider_pending, None, "no profile job started");
        assert!(matches!(app.overlay, Overlay::Integrations), "dialog stays open");
    }

    #[test]
    fn duplicate_template_writes_nothing() {
        let app = app_with_template("deepseek");
        assert_eq!(app.integrations_template, None, "deepseek pi-ai is not listed");
    }

    #[test]
    fn configured_template_is_refused_before_writing() {
        let mut app = app_with_template("moonshotai");
        app.profile = Some(crate::dsh_state::ProfileInventory {
            sections: vec![],
            plugins: vec![],
            routes: vec![crate::dsh_state::ProviderRoute {
                provider: "moonshotai".into(),
                label: "Moonshot AI".into(),
                models: vec!["kimi-k3".into()],
                model_efforts: std::collections::BTreeMap::new(),
            }],
            default_provider: None,
            default_model: None,
        });
        app.submit_provider_form(&mut rune::Tx::default());
        assert!(app.integrations_error.is_some());
        assert_eq!(app.provider_pending, None);
    }

    #[test]
    fn removing_the_current_provider_is_refused() {
        let mut app = App::default();
        app.config.provider = "moonshotai".into();
        app.provider_detail = Some("moonshotai".into());
        app.request_remove_provider(&mut rune::Tx::default());
        assert!(app.provider_error.is_some(), "refusal is reported in place");
        assert!(!app.provider_confirm_remove, "refusal never arms removal");
        assert_eq!(app.provider_pending, None, "no profile job started");
    }


    #[test]
    fn detected_selection_submits_kept_ids_in_listing_order() {
        let mut app = app_with_template("opencode-zen-proxy");
        app.provider_form_detection =
            ModelDetectionState::Done(vec!["muse-ember-1.1-free".into(), "big-pickle".into(), "gpt-x".into()]);
        app.provider_form_detection_selection = ["muse-ember-1.1-free".into(), "gpt-x".into()].into_iter().collect();
        app.toggle_detected_model("big-pickle");
        let models = app.effective_form_models();
        assert_eq!(models, ["muse-ember-1.1-free", "big-pickle", "gpt-x"]);
        let template = crate::provider_templates::template_by_id("opencode-zen-proxy").expect("template");
        let spec = crate::provider_templates::template_spec(
            template,
            &app.provider_form_provider.text,
            &app.provider_form_display_name.text,
            Some(app.provider_form_base_url.text.as_str()),
            app.provider_form_api.as_deref(),
            &app.provider_form_api_key_env.text,
            &models,
        );
        let text = crate::profile_config::append_provider("[]\n", &spec).expect("append provider");
        let parsed = crate::profile_config::parse_provider_block(&text, "opencode-zen-proxy").expect("parse back");
        assert_eq!(parsed.models, models);
    }

    #[test]
    fn select_none_falls_back_to_manual_model_ids() {
        let mut app = app_with_template("moonshotai");
        app.provider_form_models = TextEdit::new("manual-1, manual-2");
        app.provider_form_detection = ModelDetectionState::Done(vec!["a".into(), "b".into()]);
        app.provider_form_detection_selection = ["a".into(), "b".into()].into_iter().collect();
        app.select_none_detected();
        assert!(app.provider_form_detection_selection.is_empty());
        assert_eq!(app.effective_form_models(), ["manual-1", "manual-2"]);
    }

    #[test]
    fn detecting_state_blocks_a_second_detection_start() {
        let mut app = app_with_template("moonshotai");
        app.provider_form_detection = ModelDetectionState::Detecting;
        assert!(!app.start_model_detection(false), "no second request while detecting");
        assert!(matches!(app.provider_form_detection, ModelDetectionState::Detecting));
    }

    #[test]
    fn failed_detection_keeps_manual_models_and_typed_error() {
        let mut app = app_with_template("moonshotai");
        app.provider_form_models = TextEdit::new("kimi-k3");
        app.provider_form_base_url = TextEdit::new("");
        assert!(app.start_model_detection(false));
        let mut drained = false;
        for _ in 0..200 {
            if app.drain_model_detection() {
                drained = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(drained, "worker settled");
        assert_eq!(
            app.provider_form_detection,
            ModelDetectionState::Failed(crate::model_detection::ModelDetectionError::InvalidBaseUrl)
        );
        assert_eq!(app.effective_form_models(), ["kimi-k3"], "manual field still submits");
        let ModelDetectionState::Failed(error) = &app.provider_form_detection else {
            panic!("failed state retained")
        };
        assert!(!app.detection_error_text(error).is_empty());
    }

    #[test]
    fn zen_auto_failure_reads_as_proxy_not_running() {
        let mut app = app_with_template("opencode-zen-proxy");
        app.provider_form_detection_auto_zen = true;
        let text = app.detection_error_text(&crate::model_detection::ModelDetectionError::Network);
        assert!(text.contains("Zen proxy"), "auto-run failure names the proxy: {text}");
        app.provider_form_detection_auto_zen = false;
        let manual = app.detection_error_text(&crate::model_detection::ModelDetectionError::Network);
        assert_ne!(manual, text, "manual failure keeps the generic typed message");
    }


    #[test]
    fn zen_proxy_checkbox_gates_plugin_enablement_on_submit() {
        let mut app = app_with_template("opencode-zen-proxy");
        assert!(app.zen_proxy_enable_on_submit(), "checked by default");
        app.provider_form_enable_zen_proxy = false;
        assert!(!app.zen_proxy_enable_on_submit(), "unchecked leaves the plugin disabled");
        let direct = app_with_template("opencode-zen");
        assert!(!direct.zen_proxy_enable_on_submit(), "direct Zen template never enables the proxy");
    }

    fn go_spec(models: &[&str]) -> crate::profile_config::ProviderSpec {
        crate::profile_config::ProviderSpec {
            provider: "opencode-go".to_owned(),
            display_name: "OpenCode Go".to_owned(),
            api: None,
            base_url: Some("https://opencode.ai/zen/go/v1".to_owned()),
            api_key_env: "OPENCODE_API_KEY".to_owned(),
            models: models.iter().map(|model| model.to_string()).collect(),
        }
    }

    #[test]
    fn integrations_open_clears_detail_identity_and_shared_form() {
        let mut app = App {
            provider_detail: Some("opencode-go".into()),
            provider_detail_spec: Some(go_spec(&["deepseek-v4.1-flash"])),
            provider_form_provider: TextEdit::new("opencode-go-direct"),
            ..App::default()
        };
        app.open_integrations_from_picker();
        assert_eq!(app.provider_detail, None);
        assert!(app.provider_detail_spec.is_none());
        assert_eq!(app.provider_form_provider.text, "", "stale fields never survive");
    }

    #[test]
    fn save_with_a_mismatched_spec_writes_nothing() {
        let mut other = go_spec(&["deepseek-v4.1-flash"]);
        other.provider = "moonshotai".into();
        let mut app = App {
            provider_detail: Some("opencode-go".into()),
            provider_detail_spec: Some(other),
            ..App::default()
        };
        app.save_provider_detail(&mut rune::Tx::default());
        assert!(app.provider_error.is_some(), "identity mismatch is reported in place");
        assert_eq!(app.provider_pending, None, "no profile job started");
    }

    #[test]
    fn go_detail_add_of_a_catalog_unknown_model_writes_a_per_model_route() {
        let existing = go_spec(&["deepseek-v4.1-flash", "claude-haiku-5-5"]);
        let text = crate::profile_config::append_provider("[]\n", &existing).expect("append existing");
        let mut edited = existing.clone();
        edited.models.push("muse-ember-1.1-free".to_owned());
        let resolution = crate::profile_config::resolve_route(&edited, Some(&existing))
            .expect("the live derivation serves the new model");
        assert_eq!(resolution.api, None, "catalog siblings keep their own protocols");
        let out = crate::profile_config::replace_provider(&text, "opencode-go", &edited)
            .expect("replace writes the per-model route");
        assert!(
            out.contains("            api: \"openai-completions\"\n"),
            "muse-ember names its protocol on its own entry:\n{out}"
        );
        let parsed = crate::profile_config::parse_provider_block(&out, "opencode-go").expect("parse back");
        assert_eq!(parsed.models, edited.models);
    }

    #[test]
    fn stale_provider_load_never_seeds_another_provider() {
        use crate::app::types::{EditableProvider, ProfileEvent, ProviderLoad};
        let mut app = App::default();
        let (tx, rx) = mpsc::channel();
        app.profile_rx = Some(rx);
        app.provider_detail = Some("moonshotai".into());
        app.provider_form_provider = TextEdit::new("untouched");
        let go = ProviderLoad {
            provider: "opencode-go".into(),
            result: Ok(EditableProvider { spec: go_spec(&["deepseek-v4.1-flash"]) }),
        };
        tx.send(ProfileEvent::ProviderLoaded(go)).expect("send stale load");
        app.poll(0.0, &mut rune::Tx::default());
        assert!(app.provider_detail_spec.is_none(), "stale spec dropped");
        assert_eq!(app.provider_form_provider.text, "untouched", "stale form dropped");
        let mut moon_spec = go_spec(&["kimi-k3"]);
        moon_spec.provider = "moonshotai".into();
        let moon = ProviderLoad {
            provider: "moonshotai".into(),
            result: Ok(EditableProvider { spec: moon_spec }),
        };
        tx.send(ProfileEvent::ProviderLoaded(moon)).expect("send current load");
        app.poll(0.1, &mut rune::Tx::default());
        assert_eq!(app.provider_detail_spec.as_ref().map(|spec| spec.provider.as_str()), Some("moonshotai"));
        assert_eq!(app.provider_form_provider.text, "moonshotai", "current load seeds the form");
    }
    #[test]
    fn parse_model_ids_splits_commas_and_whitespace() {
        assert_eq!(parse_model_ids("a, b  c\nd,,e"), ["a", "b", "c", "d", "e"]);
        assert!(parse_model_ids(" , ").is_empty());
    }
