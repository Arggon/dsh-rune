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

/// Build the `- insert:` patch entry text for one connector.
///
/// The entry is inserted through a `- insert:` row (a bare entry naming an id
/// no layer mounted is skipped by the loader). The loader id is
/// `mcp-<server>`; stdio servers require `command` and emit any `args` and
/// `env`, while streamable-http servers require `url`. Scalars are emitted as
/// JSON-quoted YAML strings and the argument list as a JSON-style YAML flow
/// sequence, so spaces, quotes, and other YAML-special characters round-trip.
///
/// # Errors
///
/// Returns an error for an invalid server name or transport, a missing
/// command or URL, control characters in the command, URL, or environment
/// values, an invalid environment variable name, or a NUL byte in an argument.
pub fn connector_entry(spec: &ConnectorSpec) -> Result<String, String> {
    if !valid_server(&spec.server) {
        return Err(
            "the server name must be 1-32 characters of A-Z, a-z, 0-9, '_' or '-'".to_owned(),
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
    Ok(format!(
        "- insert:\n    - id: {}\n      name: {}\n      config:\n{config}",
        yaml_scalar(&id),
        yaml_scalar(MCP_CLIENT_PACKAGE)
    ))
}

/// Append a `@deepseek-ai/dsh-mcp-client` entry for the connector; see
/// [`connector_entry`] for the emitted shape and validation.
pub fn append_connector(text: &str, spec: &ConnectorSpec) -> Result<String, String> {
    let id = format!("mcp-{}", spec.server);
    if contains_entry(text, &id) {
        return Err(duplicate_message(&id));
    }
    let entry = connector_entry(spec)?;
    Ok(append_entry(text, &entry))
}

/// Locate the line range of the connector block inserted for `id`.
///
/// The block starts at the `- insert:` line directly above the `- id:`
/// line (or at the id line itself) and ends before the next top-level
/// entry, comment, or blank line.
///
/// Returns `None` when no entry-like line names `id`.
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

/// Replace the lines in `range` with `replacement`, preserving every line
/// outside the range byte-for-byte (each kept line ends with one newline).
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

/// Insert `disabled: true` after the entry `name:` line when `disabled`.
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

/// Replace the inserted connector block for `original_server` with `spec`.
/// The block [`append_connector`] emitted is located by entry id and
/// replaced whole; surrounding patch text is preserved byte-for-byte. A
/// disabled original stays disabled. Renaming onto an id the patch
/// already contains is refused.
///
/// # Errors
///
/// Returns an error when the original block is absent, the new spec is
/// invalid (see [`connector_entry`]), or the new id collides.
pub fn replace_connector(
    text: &str,
    original_server: &str,
    spec: &ConnectorSpec,
) -> Result<String, String> {
    if !valid_server(original_server) {
        return Err("the original server name is invalid".to_string());
    }
    let original_id = format!("mcp-{original_server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = connector_block_range(&lines, &original_id) else {
        return Err(format!("the patch has no connector entry {original_id:?} to edit"));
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

/// Remove the inserted connector block for `server`, preserving all
/// surrounding patch text byte-for-byte.
///
/// # Errors
///
/// Returns an error when the patch has no such connector entry.
pub fn remove_connector(text: &str, server: &str) -> Result<String, String> {
    if !valid_server(server) {
        return Err("the server name is invalid".to_string());
    }
    let id = format!("mcp-{server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = connector_block_range(&lines, &id) else {
        return Err(format!("the patch has no connector entry {id:?} to remove"));
    };
    Ok(splice_block(text, range, &[]))
}

/// Enable or disable the inserted connector block for `server` by editing
/// its entry-level `disabled:` line in place; surrounding text is kept.
///
/// # Errors
///
/// Returns an error when the patch has no such connector entry.
pub fn set_connector_enabled(text: &str, server: &str, enabled: bool) -> Result<String, String> {
    if !valid_server(server) {
        return Err("the server name is invalid".to_string());
    }
    let id = format!("mcp-{server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some((start, end)) = connector_block_range(&lines, &id) else {
        return Err(format!("the patch has no connector entry {id:?} to update"));
    };
    let mut block: Vec<String> = lines[start..end].iter().map(|line| line.to_string()).collect();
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

/// Parse the inserted connector block for `server` directly from patch
/// text, returning its spec and whether the entry is enabled.
///
/// Unlike the composed-dump inventory, this never truncates: the edit
/// form is seeded from the exact patch block.
///
/// # Errors
///
/// Returns an error when the block is absent or lacks fields the form
/// needs (server name matching `server`, a known transport, and a
/// command for stdio or a URL for streamable-http).
pub fn parse_connector_block(text: &str, server: &str) -> Result<(ConnectorSpec, bool), String> {
    if !valid_server(server) {
        return Err("the server name is invalid".to_string());
    }
    let id = format!("mcp-{server}");
    let lines: Vec<&str> = text.lines().collect();
    let Some((start, end)) = connector_block_range(&lines, &id) else {
        return Err(format!("the patch has no connector entry {id:?} to edit"));
    };
    parse_block_lines(&lines[start..end], server)
}

/// Parse one connector block's lines into a spec plus its enabled flag.
fn parse_block_lines(lines: &[&str], server: &str) -> Result<(ConnectorSpec, bool), String> {
    let field = |key: &str| -> Option<String> {
        lines.iter().find_map(|line| {
            let trimmed = line.trim_start();
            trimmed
                .strip_prefix(key)
                .and_then(|rest| rest.strip_prefix(':'))
                .and_then(scalar_value)
        })
    };
    let enabled = !lines.iter().any(|line| {
        let indent = line.len() - line.trim_start_matches(' ').len();
        indent <= 6
            && line
                .trim_start()
                .strip_prefix("disabled:")
                .is_some_and(|rest| rest.trim() == "true")
    });
    let server_name = field("serverName")
        .ok_or_else(|| format!("connector {server:?} has no serverName in the patch"))?;
    if server_name != server {
        return Err(format!(
            "connector block serverName {server_name:?} does not match {server:?}"
        ));
    }
    let transport = field("transport")
        .ok_or_else(|| format!("connector {server:?} has no transport in the patch"))?;
    let mut spec = ConnectorSpec {
        server: server.to_string(),
        transport: transport.clone(),
        ..ConnectorSpec::default()
    };
    match transport.as_str() {
        "stdio" => {
            spec.command = field("command").filter(|command| !command.is_empty());
            if spec.command.is_none() {
                return Err(format!("connector {server:?} has no command in the patch"));
            }
            spec.args = parse_args(lines);
            spec.env = parse_env(lines);
        }
        "streamable-http" => {
            spec.url = field("url").filter(|url| !url.is_empty());
            if spec.url.is_none() {
                return Err(format!("connector {server:?} has no url in the patch"));
            }
        }
        other => {
            return Err(format!(
                "connector {server:?} transport {other:?} cannot be edited; use stdio or streamable-http"
            ));
        }
    }
    Ok((spec, enabled))
}

/// Parse `args:` in flow (`["-y", ...]`) or block (`- item`) form.
fn parse_args(lines: &[&str]) -> Vec<String> {
    let Some(at) = lines
        .iter()
        .position(|line| line.trim_start().starts_with("args:"))
    else {
        return Vec::new();
    };
    let rest = lines[at].trim_start().strip_prefix("args:").unwrap_or("").trim();
    if let Some(flow) = rest.strip_prefix('[') {
        return flow_args(flow);
    }
    let mut args = Vec::new();
    for line in &lines[at + 1..] {
        let trimmed = line.trim_start();
        if let Some(item) = trimmed.strip_prefix("- ") {
            if let Some(value) = scalar_value(item) {
                args.push(value);
            }
        } else if !trimmed.is_empty() && !trimmed.starts_with('#') {
            break;
        }
    }
    args
}

/// Parse a YAML flow sequence body of double-quoted JSON strings.
fn flow_args(body: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut rest = body.trim_start();
    while let Some(quoted) = rest.strip_prefix('"') {
        let Some(value) = double_quoted(quoted) else {
            break;
        };
        args.push(value);
        let mut chars = quoted.char_indices();
        let mut end = quoted.len();
        while let Some((index, ch)) = chars.next() {
            if ch == '\\' {
                chars.next();
            } else if ch == '"' {
                end = index;
                break;
            }
        }
        rest = quoted[end + 1..].trim_start().trim_start_matches(',');
        rest = rest.trim_start();
        if rest.starts_with(']') {
            break;
        }
    }
    args
}

/// Parse the `env:` mapping entries nested under the config block.
fn parse_env(lines: &[&str]) -> Vec<(String, String)> {
    let Some(at) = lines.iter().position(|line| line.trim() == "env:") else {
        return Vec::new();
    };
    let env_indent = lines[at].len() - lines[at].trim_start_matches(' ').len();
    let mut env = Vec::new();
    for line in &lines[at + 1..] {
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent <= env_indent {
            break;
        }
        let trimmed = line.trim_start();
        if let Some((key, value)) = trimmed.split_once(':') {
            let value = scalar_value(value.trim()).unwrap_or_default();
            env.push((key.trim().to_string(), value));
        }
    }
    env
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
