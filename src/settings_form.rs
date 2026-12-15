use serde_json::{Map, Value, json};

mod coverage;
mod general;
mod permission;
mod reset;

pub use coverage::*;
pub use general::*;
pub use permission::*;
pub use reset::*;

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsNamespace {
    pub ns: String,
    pub revision: u64,
    pub value: Value,
    pub base: Value,
    pub user: Option<Value>,
    pub secrets: Vec<SecretSlot>,
    pub schema: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecretSlot {
    pub path: Vec<String>,
    pub set: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Number,
    Boolean,
    Enum(Vec<String>),
    Json,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsField {
    pub key: String,
    pub path: Vec<String>,
    pub label: String,
    pub description: Option<String>,
    pub kind: FieldKind,
    pub value: Value,
    pub secret: bool,
    pub secret_set: bool,
    pub required: bool,
    pub overridden: bool,
    pub base_value: Value,
}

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

pub fn parse_namespace(value: &Value) -> Option<SettingsNamespace> {
    parse_describe(&json!({ "namespaces": [value] }))
        .ok()?
        .into_iter()
        .next()
}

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
            && child
                .get("dict")
                .and_then(Value::as_object)
                .is_some_and(|dict| !dict.is_empty())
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
                        .filter_map(|item| resolve(item, refs).get("value").and_then(Value::as_str))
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

pub fn edit_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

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
        Value::Array(field.path.iter().cloned().map(Value::String).collect()),
    );
    op.insert("value".into(), value);
    Ok(Some(Value::Object(op)))
}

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

pub const PI_AI_NAMESPACE: &str = "llm-pi-ai";
pub const DEEPSEEK_NAMESPACE: &str = "llm-deepseek";
pub const DEEPSEEK_OFFICIAL_PROVIDER: &str = "deepseek-official";

fn pi_ai_ref_in(namespace: &SettingsNamespace, provider: &str) -> Option<String> {
    let layers = [
        &namespace.value,
        namespace.user.as_ref().unwrap_or(&Value::Null),
        &namespace.base,
    ];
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

pub fn credential_ref_for_provider(
    namespaces: &[SettingsNamespace],
    provider: &str,
) -> Option<String> {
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
        return credential_refs(std::slice::from_ref(deepseek))
            .into_iter()
            .next();
    }
    let pi_ai = namespaces.iter().find(|ns| ns.ns == PI_AI_NAMESPACE)?;
    pi_ai_ref_in(pi_ai, provider)
}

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
pub const SUBAGENT_MODEL_SELECTION_NS: &str = "subagent-model-selection-settings";

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelRoute {
    pub provider: String,
    pub model: String,
}

impl ModelRoute {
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
    Some(ModelRoute {
        provider: provider.to_string(),
        model: model.to_string(),
    })
}

pub fn subagent_namespace(namespaces: &[SettingsNamespace]) -> Option<&SettingsNamespace> {
    namespaces
        .iter()
        .find(|row| row.ns == SUBAGENT_MODEL_SELECTION_NS)
}

pub fn subagent_value(
    namespace: &SettingsNamespace,
) -> (bool, Vec<ModelRoute>, Option<ModelRoute>) {
    let enabled = namespace
        .value
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let allowed = namespace
        .value
        .get("allowedModels")
        .and_then(Value::as_array)
        .map(|rows| rows.iter().filter_map(model_route).collect())
        .unwrap_or_default();
    let default = namespace.value.get("defaultModel").and_then(model_route);
    (enabled, allowed, default)
}

pub fn subagent_toggle(allowed: &[ModelRoute], route: &ModelRoute) -> Vec<ModelRoute> {
    if allowed.contains(route) {
        allowed
            .iter()
            .filter(|candidate| *candidate != route)
            .cloned()
            .collect()
    } else {
        let mut next = allowed.to_vec();
        next.push(route.clone());
        next
    }
}

pub fn subagent_default_after(
    allowed: &[ModelRoute],
    default: &Option<ModelRoute>,
) -> Option<ModelRoute> {
    match default {
        Some(route) if allowed.contains(route) => Some(route.clone()),
        _ => allowed.first().cloned(),
    }
}

pub fn subagent_validate(enabled: bool, allowed: &[ModelRoute]) -> Result<(), String> {
    if enabled && allowed.is_empty() {
        return Err(
            "Enable at least one allowed model before turning subagent model selection on."
                .to_string(),
        );
    }
    Ok(())
}

pub fn subagent_ops(
    enabled: bool,
    allowed: &[ModelRoute],
    default: &Option<ModelRoute>,
) -> Vec<Value> {
    let mut ops = vec![
        json!({"op": "set", "path": ["enabled"], "value": enabled}),
        json!({"op": "set", "path": ["allowedModels"], "value": allowed.iter().map(ModelRoute::to_json).collect::<Vec<_>>() }),
    ];
    match default {
        Some(route) => {
            ops.push(json!({"op": "set", "path": ["defaultModel"], "value": route.to_json()}))
        }
        None => ops.push(json!({"op": "unset", "path": ["defaultModel"]})),
    }
    ops
}
#[cfg(test)]
mod tests;
