use super::*;

use super::connector_parse::parse_block_lines;

pub fn has_entry(text: &str, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    text.lines()
        .any(|line| entry_scalar(line).is_some_and(|value| value == id))
}

pub fn append_plugin_override(
    text: &str,
    id: &str,
    package: &str,
    enabled: bool,
) -> Result<String, String> {
    validate_token("plugin id", id)?;
    validate_token("package name", package)?;
    if has_entry(text, id) {
        return Err(duplicate_message(id));
    }
    let entry = format!(
        "- id: {}\n  name: {}\n  disabled: {}",
        yaml_scalar(id),
        yaml_scalar(package),
        if enabled { "false" } else { "true" }
    );
    Ok(append_entry(text, &entry))
}

pub fn set_plugin_entry_enabled(
    text: &str,
    id: &str,
    package: &str,
    enabled: bool,
) -> Result<String, String> {
    validate_token("plugin id", id)?;
    validate_token("package name", package)?;
    let lines: Vec<&str> = text.lines().collect();
    let Some((start, end)) = connector_block_range(&lines, id) else {
        return append_plugin_override(text, id, package, enabled);
    };
    let mut block: Vec<String> = lines[start..end]
        .iter()
        .map(|line| line.to_string())
        .collect();
    let disabled_at = block
        .iter()
        .position(|line| line.trim_start().starts_with("disabled:"));
    let value = if enabled { "false" } else { "true" };
    match disabled_at {
        Some(at) => {
            let indent_len = block[at].len() - block[at].trim_start().len();
            block[at] = format!("{}disabled: {value}", " ".repeat(indent_len));
        }
        None => {
            let name_at = block
                .iter()
                .position(|line| line.trim_start().starts_with("name:"));
            let at = name_at.map_or(block.len(), |index| index + 1);
            let indent = name_at.map_or_else(
                || "  ".to_string(),
                |index| {
                    let line = &block[index];
                    " ".repeat(line.len() - line.trim_start().len())
                },
            );
            block.insert(at, format!("{indent}disabled: {value}"));
        }
    }
    let replacement: Vec<&str> = block.iter().map(String::as_str).collect();
    Ok(splice_block(text, (start, end), &replacement))
}

pub fn preset_plugins_problem(text: &str) -> Result<(), String> {
    if text.contains('\t') {
        return Err(
            "The plugins list contains a tab; YAML indentation must use spaces".to_string(),
        );
    }
    if text.chars().any(|ch| ch.is_control() && ch != '\n') {
        return Err("The plugins list contains control characters".to_string());
    }
    let mut first_entry = false;
    let mut named = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !first_entry {
            first_entry = true;
            if !trimmed.starts_with("- ") && trimmed != "-" {
                return Err(
                    "The plugins list must start with a list entry such as `- name: <package>`"
                        .to_string(),
                );
            }
        }
        if trimmed.starts_with("- name:") || trimmed.starts_with("name:") {
            named = true;
        }
    }
    if !first_entry {
        return Err("The plugins list is empty".to_string());
    }
    if !named {
        return Err("The plugins list names no plugin row (`- name: <package>`)".to_string());
    }
    Ok(())
}

pub fn preset_override(text: &str, preset_id: &str, plugins_yaml: &str) -> Result<String, String> {
    validate_token("preset id", preset_id)?;
    preset_plugins_problem(plugins_yaml)?;
    let row_id = format!("preset-{preset_id}");
    let mut entry = format!(
        "- id: {}\n  name: '@deepseek-ai/dsh-agent-preset'\n  config:\n    id: {}\n    plugins:",
        yaml_scalar(&row_id),
        yaml_scalar(preset_id),
    );
    for line in plugins_yaml.trim_end().lines() {
        entry.push('\n');
        if !line.trim().is_empty() {
            entry.push_str("      ");
            entry.push_str(line);
        }
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines
        .iter()
        .position(|line| entry_scalar(line).is_some_and(|value| value == row_id))
    else {
        return Ok(append_entry(text, &entry));
    };
    let end = lines[start + 1..]
        .iter()
        .position(|line| line.starts_with("- "))
        .map_or(lines.len(), |offset| start + 1 + offset);
    let mut out = String::new();
    for line in &lines[..start] {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(entry.trim_end());
    out.push('\n');
    for line in &lines[end..] {
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectorSpec {
    pub server: String,
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    pub oauth_key: Option<String>,
    pub env: Vec<(String, String)>,
}

pub fn connector_entry(spec: &ConnectorSpec) -> Result<String, String> {
    if !valid_server(&spec.server) {
        return Err(
            "The server name must be 1-32 characters of A-Z, a-z, 0-9, '_' or '-'".to_owned(),
        );
    }
    let id = format!("mcp-{}", spec.server);
    let mut config = format!(
        "        serverName: {}\n        transport: {}",
        json_string(&spec.server),
        json_string(&spec.transport)
    );
    match spec.transport.as_str() {
        "stdio" => {
            let command = spec.command.as_deref().map(str::trim).unwrap_or_default();
            validate_label("the stdio command", command)?;
            config.push_str(&format!("\n        command: {}", json_string(command)));
            if !spec.args.is_empty() {
                for arg in &spec.args {
                    if arg.contains('\0') {
                        return Err("An argument contains a NUL byte".to_owned());
                    }
                }
                let args: Vec<String> = spec.args.iter().map(|arg| json_string(arg)).collect();
                config.push_str(&format!("\n        args: [{}]", args.join(", ")));
            }
            if !spec.env.is_empty() {
                config.push_str("\n        env:");
                for (key, value) in &spec.env {
                    if !valid_env_key(key) {
                        return Err(format!(
                            "The environment variable name {key:?} must start with a letter or '_' and contain only letters, digits, and '_'"
                        ));
                    }
                    if value.chars().any(char::is_control) {
                        return Err(format!(
                            "The value of environment variable {key:?} contains control characters"
                        ));
                    }
                    config.push_str(&format!(
                        "\n          {}: {}",
                        yaml_scalar(key),
                        json_string(value)
                    ));
                }
            }
        }
        "streamable-http" => {
            let url = spec.url.as_deref().map(str::trim).unwrap_or_default();
            validate_label("the streamable-http URL", url)?;
            if let Some(key) = spec
                .oauth_key
                .as_deref()
                .map(str::trim)
                .filter(|key| !key.is_empty())
            {
                validate_oauth_key(key)?;
                config.push_str(&format!(
                    "\n        oauth:\n          credentialKey: {}",
                    json_string(key)
                ));
            }
            config.push_str(&format!("\n        url: {}", json_string(url)));
        }
        other => {
            return Err(format!(
                "Unknown transport {other:?}; use \"stdio\" or \"streamable-http\""
            ));
        }
    }
    Ok(format!(
        "- insert:\n    - id: {}\n      name: {}\n      config:\n{config}",
        yaml_scalar(&id),
        yaml_scalar(MCP_MANAGER_SERVER_PACKAGE)
    ))
}

pub fn append_connector(text: &str, spec: &ConnectorSpec) -> Result<String, String> {
    let id = format!("mcp-{}", spec.server);
    if contains_entry(text, &id) {
        return Err(duplicate_message(&id));
    }
    let entry = connector_entry(spec)?;
    Ok(append_entry(text, &entry))
}

fn connector_block_range(lines: &[&str], id: &str) -> Option<(usize, usize)> {
    let id_line = lines.iter().position(|line| {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() > 6 {
            return false;
        }
        trimmed
            .strip_prefix("- id:")
            .and_then(|rest| rest.strip_prefix(' '))
            .and_then(scalar_value)
            .is_some_and(|value| value == id)
    })?;
    let start = if id_line > 0 && lines[id_line - 1].trim() == "- insert:" {
        id_line - 1
    } else {
        id_line
    };
    let mut end = id_line + 1;
    while end < lines.len() {
        let line = lines[end];
        if line.starts_with("- ") || line.starts_with('#') || line.trim().is_empty() {
            break;
        }
        end += 1;
    }
    Some((start, end))
}

fn splice_block(text: &str, range: (usize, usize), replacement: &[&str]) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for line in &lines[..range.0] {
        out.push_str(line);
        out.push('\n');
    }
    for line in replacement {
        out.push_str(line);
        out.push('\n');
    }
    for line in &lines[range.1..] {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn with_disabled(entry: &str, disabled: bool) -> String {
    if !disabled {
        return entry.to_string();
    }
    let mut lines: Vec<String> = entry.lines().map(str::to_string).collect();
    if let Some(at) = lines
        .iter()
        .position(|line| line.trim_start().starts_with("name:"))
    {
        lines.insert(at + 1, "      disabled: true".to_string());
    }
    lines.join("\n")
}

pub fn replace_connector(
    text: &str,
    original_server: &str,
    spec: &ConnectorSpec,
) -> Result<String, String> {
    if !valid_server(original_server) {
        return Err("The original server name is invalid".to_string());
    }
    let original_id = format!("mcp-{original_server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = connector_block_range(&lines, &original_id) else {
        return Err(format!(
            "The patch has no connector entry {original_id:?} to edit"
        ));
    };
    let (_, was_enabled) = parse_block_lines(&lines[range.0..range.1], original_server)?;
    let new_id = format!("mcp-{}", spec.server);
    if new_id != original_id && contains_entry(text, &new_id) {
        return Err(duplicate_message(&new_id));
    }
    let entry = with_disabled(&connector_entry(spec)?, !was_enabled);
    let replacement: Vec<&str> = entry.lines().collect();
    Ok(splice_block(text, range, &replacement))
}

pub fn remove_connector(text: &str, server: &str) -> Result<String, String> {
    if !valid_server(server) {
        return Err("The server name is invalid".to_string());
    }
    let id = format!("mcp-{server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = connector_block_range(&lines, &id) else {
        return Err(format!("The patch has no connector entry {id:?} to remove"));
    };
    Ok(splice_block(text, range, &[]))
}

pub fn set_connector_enabled(text: &str, server: &str, enabled: bool) -> Result<String, String> {
    if !valid_server(server) {
        return Err("The server name is invalid".to_string());
    }
    let id = format!("mcp-{server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some((start, end)) = connector_block_range(&lines, &id) else {
        return Err(format!("The patch has no connector entry {id:?} to update"));
    };
    let mut block: Vec<String> = lines[start..end]
        .iter()
        .map(|line| line.to_string())
        .collect();
    let disabled_at = block
        .iter()
        .position(|line| line.trim_start().starts_with("disabled:"));
    if enabled {
        if let Some(at) = disabled_at {
            block.remove(at);
        }
    } else {
        match disabled_at {
            Some(at) => block[at] = "      disabled: true".to_string(),
            None => {
                let at = block
                    .iter()
                    .position(|line| line.trim_start().starts_with("name:"))
                    .map_or(block.len(), |index| index + 1);
                block.insert(at, "      disabled: true".to_string());
            }
        }
    }
    let replacement: Vec<&str> = block.iter().map(String::as_str).collect();
    Ok(splice_block(text, (start, end), &replacement))
}

pub fn parse_connector_block(text: &str, server: &str) -> Result<(ConnectorSpec, bool), String> {
    if !valid_server(server) {
        return Err("The server name is invalid".to_string());
    }
    let id = format!("mcp-{server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some((start, end)) = connector_block_range(&lines, &id) else {
        return Err(format!("The patch has no connector entry {id:?} to edit"));
    };
    parse_block_lines(&lines[start..end], server)
}

pub(super) fn entry_scalar(line: &str) -> Option<String> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 2 {
        return None;
    }
    let rest = trimmed.strip_prefix("- id:")?;
    let rest = rest.strip_prefix(' ')?;
    scalar_value(rest)
}

pub(super) fn contains_entry(text: &str, id: &str) -> bool {
    text.lines().any(|line| {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() > 6 {
            return false;
        }
        let Some(rest) = trimmed.strip_prefix("- id:") else {
            return false;
        };
        let Some(rest) = rest.strip_prefix(' ') else {
            return false;
        };
        scalar_value(rest).is_some_and(|value| value == id)
    })
}

pub(super) fn scalar_value(rest: &str) -> Option<String> {
    let value = rest.trim_start_matches(' ').trim_end();
    if value.is_empty() {
        return None;
    }
    if let Some(quoted) = value.strip_prefix('"') {
        return double_quoted(quoted);
    }
    if let Some(quoted) = value.strip_prefix('\'') {
        return single_quoted(quoted);
    }
    let plain = strip_comment(value).trim_end();
    if plain.is_empty() {
        None
    } else {
        Some(plain.to_owned())
    }
}

pub(super) fn double_quoted(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                _ => return None,
            },
            _ => out.push(ch),
        }
    }
    None
}

pub(super) fn single_quoted(value: &str) -> Option<String> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\'' {
            out.push(ch);
            continue;
        }
        if chars.peek() == Some(&'\'') {
            chars.next();
            out.push('\'');
            continue;
        }
        return Some(out);
    }
    None
}

pub(super) fn strip_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'#' && index > 0 && bytes[index - 1].is_ascii_whitespace() {
            return value[..index].trim_end();
        }
    }
    value
}

pub(super) fn yaml_scalar(value: &str) -> String {
    let bare = value
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'));
    if bare {
        value.to_owned()
    } else {
        json_string(value)
    }
}

pub(super) fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {
                out.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

pub(super) fn append_entry(text: &str, entry: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let header_len = lines
        .iter()
        .take_while(|line| line.trim().is_empty() || line.trim_start().starts_with('#'))
        .count();
    let body = lines[header_len..].join("\n");
    let body = body.trim();
    let empty_list =
        body.is_empty() || body == "[]" || body.starts_with("[] #") || body.starts_with("[]\t#");
    let mut out = String::new();
    let kept = if empty_list {
        &lines[..header_len]
    } else {
        &lines[..]
    };
    for line in kept {
        out.push_str(line);
        out.push('\n');
    }
    while out.ends_with('\n') {
        out.pop();
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(entry.trim_end());
    out.push('\n');
    out
}

pub(super) fn validate_token(label: &str, value: &str) -> Result<(), String> {
    let mut label = label.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if value.is_empty() {
        return Err(format!("{label} is empty"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters"));
    }
    Ok(())
}

pub(super) fn validate_label(label: &str, value: &str) -> Result<(), String> {
    let mut label = label.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    if value.trim().is_empty() {
        return Err(format!("{label} is missing"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters"));
    }
    Ok(())
}

pub(super) fn valid_server(server: &str) -> bool {
    let count = server.chars().count();
    (1..=MAX_SERVER_CHARS).contains(&count)
        && server
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
}

fn valid_key_segment(segment: &str) -> bool {
    let mut chars = segment.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
}

fn validate_oauth_key(key: &str) -> Result<(), String> {
    let mut segments = key.split('/');
    let scope = segments.next().unwrap_or_default();
    let id = segments.next().unwrap_or_default();
    if scope != "mcp-client"
        || segments.next().is_some()
        || !valid_key_segment(scope)
        || !valid_key_segment(id)
    {
        return Err(format!(
            "The OAuth credential key {key:?} must look like mcp-client/<lowercase-name>"
        ));
    }
    Ok(())
}

pub(super) fn valid_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

pub(super) fn duplicate_message(id: &str) -> String {
    format!(
        "The patch already contains an entry with id {id:?}; change it in the raw editor instead"
    )
}
