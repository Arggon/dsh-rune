use super::*;

/// Read the Host workspace store from `<home>/storages/workspace.json`.
///
/// Returns the workspaces in the store's global order. A missing, unreadable,
/// or malformed file yields an empty list, and rows without a stored path are
/// skipped.
pub fn read_workspaces(home: &Path) -> Vec<Workspace> {
    let Some(value) = read_state_file(&home.join("storages").join("workspace.json")) else {
        return Vec::new();
    };
    if !unit_matches(&value, "workspace", &[2]) {
        return Vec::new();
    }
    let Some(global) = value.get("global") else {
        return Vec::new();
    };
    let Some(ids) = global.get("workspaceIds").and_then(Value::as_array) else {
        return Vec::new();
    };
    let Some(table) = value
        .get("tables")
        .and_then(|tables| tables.get("workspaces"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let default_id = global.get("defaultWorkspaceId").and_then(Value::as_str);
    let mut workspaces = Vec::new();
    for id in ids.iter().filter_map(Value::as_str).take(MAX_WORKSPACES) {
        let Some(row) = table.get(id) else {
            continue;
        };
        let Some(path) = row.get("path").and_then(Value::as_str) else {
            continue;
        };
        let title = row
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| !title.is_empty())
            .map_or_else(|| directory_name(path), str::to_owned);
        let session_ids = row
            .get("sessionIds")
            .and_then(Value::as_array)
            .map(|ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .take(MAX_SESSIONS)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        workspaces.push(Workspace {
            id: id.to_owned(),
            title,
            path: path.to_owned(),
            session_ids,
            is_default: default_id == Some(id),
        });
    }
    workspaces
}

/// Add one directory to the Host workspace store.
///
/// The store is written atomically with a new workspace id appended to the
/// global order. Existing tables, sessions, and the default workspace are
/// preserved.
pub fn create_workspace(home: &Path, path: &Path, title: &str) -> Result<Workspace, String> {
    let file = home.join("storages").join("workspace.json");
    let mut value = read_state_file(&file).ok_or_else(|| "workspace store is unavailable".to_string())?;
    if !unit_matches(&value, "workspace", &[2]) {
        return Err("workspace store has an unsupported format".to_string());
    }
    let path = path
        .canonicalize()
        .map_err(|_| "directory is unavailable".to_string())?;
    if !path.is_dir() {
        return Err("not a directory".to_string());
    }
    let path_text = path.display().to_string();
    let title = if title.trim().is_empty() {
        directory_name(&path_text)
    } else {
        title.trim().to_string()
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let id = format!("workspace-{nanos:032x}");
    let tables = value
        .get_mut("tables")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace store has no tables".to_string())?;
    let workspaces = tables
        .entry("workspaces")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    let rows = workspaces
        .as_object_mut()
        .ok_or_else(|| "workspace store has malformed tables".to_string())?;
    rows.insert(
        id.clone(),
        serde_json::json!({
            "path": path_text,
            "title": title,
            "sessionIds": [],
        }),
    );
    let global = value
        .get_mut("global")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace store has no global order".to_string())?;
    let ids = global
        .entry("workspaceIds")
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(ids) = ids.as_array_mut() else {
        return Err("workspace order is malformed".to_string());
    };
    ids.push(Value::String(id.clone()));
    write_state_file(&file, &value)?;
    Ok(Workspace {
        id,
        title,
        path: path.display().to_string(),
        session_ids: Vec::new(),
        is_default: false,
    })
}

/// Replace one store file after serializing it.

/// Rename one workspace in the Host store.
pub fn rename_workspace(home: &Path, id: &str, title: &str) -> Result<(), String> {
    let file = home.join("storages").join("workspace.json");
    let mut value = read_state_file(&file).ok_or_else(|| "workspace store is unavailable".to_string())?;
    if !unit_matches(&value, "workspace", &[2]) {
        return Err("workspace store has an unsupported format".to_string());
    }
    let title = title.trim();
    if title.is_empty() {
        return Err("a workspace needs a title".to_string());
    }
    let row = value
        .pointer_mut("/tables/workspaces")
        .and_then(Value::as_object_mut)
        .and_then(|rows| rows.get_mut(id))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace not found".to_string())?;
    row.insert("title".to_string(), Value::String(title.to_string()));
    write_state_file(&file, &value)
}

/// Remove one workspace from the Host store and its global order.
pub fn delete_workspace(home: &Path, id: &str) -> Result<(), String> {
    let file = home.join("storages").join("workspace.json");
    let mut value = read_state_file(&file).ok_or_else(|| "workspace store is unavailable".to_string())?;
    if !unit_matches(&value, "workspace", &[2]) {
        return Err("workspace store has an unsupported format".to_string());
    }
    let rows = value
        .pointer_mut("/tables/workspaces")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| "workspace store has malformed tables".to_string())?;
    if rows.remove(id).is_none() {
        return Err("workspace not found".to_string());
    }
    if let Some(global) = value.get_mut("global").and_then(Value::as_object_mut) {
        if let Some(ids) = global.get_mut("workspaceIds").and_then(Value::as_array_mut) {
            ids.retain(|candidate| candidate.as_str() != Some(id));
        }
        if global.get("defaultWorkspaceId").and_then(Value::as_str) == Some(id) {
            global.insert("defaultWorkspaceId".to_string(), Value::Null);
        }
    }
    write_state_file(&file, &value)
}
