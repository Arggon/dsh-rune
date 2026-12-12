//! Workspace file tree, bounded text previews, and git environment facts.
//!
//! All filesystem and `git` access lives in this module. Callers run these
//! functions on worker threads and hand the returned values to the UI thread.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use ignore::{DirEntry, WalkBuilder};

/// Directory names that are never walked, whatever the ignore files say.
const PRUNED_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".cache",
    "dist",
    "build",
    "out",
    ".venv",
    "venv",
];

/// Candidate entries collected before sorting. The walk is depth-first, so
/// extra candidates are needed in case a deep first branch fills the window
/// before following siblings appear.
const SCAN_OVERSAMPLE: usize = 8;

/// Hard ceiling on collected candidates, so a massive tree cannot stall a scan
/// that only needs a few hundred rows. `max` above this returns fewer entries.
const SCAN_COLLECTION_CEILING: usize = 20_000;

/// Bytes inspected for NUL content when deciding whether a file is binary.
const BINARY_SNIFF_BYTES: usize = 8 * 1024;

/// Maximum bytes captured from a `git` command's standard output.
const GIT_OUTPUT_LIMIT: usize = 64 * 1024;

/// Maximum lines consumed from a `git` command's standard output.
const GIT_LINE_LIMIT: usize = 200;

/// Copy uploaded files into the workspace root by file name.
///
/// Returns how many files were copied. Fails on the first source that is
/// missing, is not a regular file, or has no file name.
pub fn copy_uploads(root: &Path, sources: &[PathBuf]) -> Result<usize, String> {
    let mut copied = 0;
    for source in sources {
        let name = source
            .file_name()
            .ok_or_else(|| format!("cannot upload {}: no file name", source.display()))?;
        if !source.is_file() {
            return Err(format!("cannot upload {}: not a file", source.display()));
        }
        fs::copy(source, root.join(name))
            .map_err(|error| format!("cannot upload {}: {error}", source.display()))?;
        copied += 1;
    }
    Ok(copied)
}

/// Join a workspace-relative path onto root without touching the filesystem.
///
/// Rejects empty, absolute, and parent-traversing paths so callers can show a
/// validated absolute path (for example the tree row copy-path action).
pub fn join_inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let requested = Path::new(relative);
    if relative.is_empty()
        || requested.is_absolute()
        || requested.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("path escapes the workspace".to_string());
    }
    Ok(root.join(requested))
}

/// File names from sources whose copy target already exists under root.
///
/// Returns each conflicting name once, in first-seen order, so the caller can
/// ask before overwriting.
pub fn upload_conflicts(root: &Path, sources: &[PathBuf]) -> Vec<String> {
    let mut conflicts: Vec<String> = Vec::new();
    for source in sources {
        let Some(name) = source.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if root.join(name).exists() && !conflicts.iter().any(|seen| seen == name) {
            conflicts.push(name.to_string());
        }
    }
    conflicts
}

/// Ask before replacing existing workspace files during an upload.
///
/// Returns whether the user confirmed; a dialog that cannot open is an
/// error so the caller can abort instead of overwriting silently.
pub fn confirm_overwrite(names: &[String]) -> Result<bool, String> {
    let listed: Vec<String> = names.iter().take(6).cloned().collect();
    let mut text = format!(
        "Replace {} existing file(s)?\n\n{}",
        names.len(),
        listed.join("\n")
    );
    if names.len() > listed.len() {
        text.push_str(&format!("\nand {} more", names.len() - listed.len()));
    }
    let output = Command::new("zenity")
        .args([
            "--question",
            "--title=Overwrite files",
            "--ok-label=Overwrite",
            "--cancel-label=Cancel",
        ])
        .arg(format!("--text={text}"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("Could not open the overwrite confirmation: {error}"))?;
    if output.status.success() {
        return Ok(true);
    }
    match output.status.code() {
        Some(1) => Ok(false),
        code => Err(format!(
            "Overwrite confirmation failed ({})",
            code.map(|value| value.to_string())
                .unwrap_or_else(|| "no status".to_string())
        )),
    }
}

/// How a document preview can be rendered at full fidelity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderKind {
    /// Open the file itself through a file tab.
    Direct,
    /// Convert to PDF first, then open the conversion.
    Convert,
}

/// Classify a path by extension for rendered browser preview.
pub fn render_kind(path: &Path) -> Option<RenderKind> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "pdf" | "html" | "htm" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg"
        | "ico" | "avif" => Some(RenderKind::Direct),
        "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp" => {
            Some(RenderKind::Convert)
        }
        _ => None,
    }
}

/// Resolve a workspace-relative render source inside `root`.
pub fn render_source(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let requested = Path::new(relative);
    if relative.is_empty()
        || requested.is_absolute()
        || requested.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err("path escapes the workspace".to_string());
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace folder is unavailable".to_string())?;
    let target = canonical_root
        .join(requested)
        .canonicalize()
        .map_err(|_| "file not found".to_string())?;
    if target == canonical_root || !target.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    if !target.is_file() {
        return Err("not a file".to_string());
    }
    Ok(target)
}

/// Build a file URL for `path`, percent-encoding unsafe bytes.
pub fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                url.push(byte as char)
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

/// Convert a document to PDF in a fresh temp directory and return its path.
///
/// The caller owns the temp directory and removes it when done with the file.
pub fn converted_pdf(path: &Path) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!(
        "dsh-rune-render-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    ));
    fs::create_dir_all(&dir).map_err(|_| "cannot prepare the rendered preview".to_string())?;
    let output = Command::new("libreoffice")
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(&dir)
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "LibreOffice is not available".to_string())?;
    if !output.status.success() {
        let _ = fs::remove_dir_all(&dir);
        return Err("cannot render this document".to_string());
    }
    fs::read_dir(&dir)
        .map_err(|_| "cannot read the rendered preview".to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|candidate| candidate.extension().is_some_and(|ext| ext == "pdf"))
        .ok_or_else(|| "LibreOffice produced no PDF".to_string())
}

/// One flattened tree row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    /// Final path component.
    pub name: String,
    /// Path below the scan root, slash-separated, without a leading slash.
    pub relative: String,
    /// Whether the entry is a directory.
    pub dir: bool,
    /// Nesting below the root: root children are depth 0.
    pub depth: usize,
    /// File size in bytes; 0 for directories and unreadable files.
    pub bytes: u64,
}

/// Bounded preview of one text file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Decoded UTF-8 content, without a leading byte-order mark.
    pub text: String,
    /// Full file size in bytes, not the preview length.
    pub bytes: u64,
    /// Whether the content was cut at the byte cap.
    pub truncated: bool,
}

/// Git facts shown beside the workspace tree.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Environment {
    /// Current branch, or `detached HEAD`; empty outside a repository.
    pub branch: String,
    /// Basename of the git worktree root, or the directory name without git.
    pub worktree: String,
    /// Changed paths reported by `git status --porcelain`.
    pub changes: u32,
    /// Total insertions across unstaged and staged diffs; 0 when unavailable.
    pub added: u32,
    /// Total deletions across unstaged and staged diffs; 0 when unavailable.
    pub removed: u32,
}

mod environment;
mod preview;
mod tree;

pub use self::environment::{
    WORKTREE_POOL, WorktreeError, add_worktree, branch_exists, generated_worktree_name,
    list_worktrees, read_environment, remove_worktree, repo_toplevel, restore_worktree,
};
pub use self::preview::{read_image, read_preview, write_file};
pub use self::tree::{scan, visible_entries};

#[cfg(test)]
pub(crate) mod test_support {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Self-cleaning temporary directory for tests.
    pub(crate) struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        pub(crate) fn new(label: &str) -> Self {
            let unique = COUNTER.fetch_add(1, Ordering::SeqCst);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let path = std::env::temp_dir().join(format!(
                "dsh-rune-test-{}-{label}-{unique}-{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        pub(crate) fn path(&self) -> &Path {
            &self.path
        }

        pub(crate) fn dir(&self, relative: &str) -> PathBuf {
            let path = self.path.join(relative);
            fs::create_dir_all(&path).expect("create temp subdir");
            path
        }

        pub(crate) fn write(&self, relative: &str, contents: &[u8]) -> PathBuf {
            let path = self.path.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create parent dir");
            }
            fs::write(&path, contents).expect("write temp file");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

#[cfg(test)]
mod tests;
