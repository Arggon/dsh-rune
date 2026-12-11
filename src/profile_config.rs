//! Validated edits to the sdk profile's `cordis.patch.yml` layer.
//!
//! The profile patch is the user's own layer over the bundles a DSH profile
//! stacks. Every write goes through this module: it reads at most 4 MiB of
//! UTF-8, keeps the previous file as `cordis.patch.yml.bak`, replaces the file
//! with an atomic same-directory rename, and then composes the profile with the
//! CLI config dump under the same `DSH_HOME`. A patch the dump rejects is rolled
//! back before the error reaches the UI, so a bad edit never leaves the profile
//! unloadable. Public functions are safe on a worker thread and report failures
//! as strings suitable for a notice.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};

/// File name of a profile's user patch layer.
const PATCH_FILE_NAME: &str = "cordis.patch.yml";
/// Backup file name kept beside the patch.
const BACKUP_FILE_NAME: &str = "cordis.patch.yml.bak";
/// File name of the per-profile Rune overlay patch layer.
const RUNE_OVERLAY_FILE_NAME: &str = "rune.cordis.patch.yml";
/// Input bound for one patch file, in bytes.
const MAX_PATCH_BYTES: usize = 4 * 1024 * 1024;
/// Longest diagnostic text reported to the UI.
const MAX_DETAIL_CHARS: usize = 2_000;
/// Bytes kept from each CLI output stream while draining it.
const MAX_STREAM_TAIL_BYTES: usize = 16 * 1024;
/// Loader row that registers one external MCP server with the manager.
const MCP_MANAGER_SERVER_PACKAGE: &str = "@deepseek-ai/dsh-mcp-manager/server";
/// Longest accepted MCP server name.
const MAX_SERVER_CHARS: usize = 32;
/// CLI entry point the config dump runs.
const CLI_ENTRY: &str = "apps/cli/src/bin.ts";

/// One profile patch file and its UTF-8 text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    /// Absolute or caller-relative path of `cordis.patch.yml`, whether or not
    /// the file exists.
    pub path: PathBuf,
    /// File contents, or an empty string when the file does not exist.
    pub text: String,
}

/// Read `<home>/profiles/<profile>/cordis.patch.yml`.
///
/// A missing file is returned as an empty patch whose path points at the
/// would-be file, so the caller may create it. The file is read at most 4 MiB;
/// bytes that are not valid UTF-8 are rejected.
///
/// # Errors
///
/// Returns an error when the file exists but cannot be read, when it exceeds
/// the 4 MiB bound, or when it is not valid UTF-8.
pub fn read_patch(home: &Path, profile: &str) -> Result<Patch, String> {
    read_patch_at(&patch_path(home, profile))
}

/// Read one patch file at `path`; see [`read_patch`] for the bounds.
fn read_patch_at(path: &Path) -> Result<Patch, String> {
    let path = path.to_path_buf();
    match fs::read(&path) {
        Ok(bytes) => {
            if bytes.len() > MAX_PATCH_BYTES {
                return Err(format!(
                    "{} is too large: {} bytes (the limit is {} bytes)",
                    path.display(),
                    bytes.len(),
                    MAX_PATCH_BYTES
                ));
            }
            let text = String::from_utf8(bytes)
                .map_err(|_| format!("{} is not valid UTF-8", path.display()))?;
            Ok(Patch { path, text })
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Patch {
            path,
            text: String::new(),
        }),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// One finished CLI run with bounded tails of both streams.
struct CapturedOutput {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

mod apply;
mod connector_parse;
mod entries;
mod helpers;
mod provider;
mod rune_overlay;

pub use self::apply::apply;
#[cfg(test)]
use self::apply::apply_with;
pub use self::provider::*;
pub use self::entries::*;
pub use self::rune_overlay::*;
use self::helpers::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    /// Unique temp home, removed when the test ends.
    struct TempHome(PathBuf);

    impl TempHome {
        fn new(tag: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let counter = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let home = std::env::temp_dir().join(format!(
                "dsh-rune-profile-{tag}-{}-{nanos}-{counter}",
                std::process::id()
            ));
            fs::create_dir_all(&home).expect("create temp home");
            Self(home)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn patch(&self) -> PathBuf {
            self.0.join("profiles").join("sdk").join(PATCH_FILE_NAME)
        }

        fn backup(&self) -> PathBuf {
            self.0.join("profiles").join("sdk").join(BACKUP_FILE_NAME)
        }
    }

    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn leftovers(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .filter(|name| name.contains(".tmp-"))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn override_turns_empty_patches_into_a_list() {
        let from_empty =
            append_plugin_override("[]\n", "office-kit", "@deepseek-ai/dsh-office-kit", false)
                .expect("append override");
        assert_eq!(
            from_empty,
            "- id: office-kit\n  name: \"@deepseek-ai/dsh-office-kit\"\n  disabled: true\n"
        );
        assert!(has_entry(&from_empty, "office-kit"));

        let from_blank =
            append_plugin_override("", "office-kit", "@deepseek-ai/dsh-office-kit", false)
                .expect("append override");
        assert_eq!(from_blank, from_empty);
    }

    #[test]
    fn override_preserves_comment_headers_and_blank_lines() {
        let text = "# Your patch layer for this dsh profile:\n\n# keep this header\n[]\n";
        let out = append_plugin_override(text, "office-kit", "@deepseek-ai/dsh-office-kit", true)
            .expect("append override");
        assert!(
            out.starts_with("# Your patch layer for this dsh profile:\n\n# keep this header\n")
        );
        assert!(!out.contains("[]"));
        assert!(out.ends_with("  disabled: false\n"));
    }

    #[test]
    fn override_appends_after_an_existing_list() {
        let text = "- insert:\n    - id: existing\n      name: '@x/y'\n";
        let out = append_plugin_override(text, "later", "@x/z", true).expect("append override");
        assert!(out.starts_with(text));
        assert!(out.contains("- id: later\n  name: \"@x/z\"\n  disabled: false\n"));
    }

    #[test]
    fn override_refuses_an_id_already_in_the_patch() {
        let text = "- id: office-kit\n  name: '@deepseek-ai/dsh-office-kit'\n";
        let error = append_plugin_override(text, "office-kit", "@deepseek-ai/dsh-office-kit", true)
            .expect_err("duplicate id");
        assert!(error.contains("raw editor"));
        assert!(error.contains("office-kit"));
    }

    #[test]
    fn override_quotes_special_characters_and_round_trips_has_entry() {
        let out =
            append_plugin_override("[]", "odd:id", "pkg name", true).expect("append override");
        assert!(out.contains("- id: \"odd:id\"\n"));
        assert!(out.contains("name: \"pkg name\"\n"));
        assert!(has_entry(&out, "odd:id"));
    }

    #[test]
    fn override_rejects_empty_or_control_ids() {
        assert!(append_plugin_override("[]", "", "pkg", true).is_err());
        assert!(append_plugin_override("[]", "bad\nid", "pkg", true).is_err());
        assert!(append_plugin_override("[]", "id", "pkg\u{7}", true).is_err());
    }


    #[test]
    fn preset_override_appends_and_replaces_the_preset_block() {
        let plugins = "- id: tool-x\n  name: '@deepseek-ai/dsh-tool-x'";
        let out = preset_override("[]\n", "minimal", plugins).expect("preset override");
        assert!(out.contains("- id: preset-minimal\n"));
        assert!(out.contains("name: '@deepseek-ai/dsh-agent-preset'"));
        assert!(out.contains("    id: minimal\n"));
        assert!(out.contains("      - id: tool-x\n        name: '@deepseek-ai/dsh-tool-x'"));
        let again = preset_override(&out, "minimal", "- name: '@deepseek-ai/dsh-tool-y'")
            .expect("preset override replaces");
        assert_eq!(again.matches("preset-minimal").count(), 1);
        assert!(again.contains("dsh-tool-y"));
        assert!(!again.contains("dsh-tool-x"));
    }

    #[test]
    fn preset_override_validates_the_edited_list() {
        assert!(preset_override("[]", "minimal", "").is_err());
        assert!(preset_override("[]", "minimal", "name: x").is_err());
        assert!(preset_override("[]", "minimal", "- id: x").is_err());
        assert!(preset_override("[]", "minimal", "-\tname: x").is_err());
        assert!(preset_override("[]", "", "- name: x").is_err());
        assert!(preset_plugins_problem("- name: x").is_ok());
    }
    #[test]
    fn connector_stdio_emits_args_env_and_insert_row() {
        let spec = ConnectorSpec {
            server: "github".to_owned(),
            transport: "stdio".to_owned(),
            command: Some("npx".to_owned()),
            args: vec![
                "-y".to_owned(),
                "@modelcontextprotocol/server-github".to_owned(),
            ],
            url: None,
            oauth_key: None,
            env: vec![("GITHUB_TOKEN".to_owned(), "ghp_example".to_owned())],
        };
        let out = append_connector("# header\n[]\n", &spec).expect("append connector");
        assert!(out.starts_with("# header\n"));
        assert!(!out.contains("[]"));
        assert!(out.contains("- insert:\n"));
        assert!(out.contains("    - id: mcp-github\n"));
        assert!(out.contains("      name: \"@deepseek-ai/dsh-mcp-manager/server\"\n"));
        assert!(out.contains("        serverName: \"github\"\n"));
        assert!(out.contains("        transport: \"stdio\"\n"));
        assert!(out.contains("        command: \"npx\"\n"));
        assert!(out.contains("        args: [\"-y\", \"@modelcontextprotocol/server-github\"]\n"));
        assert!(out.contains("        env:\n          GITHUB_TOKEN: \"ghp_example\"\n"));
        assert!(out.ends_with('\n'));
    }

    #[test]
    fn connector_http_emits_url_without_command_or_env() {
        let spec = ConnectorSpec {
            server: "remote".to_owned(),
            transport: "streamable-http".to_owned(),
            command: Some("ignored".to_owned()),
            args: vec!["ignored".to_owned()],
            url: Some("http://127.0.0.1:3000/mcp".to_owned()),
            oauth_key: None,
            env: vec![("IGNORED".to_owned(), "x".to_owned())],
        };
        let out = append_connector("[]", &spec).expect("append connector");
        assert!(out.contains("        url: \"http://127.0.0.1:3000/mcp\"\n"));
        assert!(!out.contains("command:"));
        assert!(!out.contains("args:"));
        assert!(!out.contains("env:"));
    }

    #[test]
    fn connector_http_emits_oauth_credential_key() {
        let spec = ConnectorSpec {
            server: "remote".to_owned(),
            transport: "streamable-http".to_owned(),
            url: Some("https://example.test/mcp".to_owned()),
            oauth_key: Some("mcp-client/remote".to_owned()),
            ..ConnectorSpec::default()
        };
        let out = append_connector("[]", &spec).expect("append connector");
        assert!(out.contains("        oauth:\n          credentialKey: \"mcp-client/remote\"\n"));
        assert!(out.contains("        url: \"https://example.test/mcp\"\n"));
        let (parsed, enabled) = parse_connector_block(&out, "remote").expect("parse http oauth");
        assert!(enabled);
        assert_eq!(parsed, spec);

        for bad in ["mcp-client/Remote", "mcp-client/re_mote", "other/remote", "mcp-client/", "remote"] {
            let mut invalid = spec.clone();
            invalid.oauth_key = Some(bad.to_owned());
            assert!(append_connector("[]", &invalid).is_err(), "{bad} must be refused");
        }
        let mut stdio_oauth = spec.clone();
        stdio_oauth.transport = "stdio".to_owned();
        stdio_oauth.command = Some("echo".to_owned());
        let stdio_out = append_connector("[]", &stdio_oauth).expect("append stdio");
        assert!(!stdio_out.contains("oauth:"));
    }

    #[test]
    fn connector_appends_after_an_existing_list() {
        let text = "- id: llm-pi-ai\n  config:\n    providers: {}\n";
        let spec = ConnectorSpec {
            server: "solo".to_owned(),
            transport: "streamable-http".to_owned(),
            url: Some("https://example.test/mcp".to_owned()),
            ..ConnectorSpec::default()
        };
        let out = append_connector(text, &spec).expect("append connector");
        assert!(out.starts_with(text));
        assert!(out.contains("    - id: mcp-solo\n"));
    }

    #[test]
    fn connector_rejects_invalid_specs() {
        let stdio = |server: &str, command: Option<&str>| ConnectorSpec {
            server: server.to_owned(),
            transport: "stdio".to_owned(),
            command: command.map(str::to_owned),
            ..ConnectorSpec::default()
        };
        assert!(append_connector("[]", &stdio("", Some("echo"))).is_err());
        assert!(append_connector("[]", &stdio("bad server", Some("echo"))).is_err());
        assert!(append_connector("[]", &stdio("bad/server", Some("echo"))).is_err());
        assert!(append_connector("[]", &stdio("ümlaut", Some("echo"))).is_err());
        let long = "a".repeat(MAX_SERVER_CHARS + 1);
        assert!(append_connector("[]", &stdio(&long, Some("echo"))).is_err());
        assert!(append_connector("[]", &stdio("valid", None)).is_err());
        assert!(append_connector("[]", &stdio("valid", Some("   "))).is_err());
        assert!(append_connector("[]", &stdio("valid", Some("ec\0ho"))).is_err());

        let http = |url: Option<&str>| ConnectorSpec {
            server: "valid".to_owned(),
            transport: "streamable-http".to_owned(),
            url: url.map(str::to_owned),
            ..ConnectorSpec::default()
        };
        assert!(append_connector("[]", &http(None)).is_err());
        assert!(append_connector("[]", &http(Some("  "))).is_err());
        assert!(append_connector("[]", &http(Some("https://x.test/\0"))).is_err());

        let unknown = ConnectorSpec {
            server: "valid".to_owned(),
            transport: "carrier-pigeon".to_owned(),
            ..ConnectorSpec::default()
        };
        assert!(append_connector("[]", &unknown).is_err());

        let bad_env = ConnectorSpec {
            server: "valid".to_owned(),
            transport: "stdio".to_owned(),
            command: Some("echo".to_owned()),
            env: vec![("BAD KEY".to_owned(), "value".to_owned())],
            ..ConnectorSpec::default()
        };
        assert!(append_connector("[]", &bad_env).is_err());

        let nul_arg = ConnectorSpec {
            server: "valid".to_owned(),
            transport: "stdio".to_owned(),
            command: Some("echo".to_owned()),
            args: vec!["bad\0arg".to_owned()],
            ..ConnectorSpec::default()
        };
        assert!(append_connector("[]", &nul_arg).is_err());
    }

    #[test]
    fn connector_refuses_an_id_already_inserted() {
        let text = "- insert:\n    - id: mcp-github\n      name: '@deepseek-ai/dsh-mcp-client'\n";
        let spec = ConnectorSpec {
            server: "github".to_owned(),
            transport: "streamable-http".to_owned(),
            url: Some("https://example.test/mcp".to_owned()),
            ..ConnectorSpec::default()
        };
        let error = append_connector(text, &spec).expect_err("duplicate connector");
        assert!(error.contains("raw editor"));
        assert!(error.contains("mcp-github"));
    }

    fn stdio_github() -> ConnectorSpec {
        ConnectorSpec {
            server: "github".to_owned(),
            transport: "stdio".to_owned(),
            command: Some("npx".to_owned()),
            args: vec!["-y".to_owned(), "@modelcontextprotocol/server-github".to_owned()],
            url: None,
            oauth_key: None,
            env: vec![("GITHUB_TOKEN".to_owned(), "ghp_example".to_owned())],
        }
    }

    #[test]
    fn connector_replace_stdio_preserves_neighbours() {
        let before = "# header\n- id: llm-pi-ai\n  config:\n    providers: {}\n";
        let after = "- id: tail\n  name: '@x/tail'\n";
        let appended = append_connector(before, &stdio_github()).expect("append connector");
        let middle = format!("{appended}{after}");
        let mut edited = stdio_github();
        edited.command = Some("uvx".to_owned());
        edited.args = vec!["mcp-server-github".to_owned()];
        let out = replace_connector(&middle, "github", &edited).expect("replace connector");
        assert!(out.starts_with(before), "leading neighbour preserved:\n{out}");
        assert!(out.ends_with(after), "trailing neighbour preserved:\n{out}");
        assert!(out.contains("        command: \"uvx\"\n"));
        assert!(out.contains("        args: [\"mcp-server-github\"]\n"));
        assert!(out.contains("          GITHUB_TOKEN: \"ghp_example\"\n"));
        assert_eq!(out.matches("mcp-github").count(), 1);
    }

    #[test]
    fn connector_remove_http_preserves_neighbours() {
        let spec = ConnectorSpec {
            server: "remote".to_owned(),
            transport: "streamable-http".to_owned(),
            url: Some("https://example.test/mcp".to_owned()),
            ..ConnectorSpec::default()
        };
        let before = "- id: first\n  name: '@x/first'\n";
        let after = "- id: last\n  name: '@x/last'\n";
        let appended = append_connector(before, &spec).expect("append connector");
        let with_tail = format!("{appended}{after}");
        let out = remove_connector(&with_tail, "remote").expect("remove connector");
        assert_eq!(out, format!("{before}{after}"));
        assert!(remove_connector(&out, "remote").is_err());
    }

    #[test]
    fn connector_enable_toggle_emits_disabled() {
        let text = append_connector("[]\n", &stdio_github()).expect("append connector");
        let disabled = set_connector_enabled(&text, "github", false).expect("disable");
        assert!(disabled.contains("      disabled: true\n"));
        let enabled = set_connector_enabled(&disabled, "github", true).expect("enable");
        assert_eq!(enabled, text);
        let again = set_connector_enabled(&disabled, "github", false).expect("disable again");
        assert_eq!(again, disabled);
        assert!(set_connector_enabled(&text, "missing", false).is_err());
    }

    #[test]
    fn connector_replace_refuses_duplicate_and_invalid() {
        let existing = ConnectorSpec {
            server: "other".to_owned(),
            transport: "streamable-http".to_owned(),
            url: Some("https://example.test/mcp".to_owned()),
            ..ConnectorSpec::default()
        };
        let text = append_connector("[]\n", &existing).expect("append other");
        let text = append_connector(&text, &stdio_github()).expect("append github");
        let mut collide = stdio_github();
        collide.server = "other".to_owned();
        let error = replace_connector(&text, "github", &collide).expect_err("duplicate rename");
        assert!(error.contains("mcp-other"));
        let mut invalid = stdio_github();
        invalid.command = None;
        assert!(replace_connector(&text, "github", &invalid).is_err());
        assert!(replace_connector(&text, "missing", &stdio_github()).is_err());
    }

    #[test]
    fn connector_parse_block_round_trips_append() {
        let spec = stdio_github();
        let text = append_connector("# header\n[]\n", &spec).expect("append connector");
        let (parsed, enabled) = parse_connector_block(&text, "github").expect("parse block");
        assert!(enabled);
        assert_eq!(parsed, spec);
        let http = ConnectorSpec {
            server: "remote".to_owned(),
            transport: "streamable-http".to_owned(),
            url: Some("https://example.test/mcp".to_owned()),
            ..ConnectorSpec::default()
        };
        let text = append_connector("[]\n", &http).expect("append http");
        let (parsed, enabled) = parse_connector_block(&text, "remote").expect("parse http");
        assert!(enabled);
        assert_eq!(parsed, http);
        assert!(parse_connector_block(&text, "github").is_err());
    }

    #[test]
    fn connector_round_trip_append_edit_remove_restores_original() {
        let original = "# header\n- id: llm-pi-ai\n  config:\n    providers: {}\n";
        let appended = append_connector(original, &stdio_github()).expect("append connector");
        let mut edited = stdio_github();
        edited.args = vec!["-y".to_owned(), "other-pkg".to_owned()];
        let edited_text = replace_connector(&appended, "github", &edited).expect("edit connector");
        assert!(edited_text.contains("other-pkg"));
        let restored = remove_connector(&edited_text, "github").expect("remove connector");
        assert_eq!(restored, original);
    }

    #[test]
    fn connector_replace_preserves_disabled_state() {
        let text = append_connector("[]\n", &stdio_github()).expect("append connector");
        let disabled = set_connector_enabled(&text, "github", false).expect("disable");
        let mut edited = stdio_github();
        edited.command = Some("uvx".to_owned());
        let out = replace_connector(&disabled, "github", &edited).expect("replace disabled");
        assert!(out.contains("      disabled: true\n"));
        assert!(out.contains("        command: \"uvx\"\n"));
    }

    #[test]
    fn has_entry_matches_only_exact_line_scalars() {        assert!(has_entry("- id: other\n", "other"));
        assert!(has_entry("  - id: other\n", "other"));
        assert!(has_entry("- id: \"quoted\"\n", "quoted"));
        assert!(has_entry("- id: 'single'\n", "single"));
        assert!(has_entry("- id: plain # trailing\n", "plain"));
        assert!(has_entry("- id: it's\n", "it's"));
        assert!(!has_entry("   - id: deep\n", "deep"));
        assert!(!has_entry("    - id: deeper\n", "deeper"));
        assert!(!has_entry("# - id: commented\n", "commented"));
        assert!(!has_entry("  # - id: commented\n", "commented"));
        assert!(!has_entry("- id: other\n", "office"));
        assert!(!has_entry("- id: other\n", "othe"));
        assert!(!has_entry("- identity: other\n", "identity"));
        assert!(!has_entry("", "anything"));
        assert!(!has_entry("- id: anything\n", ""));
    }

    #[test]
    fn read_patch_returns_an_empty_patch_for_a_missing_file() {
        let home = TempHome::new("read-missing");
        let patch = read_patch(home.path(), "sdk").expect("missing patch is empty");
        assert_eq!(patch.text, "");
        assert_eq!(patch.path, home.patch());
    }

    #[test]
    fn read_patch_reads_utf8_and_rejects_invalid_or_oversized_files() {
        let home = TempHome::new("read-bytes");
        fs::create_dir_all(home.patch().parent().expect("profile dir")).expect("create dirs");
        fs::write(home.patch(), "# header\n[]\n").expect("write patch");
        let patch = read_patch(home.path(), "sdk").expect("read patch");
        assert_eq!(patch.text, "# header\n[]\n");

        fs::write(home.patch(), [0xff, 0xfe, 0x00]).expect("write invalid utf8");
        let error = read_patch(home.path(), "sdk").expect_err("invalid utf8");
        assert!(error.contains("UTF-8"));

        fs::write(home.patch(), vec![b'#'; MAX_PATCH_BYTES + 1]).expect("write oversized patch");
        let error = read_patch(home.path(), "sdk").expect_err("oversized patch");
        assert!(error.contains("too large"));
    }

    #[test]
    fn apply_with_success_writes_new_text_and_keeps_a_backup() {
        let home = TempHome::new("apply-ok");
        let path = home.patch();
        fs::create_dir_all(path.parent().expect("profile dir")).expect("create dirs");
        fs::write(&path, "# old\n[]\n").expect("write old patch");
        let seen = RefCell::new(Vec::new());
        let backup = apply_with(
            Path::new("/repo"),
            home.path(),
            "sdk",
            "- id: new\n",
            |repo, home_arg, profile| {
                seen.borrow_mut().push((
                    repo.to_path_buf(),
                    home_arg.to_path_buf(),
                    profile.to_owned(),
                ));
                Ok(())
            },
        )
        .expect("apply succeeds");
        assert_eq!(backup, Some(home.backup()));
        assert_eq!(fs::read(&path).expect("read patch"), b"- id: new\n");
        assert_eq!(
            fs::read(home.backup()).expect("read backup"),
            b"# old\n[]\n"
        );
        assert_eq!(
            seen.into_inner(),
            vec![(
                PathBuf::from("/repo"),
                home.path().to_path_buf(),
                "sdk".to_owned()
            )]
        );
        assert!(leftovers(path.parent().expect("profile dir")).is_empty());
    }

    #[test]
    fn apply_with_failure_restores_the_previous_bytes() {
        let home = TempHome::new("apply-restore");
        let path = home.patch();
        fs::create_dir_all(path.parent().expect("profile dir")).expect("create dirs");
        fs::write(&path, "# old\n[]\n").expect("write old patch");
        let error = apply_with(
            Path::new("/repo"),
            home.path(),
            "sdk",
            "- broken\n",
            |_, _, _| Err("bad patch: boom".to_owned()),
        )
        .expect_err("validation fails");
        assert!(error.contains("bad patch: boom"));
        assert_eq!(
            fs::read(&path).expect("read restored patch"),
            b"# old\n[]\n"
        );
        assert_eq!(
            fs::read(home.backup()).expect("read backup"),
            b"# old\n[]\n"
        );
        assert!(leftovers(path.parent().expect("profile dir")).is_empty());
    }

    #[test]
    fn apply_with_failure_removes_a_newly_created_patch() {
        let home = TempHome::new("apply-new");
        let error = apply_with(Path::new("/repo"), home.path(), "sdk", "[]\n", |_, _, _| {
            Err("nope".to_owned())
        })
        .expect_err("validation fails");
        assert!(error.contains("nope"));
        assert!(!home.patch().exists());
        assert!(!home.backup().exists());
        assert!(leftovers(home.patch().parent().expect("profile dir")).is_empty());
    }

    #[test]
    fn apply_with_success_creates_directories_and_reports_no_backup() {
        let home = TempHome::new("apply-fresh");
        let backup = apply_with(Path::new("/repo"), home.path(), "sdk", "[]\n", |_, _, _| {
            Ok(())
        })
        .expect("apply succeeds");
        assert_eq!(backup, None);
        assert_eq!(fs::read(home.patch()).expect("read patch"), b"[]\n");
        assert!(!home.backup().exists());
        assert!(leftovers(home.patch().parent().expect("profile dir")).is_empty());
    }

    #[test]
    fn apply_rejects_oversized_text_before_writing() {
        let home = TempHome::new("apply-big");
        let text = "x".repeat(MAX_PATCH_BYTES + 1);
        let error = apply_with(Path::new("/repo"), home.path(), "sdk", &text, |_, _, _| {
            Ok(())
        })
        .expect_err("oversized patch");
        assert!(error.contains("too large"));
        assert!(!home.patch().exists());
    }

    #[test]
    fn apply_reports_a_missing_checkout_and_leaves_no_file() {
        let home = TempHome::new("apply-missing-repo");
        let missing = home.path().join("no-such-checkout");
        let result = apply(&missing, home.path(), "sdk", "[]\n");
        assert!(result.is_err());
        assert!(!home.patch().exists());
        assert!(!home.backup().exists());
    }

    #[test]
    fn provider_fixture_round_trip_add_present_remove_gone_with_backup() {
        let home = TempHome::new("provider-fixture");
        let path = home.patch();
        fs::create_dir_all(path.parent().expect("profile dir")).expect("create dirs");
        fs::write(&path, "# old\n[]\n").expect("write old patch");
        let spec = ProviderSpec {
            provider: "moonshotai".to_owned(),
            display_name: "Moonshot AI".to_owned(),
            api: None,
            base_url: Some("https://api.moonshot.ai/v1".to_owned()),
            api_key_env: "MOONSHOT_API_KEY".to_owned(),
            models: vec!["kimi-k3".to_owned()],
        };
        let added = append_provider("# old\n[]\n", &spec).expect("append provider");
        let backup = apply_with(Path::new("/repo"), home.path(), "sdk", &added, |_, _, _| Ok(()))
            .expect("apply add");
        assert_eq!(backup, Some(home.backup()));
        let on_disk = fs::read_to_string(&path).expect("read patched file");
        assert_eq!(on_disk, added);
        assert!(provider_present(&on_disk, "moonshotai"));
        assert_eq!(fs::read(home.backup()).expect("read backup"), b"# old\n[]\n");
        let parsed = parse_provider_block(&on_disk, "moonshotai").expect("parse back");
        assert_eq!(parsed, spec);

        let mut edited = spec.clone();
        edited.base_url = Some("https://example.test/v1".to_owned());
        let edited_text = replace_provider(&on_disk, "moonshotai", &edited).expect("edit provider");
        apply_with(Path::new("/repo"), home.path(), "sdk", &edited_text, |_, _, _| Ok(()))
            .expect("apply edit");
        let on_disk = fs::read_to_string(&path).expect("read edited file");
        assert_eq!(
            parse_provider_block(&on_disk, "moonshotai").expect("parse edited").base_url,
            edited.base_url
        );

        let removed = remove_provider(&on_disk, "moonshotai").expect("remove provider");
        apply_with(Path::new("/repo"), home.path(), "sdk", &removed, |_, _, _| Ok(()))
            .expect("apply remove");
        let on_disk = fs::read_to_string(&path).expect("read removed file");
        assert!(!provider_present(&on_disk, "moonshotai"));

        let rejected = apply_with(Path::new("/repo"), home.path(), "sdk", "- broken\n", |_, _, _| {
            Err("dump says no".to_owned())
        })
        .expect_err("validation refusal");
        assert!(rejected.contains("dump says no"));
        assert_eq!(fs::read_to_string(&path).expect("read restored file"), removed);
    }

    #[test]
    fn dump_result_reports_failures_and_skipped_patches() {
        let patch = Path::new("/home/user/.dsh/profiles/sdk/cordis.patch.yml");
        assert!(dump_result(true, Some(0), &[patch.to_path_buf()], "", "").is_ok());

        let failure = dump_result(false, Some(1), &[patch.to_path_buf()], "", "Cannot find package 'yaml'")
            .expect_err("failed dump");
        assert!(failure.contains("Cannot find package"));
        assert!(failure.contains("exit code 1"));

        let empty = dump_result(false, None, &[patch.to_path_buf()], "", "").expect_err("signalled dump");
        assert!(empty.contains("signal"));

        let warning = format!("dsh: [{}] patch: entry \"x\" not found\n", patch.display());
        let error = dump_result(true, Some(0), &[patch.to_path_buf()], "", &warning).expect_err("skipped patch");
        assert!(error.contains("skipped a patch"));
        assert!(error.contains("not found"));
    }

    #[test]
    fn dump_result_truncates_long_diagnostics() {
        let patch = Path::new("/home/user/.dsh/profiles/sdk/cordis.patch.yml");
        let long = "x".repeat(MAX_DETAIL_CHARS * 2);
        let failure = dump_result(false, Some(1), &[patch.to_path_buf()], "", &long).expect_err("failed dump");
        assert!(failure.chars().count() <= MAX_DETAIL_CHARS + 32);
    }


    #[test]
    fn plugin_entry_enable_appends_override_and_flips_existing() {
        let appended = set_plugin_entry_enabled("[]\n", "llm-zen-proxy", "@deepseek-ai/dsh-llm-zen-proxy", true)
            .expect("append override");
        assert!(appended.contains("- id: llm-zen-proxy\n"));
        assert!(appended.contains("disabled: false\n"));
        let again = set_plugin_entry_enabled(&appended, "llm-zen-proxy", "@deepseek-ai/dsh-llm-zen-proxy", true)
            .expect("idempotent enable");
        assert_eq!(again, appended);
        let disabled = set_plugin_entry_enabled(&appended, "llm-zen-proxy", "@deepseek-ai/dsh-llm-zen-proxy", false)
            .expect("disable");
        assert!(disabled.contains("disabled: true\n"));
        let inserted = "- insert:\n    - id: llm-zen-proxy\n      name: '@deepseek-ai/dsh-llm-zen-proxy'\n      disabled: true\n      config:\n        port: 8787\n";
        let flipped = set_plugin_entry_enabled(inserted, "llm-zen-proxy", "@deepseek-ai/dsh-llm-zen-proxy", true)
            .expect("flip inserted entry");
        assert!(flipped.contains("      disabled: false\n"), "{flipped}");
        assert!(flipped.contains("        port: 8787\n"), "config preserved: {flipped}");
        assert!(set_plugin_entry_enabled("[]", "", "pkg", true).is_err());
    }

    #[test]
    fn zen_provider_add_and_plugin_enable_share_one_patch_text() {
        let spec = ProviderSpec {
            provider: "opencode-zen-proxy".to_owned(),
            display_name: "OpenCode Zen (proxy)".to_owned(),
            api: Some("openai-completions".to_owned()),
            base_url: Some("http://127.0.0.1:8787/v1".to_owned()),
            api_key_env: "OPENCODE_API_KEY".to_owned(),
            models: vec!["muse-ember-1.1-free".to_owned()],
        };
        let with_provider = append_provider("[]\n", &spec).expect("append provider");
        assert!(!with_provider.contains("llm-zen-proxy"), "unchecked submit writes no plugin entry");
        let enabled = set_plugin_entry_enabled(&with_provider, "llm-zen-proxy", "@deepseek-ai/dsh-llm-zen-proxy", true)
            .expect("enable plugin");
        assert!(enabled.contains("- id: llm-zen-proxy\n"));
        assert!(enabled.contains("disabled: false\n"));
        let parsed = parse_provider_block(&enabled, "opencode-zen-proxy").expect("provider still parses");
        assert_eq!(parsed, spec);
    }

    #[test]
    fn scalars_quote_json_style_and_round_trip() {
        assert_eq!(yaml_scalar("office-kit"), "office-kit");
        assert_eq!(
            yaml_scalar("@deepseek-ai/dsh-office-kit"),
            "\"@deepseek-ai/dsh-office-kit\""
        );
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(yaml_scalar("9lives"), "\"9lives\"");
    }
}
