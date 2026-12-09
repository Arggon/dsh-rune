//! Host-management records returned by the SDK `plugins/*` and `connectors/*` methods.

use serde_json::Value;

/// One live loader entry returned by `plugins/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkPlugin {
    /// Loader entry identity used by `plugins/set-enabled`.
    pub id: String,
    /// Module specifier, matching the profile package name.
    pub module: String,
    /// Effective enablement.
    pub enabled: bool,
    /// Root fiber phase.
    pub phase: String,
    /// Why the entry cannot be patched, when reported.
    pub read_only: Option<String>,
    /// Startup diagnostic, when reported.
    pub diagnostic: Option<String>,
}

/// One managed MCP server returned by `connectors/list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdkConnector {
    /// Server key.
    pub name: String,
    /// Whether the entry still exists.
    pub configured: bool,
    /// Runtime connection state.
    pub state: String,
    /// Diagnostic detail, when reported.
    pub detail: Option<String>,
    /// Authorization phase, when an OAuth attempt exists.
    pub authorization: Option<String>,
    /// Authorization page, when waiting for the browser.
    pub url: Option<String>,
}

/// Parse the `plugins/list` result.
pub fn parse_plugins(value: &Value) -> Result<Vec<SdkPlugin>, String> {
    let rows = value
        .get("plugins")
        .and_then(Value::as_array)
        .ok_or_else(|| "plugins/list returned no plugins array".to_string())?;
    let mut plugins = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(id) = row.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(module) = row.get("moduleName").and_then(Value::as_str) else {
            continue;
        };
        plugins.push(SdkPlugin {
            id: id.to_string(),
            module: module.to_string(),
            enabled: row.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            phase: row
                .get("phase")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
            read_only: row
                .get("readOnlyReason")
                .and_then(Value::as_str)
                .map(str::to_string),
            diagnostic: row
                .get("diagnostic")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    Ok(plugins)
}

/// Parse the `connectors/list` result.
pub fn parse_connectors(value: &Value) -> Result<Vec<SdkConnector>, String> {
    let rows = value
        .get("connectors")
        .and_then(Value::as_array)
        .ok_or_else(|| "connectors/list returned no connectors array".to_string())?;
    let mut connectors = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(name) = row.get("name").and_then(Value::as_str) else {
            continue;
        };
        let authorization = row.get("authorization");
        connectors.push(SdkConnector {
            name: name.to_string(),
            configured: row
                .get("configured")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            state: row
                .get("state")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
            detail: row
                .get("detail")
                .and_then(Value::as_str)
                .map(str::to_string),
            authorization: authorization
                .and_then(|auth| auth.get("phase"))
                .and_then(Value::as_str)
                .map(str::to_string),
            url: authorization
                .and_then(|auth| auth.get("url"))
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    Ok(connectors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_plugin_rows() {
        let value = json!({"plugins": [
            {"id": "include:core", "moduleName": "@deepseek-ai/dsh-agent", "enabled": true, "phase": "active"},
            {"id": "x", "moduleName": "@deepseek-ai/x", "enabled": false, "phase": "failed",
             "readOnlyReason": "unaddressable", "diagnostic": "boom"}
        ]});
        let plugins = parse_plugins(&value).unwrap();
        assert_eq!(plugins.len(), 2);
        assert_eq!(plugins[0].phase, "active");
        assert_eq!(plugins[1].read_only.as_deref(), Some("unaddressable"));
        assert_eq!(plugins[1].diagnostic.as_deref(), Some("boom"));
    }

    #[test]
    fn parses_connector_authorization() {
        let value = json!({"connectors": [
            {"name": "github", "configured": true, "state": "connected"},
            {"name": "linear", "configured": true, "state": "waiting-authorization",
             "detail": "no grant", "authorization": {"phase": "waiting-browser", "url": "https://example.test/auth"}}
        ]});
        let connectors = parse_connectors(&value).unwrap();
        assert_eq!(connectors[0].state, "connected");
        assert_eq!(connectors[1].authorization.as_deref(), Some("waiting-browser"));
        assert_eq!(connectors[1].url.as_deref(), Some("https://example.test/auth"));
    }

    #[test]
    fn rejects_missing_arrays() {
        assert!(parse_plugins(&json!({})).is_err());
        assert!(parse_connectors(&json!({})).is_err());
    }
}
