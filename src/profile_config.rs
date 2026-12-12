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
pub use self::entries::*;
use self::helpers::*;
pub use self::provider::*;
pub use self::rune_overlay::*;

#[cfg(test)]
mod tests;
