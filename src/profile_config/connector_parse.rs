//! Connector block parsing for the profile patch edit form.

use super::ConnectorSpec;
use super::entries::{double_quoted, scalar_value};

/// Parse one connector block's lines into a spec plus its enabled flag.
pub(super) fn parse_block_lines(
    lines: &[&str],
    server: &str,
) -> Result<(ConnectorSpec, bool), String> {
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
            if let Some(key) = field("credentialKey").filter(|key| !key.is_empty()) {
                spec.oauth_key = Some(key);
            }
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
    let rest = lines[at]
        .trim_start()
        .strip_prefix("args:")
        .unwrap_or("")
        .trim();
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
