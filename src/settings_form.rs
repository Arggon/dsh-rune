//! Host settings descriptors projected into a native form model.

use serde_json::{Map, Value, json};

mod coverage;
mod general;
mod permission;
mod reset;

pub use coverage::*;
pub use general::*;
pub use permission::*;
pub use reset::*;

/// One redacted settings namespace from `settings/describe`.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsNamespace {
    /// Profile entry id.
    pub ns: String,
    /// Monotonic revision a write must name.
    pub revision: u64,
    /// Redacted resolved value.
    pub value: Value,
    /// Redacted composition base layer with defaults resolved.
    pub base: Value,
    /// Redacted raw user section; a field present here is user-overridden.
    pub user: Option<Value>,
    /// Schema-declared secret slots.
    pub secrets: Vec<SecretSlot>,
    /// Serialized schemastery envelope.
    pub schema: Value,
}

/// One schema-declared secret position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretSlot {
    /// Path from the section root.
    pub path: Vec<String>,
    /// Whether the slot currently holds a value.
    pub set: bool,
}

/// The control a field renders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    /// Free text.
    Text,
    /// Numeric text.
    Number,
    /// Boolean toggle.
    Boolean,
    /// One of a fixed set of strings.
    Enum(Vec<String>),
    /// JSON object or array rendered as text.
    Json,
}

/// One editable leaf of a namespace.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsField {
    /// Stable key (`ns` plus path).
    pub key: String,
    /// Path from the section root.
    pub path: Vec<String>,
    /// Display label.
    pub label: String,
    /// Schema description.
    pub description: Option<String>,
    /// Control to render.
    pub kind: FieldKind,
    /// Current resolved value.
    pub value: Value,
    /// Whether this is a write-only secret slot.
    pub secret: bool,
    /// Whether a secret currently holds a value.
    pub secret_set: bool,
    /// Whether the schema requires the field.
    pub required: bool,
    /// Whether the raw user layer carries this field (presence, not value inequality).
    pub overridden: bool,
    /// Composition base value a staged reset reverts the draft to.
    pub base_value: Value,
}

/// Parse a `settings/describe` result.
pub fn parse_describe(value: &Value) -> Result<Vec<SettingsNamespace>, String> {
    let rows = value
        .get("namespaces")
        .and_then(Value::as_array)
        .ok_or_else(|| "settings/describe returned no namespaces array".to_string())?;
    let mut namespaces = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(ns) = row.get("ns").and_then(Value::as_str) else {
            continue;
        };
        let Some(revision) = row.get("revision").and_then(Value::as_u64) else {
            continue;
        };
        let secrets = row
            .get("secrets")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| {
                        let path = item
                            .get("path")
                            .and_then(Value::as_array)?
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect::<Vec<_>>();
                        Some(SecretSlot {
                            path,
                            set: item.get("set").and_then(Value::as_bool).unwrap_or(false),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        namespaces.push(SettingsNamespace {
            ns: ns.to_string(),
            revision,
            value: row.get("value").cloned().unwrap_or(Value::Null),
            base: row.get("base").cloned().unwrap_or(Value::Null),
            user: row.get("user").cloned(),
            secrets,
            schema: row.get("schema").cloned().unwrap_or(Value::Null),
        });
    }
    Ok(namespaces)
}

/// Parse one namespace returned by `settings/mutate` or `settings/update`.
pub fn parse_namespace(value: &Value) -> Option<SettingsNamespace> {
    parse_describe(&json!({ "namespaces": [value] }))
        .ok()?
        .into_iter()
        .next()
}

/// Flatten one namespace schema into editable leaves.
pub fn fields(namespace: &SettingsNamespace) -> Vec<SettingsField> {
    let Some(refs) = namespace.schema.get("refs").and_then(Value::as_object) else {
        return Vec::new();
    };
    let Some(root) = schema_root(&namespace.schema, refs) else {
        return Vec::new();
    };
    let mut fields = Vec::new();
    walk_object(root, refs, &namespace.value, &[], namespace, &mut fields);
    fields
}

fn schema_root<'a>(schema: &'a Value, refs: &'a Map<String, Value>) -> Option<&'a Value> {
    let uid = schema.get("uid")?.as_u64()?.to_string();
    refs.get(&uid)
}

fn resolve<'a>(node: &'a Value, refs: &'a Map<String, Value>) -> &'a Value {
    match node.as_u64() {
        Some(uid) => refs.get(&uid.to_string()).unwrap_or(&Value::Null),
        None => node,
    }
}

fn walk_object(
    node: &Value,
    refs: &Map<String, Value>,
    value: &Value,
    path: &[String],
    namespace: &SettingsNamespace,
    out: &mut Vec<SettingsField>,
) {
    let Some(dict) = node.get("dict").and_then(Value::as_object) else {
        return;
    };
    for (key, child) in dict {
        let child = resolve(child, refs);
        let mut field_path = path.to_vec();
        field_path.push(key.clone());
        let child_value = lookup(value, &field_path).unwrap_or(&Value::Null);
        if child.get("type").and_then(Value::as_str) == Some("object")
            && child.get("dict").and_then(Value::as_object).is_some_and(|dict| !dict.is_empty())
        {
            walk_object(child, refs, value, &field_path, namespace, out);
            continue;
        }
        let secret_set = namespace
            .secrets
            .iter()
            .find(|secret| secret.path == field_path)
            .map(|secret| secret.set);
        let secret = secret_set.is_some();
        let base_value = lookup(&namespace.base, &field_path)
            .cloned()
            .unwrap_or_else(|| child_value.clone());
        let field_overridden = !secret && overridden(namespace, &field_path);
        out.push(SettingsField {
            key: format!("{}:{}", namespace.ns, field_path.join(".")),
            path: field_path,
            label: key.clone(),
            description: child
                .get("meta")
                .and_then(|meta| meta.get("description"))
                .and_then(Value::as_str)
                .map(str::to_string),
            kind: kind_of(child, refs),
            value: child_value.clone(),
            secret,
            secret_set: secret_set.unwrap_or(false),
            required: child
                .get("meta")
                .and_then(|meta| meta.get("required"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            overridden: field_overridden,
            base_value,
        });
    }
}

fn kind_of(node: &Value, refs: &Map<String, Value>) -> FieldKind {
    match node.get("type").and_then(Value::as_str) {
        Some("string") => FieldKind::Text,
        Some("number") => FieldKind::Number,
        Some("boolean") => FieldKind::Boolean,
        Some("union") => {
            let options = node
                .get("list")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| {
                            resolve(item, refs).get("value").and_then(Value::as_str)
                        })
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if options.is_empty() {
                FieldKind::Json
            } else {
                FieldKind::Enum(options)
            }
        }
        _ => FieldKind::Json,
    }
}

fn lookup<'a>(value: &'a Value, path: &[String]) -> Option<&'a Value> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current)
}

/// Render a value as the initial editor text.
pub fn edit_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Build a path-addressed set operation from a field draft.
pub fn set_op(field: &SettingsField, text: &str) -> Result<Option<Value>, String> {
    if field.secret && text.is_empty() {
        return Ok(None);
    }
    let value = match field.kind {
        FieldKind::Text => Value::String(text.to_string()),
        FieldKind::Number => {
            let number = text
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("{} requires a number", field.label))?;
            serde_json::Number::from_f64(number)
                .map(Value::Number)
                .ok_or_else(|| format!("{} requires a finite number", field.label))?
        }
        FieldKind::Boolean => Value::Bool(text == "true"),
        FieldKind::Enum(_) => Value::String(text.to_string()),
        FieldKind::Json => serde_json::from_str(text)
            .map_err(|error| format!("{} is not valid JSON: {error}", field.label))?,
    };
    let mut op = Map::new();
    op.insert("op".into(), Value::String("set".into()));
    op.insert(
        "path".into(),
        Value::Array(
            field
                .path
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    op.insert("value".into(), value);
    Ok(Some(Value::Object(op)))
}

/// Collect credential references declared by the settings schemas.
///
/// A `credential-ref` schema node names the environment-like key its value
/// resolves from; the default is the reference a configuration surface
/// should offer to write.
pub fn credential_refs(namespaces: &[SettingsNamespace]) -> Vec<String> {
    let mut refs = std::collections::BTreeSet::new();
    for namespace in namespaces {
        let Some(schema_refs) = namespace.schema.get("refs").and_then(Value::as_object) else {
            continue;
        };
        for node in schema_refs.values() {
            if node
                .get("meta")
                .and_then(|meta| meta.get("role"))
                .and_then(Value::as_str)
                != Some("credential-ref")
            {
                continue;
            }
            if let Some(reference) = node
                .get("meta")
                .and_then(|meta| meta.get("default"))
                .and_then(Value::as_str)
            {
                refs.insert(reference.to_string());
            }
        }
    }
    refs.into_iter().collect()
}



/// Settings namespace id of the pi-ai adapter, whose `providers` dict
/// holds one credential reference per route.
pub const PI_AI_NAMESPACE: &str = "llm-pi-ai";
/// Settings namespace id of the DeepSeek API-key adapter.
pub const DEEPSEEK_NAMESPACE: &str = "llm-deepseek";
/// Route id of the DeepSeek API-key adapter's provider.
pub const DEEPSEEK_OFFICIAL_PROVIDER: &str = "deepseek-official";

/// The `apiKeyEnv` string at `providers.<route>` in one of a namespace's
/// layers (resolved value first, then the user layer, then the base).
fn pi_ai_ref_in(namespace: &SettingsNamespace, provider: &str) -> Option<String> {
    let layers = [&namespace.value, namespace.user.as_ref().unwrap_or(&Value::Null), &namespace.base];
    layers.iter().find_map(|layer| {
        layer
            .get("providers")
            .and_then(|providers| providers.get(provider))
            .and_then(|route| route.get("apiKeyEnv"))
            .and_then(Value::as_str)
            .filter(|reference| !reference.is_empty())
            .map(str::to_string)
    })
}

/// The credential reference tied to one provider route, when the
/// settings describe data names one: a pi-ai route's `apiKeyEnv`, or the
/// DeepSeek official route's reference (its resolved `apiKeyEnv`, else
/// the schema-declared credential-ref default).
pub fn credential_ref_for_provider(namespaces: &[SettingsNamespace], provider: &str) -> Option<String> {
    if provider == DEEPSEEK_OFFICIAL_PROVIDER {
        let deepseek = namespaces.iter().find(|ns| ns.ns == DEEPSEEK_NAMESPACE)?;
        if let Some(reference) = deepseek
            .value
            .get("apiKeyEnv")
            .and_then(Value::as_str)
            .filter(|reference| !reference.is_empty())
        {
            return Some(reference.to_string());
        }
        return credential_refs(std::slice::from_ref(deepseek)).into_iter().next();
    }
    let pi_ai = namespaces.iter().find(|ns| ns.ns == PI_AI_NAMESPACE)?;
    pi_ai_ref_in(pi_ai, provider)
}

/// Every credential reference tied to a provider route: each pi-ai
/// route's `apiKeyEnv` plus the DeepSeek official reference. These move
/// to the provider detail page in Settings > Models; untied references
/// stay in the Extensions API keys group.
pub fn provider_tied_refs(namespaces: &[SettingsNamespace]) -> std::collections::BTreeSet<String> {
    let mut refs = std::collections::BTreeSet::new();
    if let Some(reference) = credential_ref_for_provider(namespaces, DEEPSEEK_OFFICIAL_PROVIDER) {
        refs.insert(reference);
    }
    if let Some(pi_ai) = namespaces.iter().find(|ns| ns.ns == PI_AI_NAMESPACE) {
        for layer in [&pi_ai.value, &pi_ai.base] {
            if let Some(routes) = layer.get("providers").and_then(Value::as_object) {
                for route in routes.keys() {
                    if let Some(reference) = pi_ai_ref_in(pi_ai, route) {
                        refs.insert(reference);
                    }
                }
            }
        }
    }
    refs
}
/// Settings namespace that authorizes model-selected subagent delegation.
pub const SUBAGENT_MODEL_SELECTION_NS: &str = "subagent-model-selection-settings";

/// One provider and model route a subagent delegation may run on.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelRoute {
    /// Provider id.
    pub provider: String,
    /// Model id within the provider.
    pub model: String,
}

impl ModelRoute {
    /// The route as its settings wire object.
    pub fn to_json(&self) -> Value {
        json!({"provider": self.provider, "model": self.model})
    }
}

fn model_route(value: &Value) -> Option<ModelRoute> {
    let provider = value.get("provider")?.as_str()?;
    let model = value.get("model")?.as_str()?;
    if provider.is_empty() || model.is_empty() {
        return None;
    }
    Some(ModelRoute { provider: provider.to_string(), model: model.to_string() })
}

/// The subagent model selection namespace in a described set, when mounted.
pub fn subagent_namespace(namespaces: &[SettingsNamespace]) -> Option<&SettingsNamespace> {
    namespaces.iter().find(|row| row.ns == SUBAGENT_MODEL_SELECTION_NS)
}

/// Read enabled, allowed routes, and default route from the namespace value.
pub fn subagent_value(namespace: &SettingsNamespace) -> (bool, Vec<ModelRoute>, Option<ModelRoute>) {
    let enabled = namespace.value.get("enabled").and_then(Value::as_bool).unwrap_or(false);
    let allowed = namespace
        .value
        .get("allowedModels")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(model_route).collect())
        .unwrap_or_default();
    let default = namespace.value.get("defaultModel").and_then(model_route);
    (enabled, allowed, default)
}

/// The allowed list with one route toggled in or out, preserving order.
pub fn subagent_toggle(allowed: &[ModelRoute], route: &ModelRoute) -> Vec<ModelRoute> {
    if allowed.contains(route) {
        allowed.iter().filter(|candidate| *candidate != route).cloned().collect()
    } else {
        let mut next = allowed.to_vec();
        next.push(route.clone());
        next
    }
}

/// The default route after an edit: the kept default when still allowed, else the first allowed route.
pub fn subagent_default_after(allowed: &[ModelRoute], default: &Option<ModelRoute>) -> Option<ModelRoute> {
    match default {
        Some(route) if allowed.contains(route) => Some(route.clone()),
        _ => allowed.first().cloned(),
    }
}

/// Refuse an enabled selection with no allowed route, mirroring the host setting validation.
pub fn subagent_validate(enabled: bool, allowed: &[ModelRoute]) -> Result<(), String> {
    if enabled && allowed.is_empty() {
        return Err("Enable at least one allowed model before turning subagent model selection on.".to_string());
    }
    Ok(())
}

/// Path operations that write one subagent model selection state.
pub fn subagent_ops(enabled: bool, allowed: &[ModelRoute], default: &Option<ModelRoute>) -> Vec<Value> {
    let mut ops = vec![
        json!({"op": "set", "path": ["enabled"], "value": enabled}),
        json!({"op": "set", "path": ["allowedModels"], "value": allowed.iter().map(ModelRoute::to_json).collect::<Vec<_>>() }),
    ];
    match default {
        Some(route) => ops.push(json!({"op": "set", "path": ["defaultModel"], "value": route.to_json()})),
        None => ops.push(json!({"op": "unset", "path": ["defaultModel"]})),
    }
    ops
}
#[cfg(test)]
mod tests {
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
        let name = fields.iter().find(|field| field.path == ["nested", "name"]).unwrap();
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
        assert!(!tied.contains("SEARCH_API_KEY"), "untied refs stay in Extensions");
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
        let pro = ModelRoute { provider: "p".into(), model: "pro".into() };
        let flash = ModelRoute { provider: "p".into(), model: "flash".into() };
        let allowed = subagent_toggle(&[], &pro);
        assert_eq!(allowed, vec![pro.clone()]);
        let allowed = subagent_toggle(&allowed, &flash);
        assert_eq!(subagent_default_after(&allowed, &Some(pro.clone())), Some(pro.clone()));
        let allowed = subagent_toggle(&allowed, &pro);
        assert_eq!(subagent_default_after(&allowed, &Some(pro)), Some(flash));
    }

    #[test]
    fn overridden_is_user_presence_even_when_value_equals_base() {
        let namespace = namespace();
        assert!(overridden(&namespace, &["mode".into()]));
        assert!(overridden(&namespace, &["nested".into(), "name".into()]));
        assert!(!overridden(&namespace, &["limit".into()]));
        assert!(!overridden(&namespace, &["nested".into(), "missing".into()]));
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
        }]})).unwrap();
        assert_eq!(rows[0].base, json!({"mode": "two"}));
        assert_eq!(rows[0].user, Some(json!({"mode": "one"})));
    }

    #[test]
    fn staged_reset_emits_exactly_one_unset_before_sets() {
        let namespace = namespace();
        let fields = fields(&namespace);
        let mode = fields.iter().find(|field| field.path == ["mode"]).unwrap();
        assert_eq!(unset_op(mode), Some(json!({"op": "unset", "path": ["mode"]})));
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
        namespace.secrets = vec![SecretSlot { path: vec!["mode".into()], set: true }];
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
    fn subagent_validate_and_ops_mirror_the_host_setting() {        let route = ModelRoute { provider: "p".into(), model: "m".into() };        assert!(subagent_validate(true, &[]).is_err());
        assert!(subagent_validate(false, &[]).is_ok());
        assert!(subagent_validate(true, std::slice::from_ref(&route)).is_ok());
        let ops = subagent_ops(true, std::slice::from_ref(&route), &Some(route.clone()));
        assert_eq!(ops[0], json!({"op": "set", "path": ["enabled"], "value": true}));
        assert_eq!(ops[2]["value"], json!({"provider": "p", "model": "m"}));
        let ops = subagent_ops(false, &[], &None);
        assert_eq!(ops[2], json!({"op": "unset", "path": ["defaultModel"]}));
    }
}
