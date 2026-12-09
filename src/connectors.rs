//! Configured MCP connectors and profile configuration paths.
//!
//! The connector inventory comes from the same composed `--dump-config` text
//! `dsh_state` parses for the plugin panel, restricted here to the entries that
//! mount `@deepseek-ai/dsh-mcp-client`. The parser is deliberately line-oriented
//! so reading a profile never needs a YAML dependency, and an empty or
//! connector-free dump reports no connectors instead of failing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

// Every bound keeps one damaged dump from stalling the panel thread.
const MAX_DUMP_BYTES: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 200;
const MAX_DETAIL_CHARS: usize = 120;
const MAX_DIAGNOSTIC_CHARS: usize = 2_000;

const MCP_CLIENT_PACKAGE: &str = "@deepseek-ai/dsh-mcp-client";
const MCP_CLIENT_PREFIX: &str = "@deepseek-ai/dsh-mcp-client/";

/// One configured MCP server discovered in a composed profile dump.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connector {
    /// Loader entry id, for example `mcp-github`.
    pub id: String,
    /// `config.serverName`, the namespace the server's tools are published under.
    pub server: String,
    /// Declared transport: `stdio`, `streamable-http`, or `unknown`.
    pub transport: String,
    /// Command plus arguments, or the URL for HTTP servers, at most 120 characters.
    pub detail: String,
    /// Whether the entry can load; `disabled: true` turns it off.
    pub enabled: bool,
}

/// Configuration files that exist for one profile under `<home>/profiles/<profile>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProfileFiles {
    /// The profile directory itself, whether or not any file exists.
    pub dir: PathBuf,
    /// `cordis.patch.yml` when that file exists.
    pub patch: Option<PathBuf>,
    /// `cordis.yml` when that file exists.
    pub config: Option<PathBuf>,
    /// `package.json` when that file exists.
    pub package: Option<PathBuf>,
}

/// Read the MCP connectors of `profile` by composing it through the DSH CLI.
///
/// Runs `node --import tsx/esm apps/cli/src/bin.ts --profile <profile>
/// --dump-config` with `repo_root` as the working directory, exactly like
/// `dsh_state::read_profile`, and parses the composed YAML from stdout.
///
/// # Errors
///
/// Returns an error when node cannot be started, when the command exits
/// unsuccessfully (with a bounded tail of its stderr), or when the dump exceeds
/// the 32 MiB input bound. A successful dump without MCP entries yields an
/// empty vector.
pub fn read_connectors(repo_root: &Path, profile: &str) -> Result<Vec<Connector>, String> {
    let output = Command::new("node")
        .args([
            "--import",
            "tsx/esm",
            "apps/cli/src/bin.ts",
            "--profile",
            profile,
            "--dump-config",
        ])
        .current_dir(repo_root)
        .env("TSX_TSCONFIG_PATH", "apps/cli/tsconfig.json")
        .output()
        .map_err(|error| format!("cannot run node: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let detail = tail(detail, MAX_DIAGNOSTIC_CHARS);
        let code = output
            .status
            .code()
            .map_or_else(|| "signal".to_owned(), |code| code.to_string());
        return Err(if detail.trim().is_empty() {
            format!("config dump failed (exit code {code})")
        } else {
            format!("{} (exit code {code})", detail.trim())
        });
    }
    if output.stdout.len() > MAX_DUMP_BYTES {
        return Err(format!(
            "config dump is too large: {} bytes",
            output.stdout.len()
        ));
    }
    Ok(parse_connectors_dump(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

/// Parse MCP connectors from a `--dump-config` YAML text.
///
/// Entries start at a column-zero `- id:` line and end at the next such line,
/// at a section comment, or at the end of the dump. An entry is a connector
/// when its top-level `name:` mounts `@deepseek-ai/dsh-mcp-client` (or a
/// subpath/scoped variant) and it declares a non-empty `config.serverName`.
/// Duplicate servers keep the first entry, and dump order is preserved.
/// `!!js` expressions are never executed or printed; they become `<env>`.
pub fn parse_connectors_dump(dump: &str) -> Vec<Connector> {
    if dump.len() > MAX_DUMP_BYTES {
        return Vec::new();
    }
    let mut connectors = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for entry in dump_entries(dump) {
        let Some(connector) = connector_from(&entry) else {
            continue;
        };
        if seen.insert(connector.server.clone()) {
            connectors.push(connector);
        }
    }
    connectors
}

/// Existing configuration files for `profile` under `<home>/profiles/<profile>`.
pub fn profile_files(home: &Path, profile: &str) -> ProfileFiles {
    let dir = home.join("profiles").join(profile);
    let patch = existing_file(dir.join("cordis.patch.yml"));
    let config = existing_file(dir.join("cordis.yml"));
    let package = existing_file(dir.join("package.json"));
    ProfileFiles {
        dir,
        patch,
        config,
        package,
    }
}

/// One `- id:` entry and the lines that follow it before the next entry.
struct DumpEntry {
    id: String,
    lines: Vec<String>,
}

/// Split a dump into entries, ending each one at the next entry or section comment.
fn dump_entries(dump: &str) -> Vec<DumpEntry> {
    let mut entries: Vec<DumpEntry> = Vec::new();
    let mut current: Option<DumpEntry> = None;
    for line in dump.lines() {
        if line.starts_with('#') {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("- id:") {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            current = Some(DumpEntry {
                id: scalar(rest),
                lines: Vec::new(),
            });
            continue;
        }
        if let Some(entry) = current.as_mut() {
            entry.lines.push(line.to_owned());
        }
    }
    if let Some(entry) = current.take() {
        entries.push(entry);
    }
    entries
}

/// Build the connector row for one dump entry, or `None` for any other plugin.
fn connector_from(entry: &DumpEntry) -> Option<Connector> {
    let name = top_level_value(entry, "name")?;
    if !is_mcp_client(&name) {
        return None;
    }
    let server = field_value(entry, "serverName")?;
    if server.is_empty() {
        return None;
    }
    let transport = match field_value(entry, "transport").as_deref() {
        Some("stdio") => "stdio",
        Some("streamable-http") => "streamable-http",
        _ => "unknown",
    };
    let command = field_value(entry, "command").unwrap_or_default();
    let url = field_value(entry, "url").unwrap_or_default();
    Some(Connector {
        id: entry.id.clone(),
        server,
        transport: transport.to_owned(),
        detail: detail(&command, &args_of(entry), &url),
        enabled: enabled(entry),
    })
}

/// Whether a `name:` value mounts the MCP client package.
fn is_mcp_client(name: &str) -> bool {
    name == MCP_CLIENT_PACKAGE
        || name.starts_with(MCP_CLIENT_PREFIX)
        || (name.starts_with('@') && name.ends_with("/dsh-mcp-client"))
}

/// Read the first top-level (`  key:`) scalar of an entry body.
fn top_level_value(entry: &DumpEntry, key: &str) -> Option<String> {
    for line in &entry.lines {
        if indent_of(line) != 2 {
            continue;
        }
        let Some(rest) = key_value(line.trim_start(), key) else {
            continue;
        };
        return Some(clean_value(rest.trim()));
    }
    None
}

/// Read the raw first top-level `disabled:` value, keeping `!!js` markers.
fn top_level_raw<'a>(entry: &'a DumpEntry, key: &str) -> Option<&'a str> {
    for line in &entry.lines {
        if indent_of(line) != 2 {
            continue;
        }
        if let Some(rest) = key_value(line.trim_start(), key) {
            return Some(rest.trim());
        }
    }
    None
}

/// Interpret an entry's `disabled:` value; conditional expressions stay enabled.
fn enabled(entry: &DumpEntry) -> bool {
    match top_level_raw(entry, "disabled") {
        Some(value) if !is_js(value) => scalar(value) != "true",
        _ => true,
    }
}

/// Read the first occurrence of a configuration scalar anywhere in the entry.
///
/// YAML serializers fold long scalars at spaces onto deeper-indented
/// continuation lines, so those lines are stitched back with single spaces.
/// A `!!js` expression ends the scan immediately: its text is never read.
fn field_value(entry: &DumpEntry, key: &str) -> Option<String> {
    for (index, line) in entry.lines.iter().enumerate() {
        let indent = indent_of(line);
        let Some(rest) = key_value(line.trim_start(), key) else {
            continue;
        };
        let mut value = rest.trim().to_owned();
        if is_js(&value) {
            return Some("<env>".to_owned());
        }
        for next in &entry.lines[index + 1..] {
            let trimmed = next.trim();
            if trimmed.is_empty() {
                continue;
            }
            if indent_of(next) <= indent {
                break;
            }
            value.push(' ');
            value.push_str(trimmed);
        }
        return Some(clean_value(&value));
    }
    None
}

/// Read an entry's `args`, from an inline flow list or a block list.
fn args_of(entry: &DumpEntry) -> Vec<String> {
    for (index, line) in entry.lines.iter().enumerate() {
        let indent = indent_of(line);
        let Some(rest) = key_value(line.trim_start(), "args") else {
            continue;
        };
        if !rest.trim().is_empty() {
            return inline_args(rest.trim());
        }
        let mut args = Vec::new();
        let mut item: Option<(usize, String)> = None;
        let mut item_indent: Option<usize> = None;
        for next in &entry.lines[index + 1..] {
            let next_indent = indent_of(next);
            let trimmed = next.trim_start();
            if trimmed.is_empty() {
                continue;
            }
            if next_indent < indent {
                break;
            }
            match item_indent {
                None => {
                    let Some(rest) = trimmed.strip_prefix("- ") else {
                        break;
                    };
                    item_indent = Some(next_indent);
                    item = Some((next_indent, rest.trim().to_owned()));
                }
                Some(expected) if next_indent == expected => {
                    let Some(rest) = trimmed.strip_prefix("- ") else {
                        break;
                    };
                    flush_arg(&mut args, &mut item);
                    item = Some((expected, rest.trim().to_owned()));
                }
                Some(_) => match item.as_mut() {
                    Some((item_indent, value)) if next_indent > *item_indent => {
                        if !value.is_empty() {
                            value.push(' ');
                        }
                        value.push_str(trimmed.trim());
                    }
                    _ => break,
                },
            }
        }
        flush_arg(&mut args, &mut item);
        return args;
    }
    Vec::new()
}

/// Push the pending block-list item once it is complete.
fn flush_arg(args: &mut Vec<String>, item: &mut Option<(usize, String)>) {
    if let Some((_, value)) = item.take() {
        let value = clean_value(&value);
        if !value.is_empty() {
            args.push(value);
        }
    }
}

/// Parse an inline flow list such as `['-y', 'pkg']` or a single scalar.
fn inline_args(raw: &str) -> Vec<String> {
    if is_js(raw) {
        return vec!["<env>".to_owned()];
    }
    let Some(inner) = raw
        .trim()
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    else {
        let value = clean_value(raw);
        return if value.is_empty() {
            Vec::new()
        } else {
            vec![value]
        };
    };
    split_flow(inner)
        .into_iter()
        .map(clean_value)
        .filter(|value| !value.is_empty())
        .collect()
}

/// Split a flow list body on commas that are outside quotes.
fn split_flow(inner: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut quote: Option<char> = None;
    for (index, character) in inner.char_indices() {
        match quote {
            Some(open) => {
                if character == open {
                    quote = None;
                }
            }
            None => match character {
                '\'' | '"' => quote = Some(character),
                ',' => {
                    items.push(&inner[start..index]);
                    start = index + 1;
                }
                _ => {}
            },
        }
    }
    items.push(&inner[start..]);
    items
}

/// Join the command and arguments, falling back to the URL, into a short detail.
fn detail(command: &str, args: &[String], url: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !command.is_empty() {
        parts.push(collapse_whitespace(command));
    }
    for arg in args {
        let arg = collapse_whitespace(arg);
        if !arg.is_empty() {
            parts.push(arg);
        }
    }
    let text = if parts.is_empty() {
        collapse_whitespace(url)
    } else {
        parts.join(" ")
    };
    truncate_detail(text)
}

/// Collapse runs of whitespace to single spaces.
fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cap a detail at [`MAX_DETAIL_CHARS`], marking the cut with an ellipsis.
fn truncate_detail(value: String) -> String {
    if value.chars().count() <= MAX_DETAIL_CHARS {
        return value;
    }
    let mut truncated: String = value.chars().take(MAX_DETAIL_CHARS - 1).collect();
    truncated.push('…');
    truncated
}

/// Replace an unevaluated JavaScript expression with a placeholder; strip quotes otherwise.
fn clean_value(raw: &str) -> String {
    let value = raw.trim();
    if is_js(value) {
        return "<env>".to_owned();
    }
    scalar(value)
}

/// Whether a scalar starts with the `!!js` or `!js` tag.
fn is_js(value: &str) -> bool {
    value.trim().starts_with("!!js") || value.trim().starts_with("!js")
}

/// Strip one pair of surrounding YAML quotes from a scalar value.
fn scalar(raw: &str) -> String {
    let value = raw.trim();
    for quote in ['\'', '"'] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|inner| inner.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    value.to_owned()
}

/// Match `key:` at the start of one trimmed line.
fn key_value<'a>(trimmed: &'a str, key: &str) -> Option<&'a str> {
    trimmed.strip_prefix(key)?.strip_prefix(':')
}

/// Leading spaces of one line.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Keep the last `limit` characters of a diagnostic.
fn tail(value: &str, limit: usize) -> String {
    let count = value.chars().count();
    if count <= limit {
        return value.to_owned();
    }
    value.chars().skip(count - limit).collect()
}

/// Return a path only when it names an existing file.
fn existing_file(path: PathBuf) -> Option<PathBuf> {
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    /// Create a unique temporary DSH home.
    fn temp_home(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let counter = NEXT_TEMP.fetch_add(1, AtomicOrdering::Relaxed);
        let home = std::env::temp_dir().join(format!(
            "dsh-rune-connectors-{tag}-{}-{nanos}-{counter}",
            std::process::id()
        ));
        fs::create_dir_all(&home).expect("create temp home");
        home
    }

    const DUMP: &str = r#"# == @deepseek-ai/dsh-base, patched by @deepseek-ai/dsh-sdk-app
- id: mcp-github
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: github
    transport: stdio
    command: npx
    args:
      - -y
      - '@modelcontextprotocol/server-github'
    env:
      GITHUB_TOKEN: !!js process.env.GITHUB_TOKEN
- id: mcp-web
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: web
    transport: streamable-http
    url: http://localhost:3000/mcp
    headers:
      Authorization: !!js `Bearer ${process.env.MCP_TOKEN}`
- id: mcp-offline
  name: '@deepseek-ai/dsh-mcp-client'
  disabled: true
  config:
    serverName: offline
    transport: stdio
    command: uvx
    args:
      - 'mcp-server-fetch'
- id: mcp-conditional
  name: '@deepseek-ai/dsh-mcp-client'
  disabled: !!js process.platform === 'win32'
  config:
    serverName: conditional
    transport: stdio
    command: conditional-server
- id: system-prompt
  name: '@deepseek-ai/dsh-system-prompt'
  config:
    personaPrefix: |
      line one
      - id: not-an-entry
- id: mcp-nameless
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    transport: stdio
    command: echo
# == @deepseek-ai/dsh-sdk-app
- id: timer
  name: '@deepseek-ai/cordis-plugin-timer'
"#;

    #[test]
    fn connectors_parse_a_realistic_dump() {
        let connectors = parse_connectors_dump(DUMP);
        assert_eq!(
            connectors,
            [
                Connector {
                    id: "mcp-github".to_owned(),
                    server: "github".to_owned(),
                    transport: "stdio".to_owned(),
                    detail: "npx -y @modelcontextprotocol/server-github".to_owned(),
                    enabled: true,
                },
                Connector {
                    id: "mcp-web".to_owned(),
                    server: "web".to_owned(),
                    transport: "streamable-http".to_owned(),
                    detail: "http://localhost:3000/mcp".to_owned(),
                    enabled: true,
                },
                Connector {
                    id: "mcp-offline".to_owned(),
                    server: "offline".to_owned(),
                    transport: "stdio".to_owned(),
                    detail: "uvx mcp-server-fetch".to_owned(),
                    enabled: false,
                },
                Connector {
                    id: "mcp-conditional".to_owned(),
                    server: "conditional".to_owned(),
                    transport: "stdio".to_owned(),
                    detail: "conditional-server".to_owned(),
                    enabled: true,
                },
            ]
        );
        let ids: Vec<&str> = connectors.iter().map(|connector| connector.id.as_str()).collect();
        assert!(!ids.contains(&"not-an-entry"));
        assert!(!ids.contains(&"mcp-nameless"));
        assert!(!ids.contains(&"system-prompt"));
        assert!(!ids.contains(&"timer"));
    }

    #[test]
    fn connectors_accept_scoped_and_subpath_client_names() {
        let dump = r#"- id: tools
  name: '@deepseek-ai/dsh-mcp-client/tools'
  config:
    serverName: tools
    transport: stdio
    command: tools
- id: scoped
  name: '@acme/dsh-mcp-client'
  config:
    serverName: scoped
    transport: stdio
    command: scoped
- id: other
  name: '@acme/dsh-mcp-other'
  config:
    serverName: other
    transport: stdio
    command: other
"#;
        let connectors = parse_connectors_dump(dump);
        let servers: Vec<&str> = connectors
            .iter()
            .map(|connector| connector.server.as_str())
            .collect();
        assert_eq!(servers, ["tools", "scoped"]);
    }

    #[test]
    fn connectors_skip_entries_without_a_server_name() {
        let dump = r#"- id: nameless
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    transport: stdio
    command: echo
- id: empty
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: ''
    transport: stdio
"#;
        assert!(parse_connectors_dump(dump).is_empty());
    }

    #[test]
    fn connectors_deduplicate_by_server_keeping_the_first() {
        let dump = r#"- id: first
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: shared
    transport: stdio
    command: first
- id: second
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: shared
    transport: stdio
    command: second
- id: third
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: third
    transport: stdio
    command: third
"#;
        let connectors = parse_connectors_dump(dump);
        assert_eq!(connectors.len(), 2);
        assert_eq!(connectors[0].id, "first");
        assert_eq!(connectors[0].detail, "first");
        assert_eq!(connectors[1].id, "third");
    }

    #[test]
    fn connectors_parse_inline_args_and_unknown_transports() {
        let dump = r#"- id: inline
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: inline
    transport: websocket
    command: 'npx'
    args: ['-y', '@modelcontextprotocol/server-everything']
"#;
        let connectors = parse_connectors_dump(dump);
        assert_eq!(connectors.len(), 1);
        assert_eq!(connectors[0].transport, "unknown");
        assert_eq!(
            connectors[0].detail,
            "npx -y @modelcontextprotocol/server-everything"
        );
    }

    #[test]
    fn connectors_join_block_args_exactly() {
        let dump = r#"- id: block
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: block
    transport: stdio
    command: uvx
    args:
      - '--from'
      - "some-package"
      - mcp-server
      - 'Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ'
"#;
        let connectors = parse_connectors_dump(dump);
        assert_eq!(connectors.len(), 1);
        assert_eq!(
            connectors[0].detail,
            "uvx --from some-package mcp-server Authorization: Bearer \
             abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
        );
    }

    #[test]
    fn connectors_rejoin_folded_scalars() {
        let dump = r#"- id: folded-command
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: folded-command
    transport: stdio
    command: /opt/a very long application directory with several
      words/bin/mcp-server --flag value
- id: folded-arg
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: folded-arg
    transport: stdio
    command: npx
    args:
      - 'Authorization: Bearer
        abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ'
"#;
        let connectors = parse_connectors_dump(dump);
        assert_eq!(connectors.len(), 2);
        assert_eq!(
            connectors[0].detail,
            "/opt/a very long application directory with several words/bin/mcp-server \
             --flag value"
        );
        assert_eq!(
            connectors[1].detail,
            "npx Authorization: Bearer \
             abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
        );
    }

    #[test]
    fn connectors_keep_folded_continuations_that_start_with_a_dash() {
        let dump = format!(
            "- id: folded-dash\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: folded-dash\n    transport: stdio\n    command: npx\n    args:\n      - {}\n        - some trailing text\n",
            "a".repeat(60)
        );
        let connectors = parse_connectors_dump(&dump);
        assert_eq!(connectors.len(), 1);
        assert_eq!(
            connectors[0].detail,
            format!("npx {} - some trailing text", "a".repeat(60))
        );
    }

    #[test]
    fn connectors_do_not_leak_javascript_expressions() {
        let dump = r#"- id: js
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: js
    transport: !!js process.env.MCP_TRANSPORT
    command: !!js process.env.MCP_COMMAND
    args: ['-y', !!js process.env.MCP_PACKAGE]
    url: !!js `https://${process.env.MCP_HOST}/mcp`
- id: js-url
  name: '@deepseek-ai/dsh-mcp-client'
  config:
    serverName: js-url
    transport: streamable-http
    url: !!js process.env.MCP_URL
"#;
        let connectors = parse_connectors_dump(dump);
        assert_eq!(connectors.len(), 2);
        assert_eq!(connectors[0].transport, "unknown");
        assert_eq!(connectors[0].detail, "<env> -y <env>");
        assert_eq!(connectors[1].detail, "<env>");
        for connector in &connectors {
            assert!(!connector.detail.contains("process.env"));
            assert!(!connector.detail.contains("!!js"));
        }
    }

    #[test]
    fn connectors_truncate_long_details() {
        let command = "x".repeat(300);
        let dump = format!(
            "- id: long\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: long\n    transport: stdio\n    command: {command}\n"
        );
        let connectors = parse_connectors_dump(&dump);
        assert_eq!(connectors.len(), 1);
        assert_eq!(connectors[0].detail.chars().count(), MAX_DETAIL_CHARS);
        assert!(connectors[0].detail.ends_with('…'));
    }

    #[test]
    fn connectors_empty_or_connector_free_dump_returns_empty() {
        assert!(parse_connectors_dump("").is_empty());
        assert!(parse_connectors_dump("# == @deepseek-ai/dsh-base\n").is_empty());
        assert!(
            parse_connectors_dump(
                "- id: timer\n  name: '@deepseek-ai/cordis-plugin-timer'\n"
            )
            .is_empty()
        );
    }

    #[test]
    fn profile_files_report_only_existing_files() {
        let home = temp_home("profile");
        let dir = home.join("profiles").join("sdk");
        fs::create_dir_all(&dir).expect("create profile dir");
        fs::write(dir.join("cordis.yml"), "[]\n").expect("write config");
        fs::write(dir.join("package.json"), "{}\n").expect("write package");

        let files = profile_files(&home, "sdk");
        assert_eq!(files.dir, dir);
        assert_eq!(files.config, Some(dir.join("cordis.yml")));
        assert_eq!(files.package, Some(dir.join("package.json")));
        assert_eq!(files.patch, None);

        fs::write(dir.join("cordis.patch.yml"), "[]\n").expect("write patch");
        let files = profile_files(&home, "sdk");
        assert_eq!(files.patch, Some(dir.join("cordis.patch.yml")));

        let missing = profile_files(&home, "missing");
        assert_eq!(missing.dir, home.join("profiles").join("missing"));
        assert_eq!(missing.patch, None);
        assert_eq!(missing.config, None);
        assert_eq!(missing.package, None);

        fs::remove_dir_all(&home).expect("remove temp home");
    }

    #[test]
    fn profile_files_require_regular_files() {
        let home = temp_home("profile-dir");
        let dir = home.join("profiles").join("sdk");
        fs::create_dir_all(dir.join("cordis.yml")).expect("create config directory");
        let files = profile_files(&home, "sdk");
        assert_eq!(files.config, None);
        fs::remove_dir_all(&home).expect("remove temp home");
    }
}
