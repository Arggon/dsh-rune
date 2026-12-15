use serde_json::{Map, Value};

use super::{SettingsField, SettingsNamespace, edit_text, fields, set_op};

pub fn overridden(namespace: &SettingsNamespace, path: &[String]) -> bool {
    let Some(mut current) = namespace.user.as_ref() else {
        return false;
    };
    for key in path {
        let next = match current {
            Value::Object(map) => map.get(key),
            Value::Array(items) => key.parse::<usize>().ok().and_then(|index| items.get(index)),
            _ => None,
        };
        match next {
            Some(value) => current = value,
            None => return false,
        }
    }
    true
}

pub fn unset_op(field: &SettingsField) -> Option<Value> {
    if field.secret {
        return None;
    }
    let mut op = Map::new();
    op.insert("op".into(), Value::String("unset".into()));
    op.insert(
        "path".into(),
        Value::Array(field.path.iter().cloned().map(Value::String).collect()),
    );
    Some(Value::Object(op))
}

pub fn save_ops(
    namespace: &SettingsNamespace,
    drafts: &std::collections::BTreeMap<String, String>,
    resets: &std::collections::BTreeSet<String>,
) -> Result<Vec<Value>, String> {
    let fields = fields(namespace);
    let mut ops = Vec::new();
    for field in &fields {
        if resets.contains(&field.key)
            && let Some(op) = unset_op(field)
        {
            ops.push(op);
        }
    }
    for field in &fields {
        if resets.contains(&field.key) && !field.secret {
            continue;
        }
        let Some(draft) = drafts.get(&field.key) else {
            continue;
        };
        if !field.secret && *draft == edit_text(&field.value) {
            continue;
        }
        if let Some(op) = set_op(field, draft)? {
            ops.push(op);
        }
    }
    Ok(ops)
}
