use super::*;

/// Whether the patch text already contains an entry whose loader id is `id`.
///
/// The check is line-level: a line with at most two leading spaces, `- id:`,
/// and a scalar equal to `id` (quoted or not) matches. Comment lines never
/// match. Block-scalar content indented past two spaces does not match, while
/// an unusually shallow block scalar could; ids are not searched in YAML
/// structure.
pub fn has_entry(text: &str, id: &str) -> bool {
    if id.is_empty() {
        return false;
    }
    text.lines()
        .any(|line| entry_scalar(line).is_some_and(|value| value == id))
}

/// Append an id-targeted disable/enable override for an existing plugin.
///
/// A patch entry can only override an entry a lower layer already mounted, so
/// this emits a bare `- id: ... name: ... disabled: ...` row targeting the
/// plugin's loader id. The caller supplies the package name the profile
/// inventory reported, because the loader skips a patch whose `name` differs
/// from the targeted entry.
///
/// Leading comment and blank lines are preserved. An empty patch, or one whose
/// body is only `[]`, becomes a YAML list holding the new entry; a non-empty
/// list gets the entry appended after it.
///
/// # Errors
///
/// Returns an error for an empty or control-character-bearing id or package,
/// and refuses when the patch already has an entry with that id, directing the
/// user to the raw editor.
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

/// Structural checks for an edited preset `plugins` YAML list, before any profile write.
///
/// The list must be non-empty, tab-free (YAML indentation forbids tabs), free of
/// control characters other than newlines, start its first entry line with `- `, and
/// name at least one plugin row. Full YAML validation still happens in the profile
/// dump during [`super::apply`], which rolls the patch back on failure.
///
/// # Errors
///
/// Returns an error naming the first structural problem found.
pub fn preset_plugins_problem(text: &str) -> Result<(), String> {
    if text.contains('\t') {
        return Err("the plugins list contains a tab; YAML indentation must use spaces".to_string());
    }
    if text.chars().any(|ch| ch.is_control() && ch != '\n') {
        return Err("the plugins list contains control characters".to_string());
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
                return Err("the plugins list must start with a list entry such as `- name: <package>`".to_string());
            }
        }
        if trimmed.starts_with("- name:") || trimmed.starts_with("name:") {
            named = true;
        }
    }
    if !first_entry {
        return Err("the plugins list is empty".to_string());
    }
    if !named {
        return Err("the plugins list names no plugin row (`- name: <package>`)".to_string());
    }
    Ok(())
}

/// Write one preset composition override into the profile patch text.
///
/// The override targets loader id `preset-<id>` with the shipped declaration
/// package and carries the complete replacement `plugins` list from the editor;
/// an existing override block for the same preset is replaced whole, otherwise
/// the row is appended (or inserted as the only row of an empty patch). Saving
/// therefore replaces a shipped preset's child list outright, with no merge.
///
/// # Errors
///
/// Returns an error for an empty or control-bearing preset id, or when
/// [`preset_plugins_problem`] rejects the edited list.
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
/// One external MCP server to add to the profile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectorSpec {
    /// Server name published as the tool namespace; ASCII alphanumeric, `_`,
    /// or `-`, 1 to 32 characters.
    pub server: String,
    /// Transport: `stdio` or `streamable-http`.
    pub transport: String,
    /// Executable for a stdio server.
    pub command: Option<String>,
    /// Executable arguments for a stdio server.
    pub args: Vec<String>,
    /// Endpoint for a streamable-http server.
    pub url: Option<String>,
    /// Environment variables for a stdio server; may be empty.
    pub env: Vec<(String, String)>,
}

/// Append a `@deepseek-ai/dsh-mcp-client` entry for the connector.
///
/// The entry is inserted through a `- insert:` row (a bare entry naming an id
/// no layer mounted is skipped by the loader). The loader id is
/// `mcp-<server>`; stdio servers require `command` and emit any `args` and
/// `env`, while streamable-http servers require `url`. Scalars are emitted as
/// JSON-quoted YAML strings and the argument list as a JSON-style YAML flow
/// sequence, so spaces, quotes, and other YAML-special characters round-trip.
/// Leading header comments are handled the same way as
/// [`append_plugin_override`].
///
/// # Errors
///
/// Returns an error for an invalid server name or transport, a missing
/// command or URL, control characters in the command, URL, or environment
/// values, an invalid environment variable name, a NUL byte in an argument, or
/// a patch that already inserts this connector id.
pub fn append_connector(text: &str, spec: &ConnectorSpec) -> Result<String, String> {
    if !valid_server(&spec.server) {
        return Err(
            "the server name must be 1-32 characters of A-Z, a-z, 0-9, '_' or '-'".to_owned(),
        );
    }
    let id = format!("mcp-{}", spec.server);
    if contains_entry(text, &id) {
        return Err(duplicate_message(&id));
    }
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
                        return Err("an argument contains a NUL byte".to_owned());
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
                            "the environment variable name {key:?} must start with a letter or '_' and contain only letters, digits, and '_'"
                        ));
                    }
                    if value.chars().any(char::is_control) {
                        return Err(format!(
                            "the value of environment variable {key:?} contains control characters"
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
            config.push_str(&format!("\n        url: {}", json_string(url)));
        }
        other => {
            return Err(format!(
                "unknown transport {other:?}; use \"stdio\" or \"streamable-http\""
            ));
        }
    }
    let entry = format!(
        "- insert:\n    - id: {}\n      name: {}\n      config:\n{config}",
        yaml_scalar(&id),
        yaml_scalar(MCP_CLIENT_PACKAGE)
    );
    Ok(append_entry(text, &entry))
}

/// The id on one candidate `- id:` line, provided the line has at most two
/// leading spaces.
pub(super) fn entry_scalar(line: &str) -> Option<String> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 2 {
        return None;
    }
    let rest = trimmed.strip_prefix("- id:")?;
    let rest = rest.strip_prefix(' ')?;
    scalar_value(rest)
}

/// Whether any entry-like line at indentation 0 through 6 names `id`. This
/// covers both top-level override rows and rows nested one level under
/// `- insert:`; a comment line cannot match.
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

/// Parse one YAML scalar: double-quoted, single-quoted, or plain up to a
/// trailing comment.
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

/// Decode a JSON-style double-quoted scalar up to its closing quote.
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

/// Decode a YAML single-quoted scalar, where `''` is one quote.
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

/// Cut a plain YAML scalar at a ` #` comment.
pub(super) fn strip_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'#' && index > 0 && bytes[index - 1].is_ascii_whitespace() {
            return value[..index].trim_end();
        }
    }
    value
}

/// Render a value as a bare YAML scalar when it is a safe token, otherwise as
/// a JSON-quoted string.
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

/// Render a JSON string, which is also a valid YAML double-quoted scalar.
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

/// Append one top-level patch entry, replacing an empty `[]` body while keeping
/// leading comment and blank lines.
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

/// Reject empty tokens and control characters where a scalar is expected.
pub(super) fn validate_token(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{label} is empty"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters"));
    }
    Ok(())
}

/// Reject a required scalar that is blank or contains control characters.
pub(super) fn validate_label(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} is missing"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters"));
    }
    Ok(())
}

/// Whether `server` is a valid MCP server name.
pub(super) fn valid_server(server: &str) -> bool {
    let count = server.chars().count();
    (1..=MAX_SERVER_CHARS).contains(&count)
        && server
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
}

/// Whether `key` is a usable environment variable name.
pub(super) fn valid_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Error shown when an id is already present in the patch.
pub(super) fn duplicate_message(id: &str) -> String {
    format!(
        "the patch already contains an entry with id {id:?}; change it in the raw editor instead"
    )
}
