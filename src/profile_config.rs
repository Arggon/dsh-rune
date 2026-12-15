use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread::{self, JoinHandle};

const PATCH_FILE_NAME: &str = "cordis.patch.yml";
const BACKUP_FILE_NAME: &str = "cordis.patch.yml.bak";
const RUNE_OVERLAY_FILE_NAME: &str = "rune.cordis.patch.yml";
const MAX_PATCH_BYTES: usize = 4 * 1024 * 1024;
const MAX_DETAIL_CHARS: usize = 2_000;
const MAX_STREAM_TAIL_BYTES: usize = 16 * 1024;
const MCP_MANAGER_SERVER_PACKAGE: &str = "@deepseek-ai/dsh-mcp-manager/server";
const MAX_SERVER_CHARS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patch {
    pub path: PathBuf,
    pub text: String,
}

pub fn read_patch(home: &Path, profile: &str) -> Result<Patch, String> {
    read_patch_at(&patch_path(home, profile))
}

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
