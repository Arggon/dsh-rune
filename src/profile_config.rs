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
/// Input bound for one patch file, in bytes.
const MAX_PATCH_BYTES: usize = 4 * 1024 * 1024;
/// Longest diagnostic text reported to the UI.
const MAX_DETAIL_CHARS: usize = 2_000;
/// Bytes kept from each CLI output stream while draining it.
const MAX_STREAM_TAIL_BYTES: usize = 16 * 1024;
/// Package that mounts one external MCP server.
const MCP_CLIENT_PACKAGE: &str = "@deepseek-ai/dsh-mcp-client";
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
    let path = patch_path(home, profile);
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

/// Validate a profile by composing it with the CLI config dump.
///
/// Runs `node --import tsx/esm apps/cli/src/bin.ts --profile <profile>
/// --dump-config` with `repo_root` as the working directory and `DSH_HOME`
/// pointing at the absolute form of `home`, exactly like
/// `dsh_state::read_profile`. A missing checkout, CLI, or `node` is an error.
/// A dump that exits successfully but reports a skipped patch in this profile's
/// patch file is also an error, because the edit would silently have no effect.
///
/// # Errors
///
/// Returns an error when the command cannot start, exits unsuccessfully (with a
/// bounded tail of its output), or reports a warning for the profile patch.
pub fn validate(repo_root: &Path, home: &Path, profile: &str) -> Result<(), String> {
    let home = absolute(home);
    let patch_path = patch_path(&home, profile);
    let mut command = Command::new("node");
    command
        .args([
            "--import",
            "tsx/esm",
            CLI_ENTRY,
            "--profile",
            profile,
            "--dump-config",
        ])
        .current_dir(repo_root)
        .env("TSX_TSCONFIG_PATH", "apps/cli/tsconfig.json")
        .env("DSH_HOME", &home);
    let output = run_bounded(command)?;
    dump_result(
        output.status.success(),
        output.status.code(),
        &patch_path,
        &output.stdout,
        &output.stderr,
    )
}

/// Write `text` to the patch, keep the previous contents as a backup, and
/// validate the profile.
///
/// Parent directories are created. The new text is written to
/// `cordis.patch.yml.tmp-<pid>` beside the patch and then renamed over it, so a
/// reader never sees a partial file. When a patch already exists it is copied
/// to `cordis.patch.yml.bak` before the rename, replacing any older backup. If
/// validation fails the exact previous bytes are restored (or a newly created
/// file is removed) and the validation message is returned.
///
/// # Errors
///
/// Returns an error when the text or an existing patch exceeds 4 MiB, when a
/// directory, backup, temporary write, or rename fails, or when validation
/// rejects the new text. A failed restore is reported alongside the validation
/// error.
pub fn apply(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    text: &str,
) -> Result<Option<PathBuf>, String> {
    apply_with(repo_root, home, profile, text, validate)
}

/// `apply` with its validator injected, so tests can exercise the write,
/// backup, and rollback path without a Node checkout.
fn apply_with(
    repo_root: &Path,
    home: &Path,
    profile: &str,
    text: &str,
    validator: impl Fn(&Path, &Path, &str) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    if text.len() > MAX_PATCH_BYTES {
        return Err(format!(
            "the patch is too large: {} bytes (the limit is {} bytes)",
            text.len(),
            MAX_PATCH_BYTES
        ));
    }
    let path = patch_path(home, profile);
    let parent = path
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", path.display()))?;
    let previous = read_previous(&path)?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;

    let temporary = parent.join(format!("{}.tmp-{}", PATCH_FILE_NAME, std::process::id()));
    if let Err(error) = fs::write(&temporary, text.as_bytes()) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot write {}: {error}", temporary.display()));
    }
    let backup = parent.join(BACKUP_FILE_NAME);
    if let Some(bytes) = &previous {
        if let Err(error) = fs::write(&backup, bytes) {
            let _ = fs::remove_file(&temporary);
            return Err(format!("cannot write {}: {error}", backup.display()));
        }
    }
    if let Err(error) = fs::rename(&temporary, &path) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("cannot replace {}: {error}", path.display()));
    }

    match validator(repo_root, home, profile) {
        Ok(()) => Ok(previous.map(|_| backup)),
        Err(message) => {
            let detail = truncate(&message, MAX_DETAIL_CHARS);
            let restore = match previous {
                Some(bytes) => fs::write(&path, bytes)
                    .map_err(|error| format!("cannot restore {}: {error}", path.display())),
                None => remove_if_present(&path),
            };
            match restore {
                Ok(()) => Err(format!("the profile rejected the patch: {detail}")),
                Err(restore_error) => Err(format!(
                    "the profile rejected the patch: {detail}; the previous file could not be restored: {restore_error}"
                )),
            }
        }
    }
}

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

/// Path of `profile`'s patch under `home`.
fn patch_path(home: &Path, profile: &str) -> PathBuf {
    home.join("profiles").join(profile).join(PATCH_FILE_NAME)
}

/// `home` as an absolute path, falling back to the caller's value when the
/// process directory cannot be read.
fn absolute(home: &Path) -> PathBuf {
    if home.is_absolute() {
        home.to_path_buf()
    } else {
        std::path::absolute(home).unwrap_or_else(|_| home.to_path_buf())
    }
}

/// One finished CLI run with bounded tails of both streams.
struct CapturedOutput {
    status: ExitStatus,
    stdout: String,
    stderr: String,
}

/// Run `command` with both streams drained concurrently, keeping only each
/// stream's tail so a runaway dump cannot exhaust memory or deadlock.
fn run_bounded(mut command: Command) -> Result<CapturedOutput, String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| format!("cannot run node --import tsx/esm: {error}"))?;
    let stdout = child
        .stdout
        .take()
        .map(|stream| thread::spawn(move || read_tail(stream)));
    let stderr = child
        .stderr
        .take()
        .map(|stream| thread::spawn(move || read_tail(stream)));
    let status = match child.wait() {
        Ok(status) => status,
        Err(error) => {
            let _ = join_stream(stdout);
            let _ = join_stream(stderr);
            return Err(format!("cannot wait for node: {error}"));
        }
    };
    Ok(CapturedOutput {
        status,
        stdout: join_stream(stdout)?,
        stderr: join_stream(stderr)?,
    })
}

/// Drain one stream, retaining its last [`MAX_STREAM_TAIL_BYTES`] bytes.
fn read_tail(mut stream: impl Read) -> io::Result<String> {
    let mut tail = Vec::new();
    let mut buffer = [0u8; 8 * 1024];
    loop {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        tail.extend_from_slice(&buffer[..count]);
        if tail.len() > MAX_STREAM_TAIL_BYTES {
            let excess = tail.len() - MAX_STREAM_TAIL_BYTES;
            tail.drain(..excess);
        }
    }
    Ok(String::from_utf8_lossy(&tail).into_owned())
}

/// Wait for a stream reader and return its lossy text.
fn join_stream(handle: Option<JoinHandle<io::Result<String>>>) -> Result<String, String> {
    let Some(handle) = handle else {
        return Ok(String::new());
    };
    handle
        .join()
        .map_err(|_| "a node output reader panicked".to_owned())?
        .map_err(|error| format!("cannot read node output: {error}"))
}

/// Interpret a finished config dump. A successful dump that names the profile
/// patch in a warning is treated as a failure: the loader skipped that patch.
fn dump_result(
    success: bool,
    code: Option<i32>,
    patch: &Path,
    stdout: &str,
    stderr: &str,
) -> Result<(), String> {
    if !success {
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let code = code.map_or_else(|| "signal".to_owned(), |code| code.to_string());
        return Err(if detail.is_empty() {
            format!("the config dump failed (exit code {code})")
        } else {
            format!("{} (exit code {code})", truncate(detail, MAX_DETAIL_CHARS))
        });
    }
    let label = format!("[{}]", patch.display());
    if let Some(line) = stderr.lines().find(|line| line.contains(&label)) {
        return Err(format!(
            "the config dump skipped a patch: {}",
            truncate(line.trim(), MAX_DETAIL_CHARS)
        ));
    }
    Ok(())
}

/// Previous patch bytes, or `None` when the file does not exist.
fn read_previous(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(bytes) => {
            if bytes.len() > MAX_PATCH_BYTES {
                return Err(format!(
                    "the existing {} is too large to back up: {} bytes (the limit is {} bytes)",
                    path.display(),
                    bytes.len(),
                    MAX_PATCH_BYTES
                ));
            }
            Ok(Some(bytes))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

/// Remove a file that may already be gone.
fn remove_if_present(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot remove {}: {error}", path.display())),
    }
}

/// Truncate a diagnostic to `max_chars` characters.
fn truncate(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    let mut out: String = value.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The id on one candidate `- id:` line, provided the line has at most two
/// leading spaces.
fn entry_scalar(line: &str) -> Option<String> {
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
fn contains_entry(text: &str, id: &str) -> bool {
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
fn scalar_value(rest: &str) -> Option<String> {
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
fn double_quoted(value: &str) -> Option<String> {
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
fn single_quoted(value: &str) -> Option<String> {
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
fn strip_comment(value: &str) -> &str {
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
fn yaml_scalar(value: &str) -> String {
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
fn json_string(value: &str) -> String {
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
fn append_entry(text: &str, entry: &str) -> String {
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
fn validate_token(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{label} is empty"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters"));
    }
    Ok(())
}

/// Reject a required scalar that is blank or contains control characters.
fn validate_label(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} is missing"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label} contains control characters"));
    }
    Ok(())
}

/// Whether `server` is a valid MCP server name.
fn valid_server(server: &str) -> bool {
    let count = server.chars().count();
    (1..=MAX_SERVER_CHARS).contains(&count)
        && server
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
}

/// Whether `key` is a usable environment variable name.
fn valid_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Error shown when an id is already present in the patch.
fn duplicate_message(id: &str) -> String {
    format!(
        "the patch already contains an entry with id {id:?}; change it in the raw editor instead"
    )
}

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
            env: vec![("GITHUB_TOKEN".to_owned(), "ghp_example".to_owned())],
        };
        let out = append_connector("# header\n[]\n", &spec).expect("append connector");
        assert!(out.starts_with("# header\n"));
        assert!(!out.contains("[]"));
        assert!(out.contains("- insert:\n"));
        assert!(out.contains("    - id: mcp-github\n"));
        assert!(out.contains("      name: \"@deepseek-ai/dsh-mcp-client\"\n"));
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
            env: vec![("IGNORED".to_owned(), "x".to_owned())],
        };
        let out = append_connector("[]", &spec).expect("append connector");
        assert!(out.contains("        url: \"http://127.0.0.1:3000/mcp\"\n"));
        assert!(!out.contains("command:"));
        assert!(!out.contains("args:"));
        assert!(!out.contains("env:"));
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

    #[test]
    fn has_entry_matches_only_exact_line_scalars() {
        assert!(has_entry("- id: other\n", "other"));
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
    fn dump_result_reports_failures_and_skipped_patches() {
        let patch = Path::new("/home/user/.dsh/profiles/sdk/cordis.patch.yml");
        assert!(dump_result(true, Some(0), patch, "", "").is_ok());

        let failure = dump_result(false, Some(1), patch, "", "Cannot find package 'yaml'")
            .expect_err("failed dump");
        assert!(failure.contains("Cannot find package"));
        assert!(failure.contains("exit code 1"));

        let empty = dump_result(false, None, patch, "", "").expect_err("signalled dump");
        assert!(empty.contains("signal"));

        let warning = format!("dsh: [{}] patch: entry \"x\" not found\n", patch.display());
        let error = dump_result(true, Some(0), patch, "", &warning).expect_err("skipped patch");
        assert!(error.contains("skipped a patch"));
        assert!(error.contains("not found"));
    }

    #[test]
    fn dump_result_truncates_long_diagnostics() {
        let patch = Path::new("/home/user/.dsh/profiles/sdk/cordis.patch.yml");
        let long = "x".repeat(MAX_DETAIL_CHARS * 2);
        let failure = dump_result(false, Some(1), patch, "", &long).expect_err("failed dump");
        assert!(failure.chars().count() <= MAX_DETAIL_CHARS + 32);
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
