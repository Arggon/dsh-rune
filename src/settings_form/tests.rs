use super::*;
use serde_json::json;

fn envelope() -> Value {
    json!({
        "uid": 1,
        "refs": {
            "1": {
                "type": "object",
                "dict": {
                    "mode": {"type": "union", "list": [
                        {"type": "const", "value": "one"},
                        {"type": "const", "value": "two"}
                    ], "meta": {"description": "Execution mode"}},
                    "limit": {"type": "number", "meta": {"description": "Limit"}},
                    "enabled": {"type": "boolean"},
                    "nested": {"type": "object", "dict": {
                        "name": {"type": "string"}
                    }}
                }
            }
        }
    })
}

fn namespace() -> SettingsNamespace {
    SettingsNamespace {
        ns: "demo".into(),
        revision: 3,
        value: json!({"mode": "one", "limit": 4, "enabled": true, "nested": {"name": "x"}}),
        base: json!({"mode": "two", "limit": 4, "enabled": false, "nested": {"name": "base"}}),
        user: Some(json!({"mode": "one", "nested": {"name": "x"}})),
        secrets: vec![],
        schema: envelope(),
    }
}

#[test]
fn flattens_objects_and_union_enums() {
    let fields = fields(&namespace());
    assert_eq!(fields.len(), 4);
    let mode = fields.iter().find(|field| field.path == ["mode"]).unwrap();
    assert_eq!(mode.kind, FieldKind::Enum(vec!["one".into(), "two".into()]));
    assert_eq!(mode.description.as_deref(), Some("Execution mode"));
    let name = fields
        .iter()
        .find(|field| field.path == ["nested", "name"])
        .unwrap();
    assert_eq!(name.kind, FieldKind::Text);
}

#[test]
fn builds_path_operations_and_rejects_bad_numbers() {
    let fields = fields(&namespace());
    let limit = fields.iter().find(|field| field.label == "limit").unwrap();
    let op = set_op(limit, "7").unwrap().unwrap();
    assert_eq!(op["path"], json!(["limit"]));
    assert_eq!(op["value"].as_f64(), Some(7.0));
    assert!(set_op(limit, "nope").is_err());
}

#[test]
fn collects_credential_references() {
    let namespaces = parse_describe(&json!({"namespaces": [{
        "ns": "web", "revision": 0, "value": {},
        "schema": {"refs": {
            "1": {"type": "string", "meta": {"role": "credential-ref", "default": "DEEPSEEK_API_KEY"}},
            "2": {"type": "string", "meta": {}}
        }}
    }]})).unwrap();
    assert_eq!(credential_refs(&namespaces), ["DEEPSEEK_API_KEY"]);
}

#[test]
fn provider_tied_refs_cover_pi_ai_routes_and_deepseek_official() {
    let namespaces = parse_describe(&json!({"namespaces": [
        {
            "ns": "llm-pi-ai", "revision": 0,
            "value": {"providers": {"moonshotai": {"apiKeyEnv": "MOONSHOT_API_KEY"}}},
            "schema": {"refs": {
                "1": {"type": "string", "meta": {"role": "credential-ref", "default": "MOONSHOT_API_KEY"}}
            }}
        },
        {
            "ns": "llm-deepseek", "revision": 0,
            "value": {"apiKeyEnv": "DEEPSEEK_API_KEY"},
            "schema": {"refs": {
                "1": {"type": "string", "meta": {"role": "credential-ref", "default": "DEEPSEEK_API_KEY"}}
            }}
        },
        {
            "ns": "web-search", "revision": 0, "value": {},
            "schema": {"refs": {
                "1": {"type": "string", "meta": {"role": "credential-ref", "default": "SEARCH_API_KEY"}}
            }}
        }
    ]})).unwrap();
    assert_eq!(
        credential_ref_for_provider(&namespaces, "moonshotai").as_deref(),
        Some("MOONSHOT_API_KEY")
    );
    assert_eq!(
        credential_ref_for_provider(&namespaces, "deepseek-official").as_deref(),
        Some("DEEPSEEK_API_KEY")
    );
    assert_eq!(credential_ref_for_provider(&namespaces, "groq"), None);
    let tied = provider_tied_refs(&namespaces);
    assert!(tied.contains("MOONSHOT_API_KEY"));
    assert!(tied.contains("DEEPSEEK_API_KEY"));
    assert!(
        !tied.contains("SEARCH_API_KEY"),
        "untied refs stay in Extensions"
    );
}

#[test]
fn deepseek_official_ref_falls_back_to_the_schema_default() {
    let namespaces = parse_describe(&json!({"namespaces": [{
        "ns": "llm-deepseek", "revision": 0, "value": {},
        "schema": {"refs": {
            "1": {"type": "string", "meta": {"role": "credential-ref", "default": "DEEPSEEK_API_KEY"}}
        }}
    }]})).unwrap();
    assert_eq!(
        credential_ref_for_provider(&namespaces, "deepseek-official").as_deref(),
        Some("DEEPSEEK_API_KEY")
    );
}
#[test]
fn parses_namespaces_and_secrets() {
    let value = json!({"namespaces": [{
        "ns": "demo", "revision": 2, "value": {"token": null},
        "secrets": [{"path": ["token"], "set": true}],
        "schema": envelope()
    }]});
    let rows = parse_describe(&value).unwrap();
    assert_eq!(rows[0].revision, 2);
    assert!(rows[0].secrets[0].set);
}

#[test]
fn resolves_numeric_schema_references() {
    let namespace = SettingsNamespace {
        ns: "demo".into(),
        revision: 0,
        value: json!({"enabled": true}),
        base: json!({"enabled": false}),
        user: None,
        secrets: vec![],
        schema: json!({
            "uid": 2,
            "refs": {
                "1": {"type": "boolean"},
                "2": {"type": "object", "dict": {"enabled": 1}}
            }
        }),
    };
    let fields = fields(&namespace);
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].kind, FieldKind::Boolean);
}

#[test]
fn subagent_value_reads_routes_and_skips_malformed_rows() {
    let namespace = SettingsNamespace {
        ns: SUBAGENT_MODEL_SELECTION_NS.into(),
        revision: 7,
        value: json!({
            "enabled": true,
            "allowedModels": [
                {"provider": "deepseek-official", "model": "deepseek-v4-pro"},
                {"provider": "", "model": "x"},
                {"model": "orphan"}
            ],
            "defaultModel": {"provider": "deepseek-official", "model": "deepseek-v4-pro"}
        }),
        base: json!({}),
        user: None,
        secrets: vec![],
        schema: json!({}),
    };
    let (enabled, allowed, default) = subagent_value(&namespace);
    assert!(enabled);
    assert_eq!(allowed.len(), 1);
    assert_eq!(allowed[0].model, "deepseek-v4-pro");
    assert_eq!(default, allowed.first().cloned());
    assert!(subagent_namespace(&[namespace]).is_some());
}

#[test]
fn subagent_toggle_and_default_follow_the_allowed_list() {
    let pro = ModelRoute {
        provider: "p".into(),
        model: "pro".into(),
    };
    let flash = ModelRoute {
        provider: "p".into(),
        model: "flash".into(),
    };
    let allowed = subagent_toggle(&[], &pro);
    assert_eq!(allowed, vec![pro.clone()]);
    let allowed = subagent_toggle(&allowed, &flash);
    assert_eq!(
        subagent_default_after(&allowed, &Some(pro.clone())),
        Some(pro.clone())
    );
    let allowed = subagent_toggle(&allowed, &pro);
    assert_eq!(subagent_default_after(&allowed, &Some(pro)), Some(flash));
}

#[test]
fn overridden_is_user_presence_even_when_value_equals_base() {
    let namespace = namespace();
    assert!(overridden(&namespace, &["mode".into()]));
    assert!(overridden(&namespace, &["nested".into(), "name".into()]));
    assert!(!overridden(&namespace, &["limit".into()]));
    assert!(!overridden(
        &namespace,
        &["nested".into(), "missing".into()]
    ));
    let fields = fields(&namespace);
    let mode = fields.iter().find(|field| field.path == ["mode"]).unwrap();
    assert!(mode.overridden);
    assert_eq!(mode.base_value, json!("two"));
    let limit = fields.iter().find(|field| field.path == ["limit"]).unwrap();
    assert!(!limit.overridden);
    let mut array_ns = namespace.clone();
    array_ns.user = Some(json!({"items": [10, 20]}));
    assert!(overridden(&array_ns, &["items".into(), "1".into()]));
    assert!(!overridden(&array_ns, &["items".into(), "2".into()]));
}

#[test]
fn parse_describe_carries_base_and_user_layers() {
    let rows = parse_describe(&json!({"namespaces": [{
        "ns": "demo", "revision": 1, "value": {"mode": "one"},
        "base": {"mode": "two"}, "user": {"mode": "one"},
        "schema": envelope()
    }]}))
    .unwrap();
    assert_eq!(rows[0].base, json!({"mode": "two"}));
    assert_eq!(rows[0].user, Some(json!({"mode": "one"})));
}

#[test]
fn staged_reset_emits_exactly_one_unset_before_sets() {
    let namespace = namespace();
    let fields = fields(&namespace);
    let mode = fields.iter().find(|field| field.path == ["mode"]).unwrap();
    assert_eq!(
        unset_op(mode),
        Some(json!({"op": "unset", "path": ["mode"]}))
    );
    let mut drafts = std::collections::BTreeMap::new();
    drafts.insert(mode.key.clone(), "two".to_string());
    drafts.insert("demo:limit".to_string(), "9".to_string());
    let resets = std::collections::BTreeSet::from([mode.key.clone()]);
    let ops = save_ops(&namespace, &drafts, &resets).unwrap();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0], json!({"op": "unset", "path": ["mode"]}));
    assert_eq!(ops[1]["op"], json!("set"));
    assert_eq!(ops[1]["path"], json!(["limit"]));
}

#[test]
fn secret_fields_are_never_unset() {
    let mut namespace = namespace();
    namespace.secrets = vec![SecretSlot {
        path: vec!["mode".into()],
        set: true,
    }];
    namespace.user = Some(json!({"mode": "one"}));
    let fields = fields(&namespace);
    let mode = fields.iter().find(|field| field.path == ["mode"]).unwrap();
    assert!(mode.secret);
    assert!(!mode.overridden);
    assert_eq!(unset_op(mode), None);
    let resets = std::collections::BTreeSet::from([mode.key.clone()]);
    let drafts = std::collections::BTreeMap::from([(mode.key.clone(), "two".to_string())]);
    let ops = save_ops(&namespace, &drafts, &resets).unwrap();
    assert!(ops.iter().all(|op| op["op"] != json!("unset")));
}

#[test]
fn subagent_validate_and_ops_mirror_the_host_setting() {
    let route = ModelRoute {
        provider: "p".into(),
        model: "m".into(),
    };
    assert!(subagent_validate(true, &[]).is_err());
    assert!(subagent_validate(false, &[]).is_ok());
    assert!(subagent_validate(true, std::slice::from_ref(&route)).is_ok());
    let ops = subagent_ops(true, std::slice::from_ref(&route), &Some(route.clone()));
    assert_eq!(
        ops[0],
        json!({"op": "set", "path": ["enabled"], "value": true})
    );
    assert_eq!(ops[2]["value"], json!({"provider": "p", "model": "m"}));
    let ops = subagent_ops(false, &[], &None);
    assert_eq!(ops[2], json!({"op": "unset", "path": ["defaultModel"]}));
}
