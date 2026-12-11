//! Configured MCP connectors and profile configuration paths.
//!
//! The connector inventory comes from the same composed `--dump-config` text
//! `dsh_state` parses for the plugin panel, restricted here to the entries that
//! mount `@deepseek-ai/dsh-mcp-manager/server` or `@deepseek-ai/dsh-mcp-client`. The parser is deliberately line-oriented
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
const MCP_MANAGER_SERVER_PACKAGE: &str = "@deepseek-ai/dsh-mcp-manager/server";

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

/// One `- id:` entry and the lines that follow it before the next entry.
struct DumpEntry {
    id: String,
    lines: Vec<String>,
}

/// Return a path only when it names an existing file.
fn existing_file(path: PathBuf) -> Option<PathBuf> {
    path.is_file().then_some(path)
}


mod dump;
mod inventory;

pub use self::inventory::*;
use self::dump::*;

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
    fn connectors_parse_manager_server_rows() {
        let dump = r#"- id: mcp-remote
  name: '@deepseek-ai/dsh-mcp-manager/server'
  config:
    serverName: remote
    transport: streamable-http
    url: https://example.test/mcp
"#;
        let connectors = parse_connectors_dump(dump);
        assert_eq!(connectors.len(), 1);
        assert_eq!(connectors[0].id, "mcp-remote");
        assert_eq!(connectors[0].server, "remote");
        assert_eq!(connectors[0].transport, "streamable-http");
        assert_eq!(connectors[0].detail, "https://example.test/mcp");
        assert!(connectors[0].enabled);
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
