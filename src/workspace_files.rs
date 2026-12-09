//! Workspace file tree, bounded text previews, and git environment facts.
//!
//! All filesystem and `git` access lives in this module. Callers run these
//! functions on worker threads and hand the returned values to the UI thread.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path};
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

/// Candidate entries collected before sorting. The walk is depth-first and the
/// tree is re-sorted breadth-first afterwards, so extra candidates are needed in
/// case a deep first branch fills the window before shallow siblings appear.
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

/// Walk `root` breadth-first, respecting `.gitignore`, `.ignore`, global git
/// excludes, and skipping hidden entries. The names in [`PRUNED_DIR_NAMES`] are
/// never descended into, and symlinks are reported neither as entries nor
/// followed. Directories sort before files at the same level, and each level
/// sorts case-insensitively by name.
///
/// At most `max` entries are returned. Collection stops after `max * 8`
/// candidates, capped at 20_000, so a huge tree costs bounded work. A missing or
/// unreadable root yields an empty vector; ignore-file errors are skipped.
///
/// # Arguments
///
/// * `root` - directory whose contents are listed.
/// * `max` - hard cap on returned rows.
///
/// # Returns
///
/// Tree rows in display order, or empty when nothing can be listed.
pub fn scan(root: &Path, max: usize) -> Vec<FileEntry> {
    if max == 0 || !root.is_dir() {
        return Vec::new();
    }
    let walk_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let collection_limit = max
        .saturating_mul(SCAN_OVERSAMPLE)
        .clamp(1, SCAN_COLLECTION_CEILING);
    let mut entries: Vec<FileEntry> = Vec::new();
    let walker = WalkBuilder::new(&walk_root)
        .hidden(true)
        .ignore(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(skip_entry)
        .build();
    for result in walker {
        let Ok(entry) = result else {
            continue;
        };
        if entry.depth() == 0 {
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let dir = file_type.is_dir();
        let Ok(relative) = entry.path().strip_prefix(&walk_root) else {
            continue;
        };
        let Some(relative) = slash_path(relative) else {
            continue;
        };
        let bytes = if dir {
            0
        } else {
            entry.metadata().map(|metadata| metadata.len()).unwrap_or(0)
        };
        entries.push(FileEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            relative,
            dir,
            depth: entry.depth() - 1,
            bytes,
        });
        if entries.len() >= collection_limit {
            break;
        }
    }
    entries.sort_by_cached_key(|entry| {
        (
            entry.depth,
            !entry.dir,
            entry.name.to_lowercase(),
            entry.name.clone(),
            entry.relative.clone(),
        )
    });
    entries.truncate(max);
    entries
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

/// Read `relative` beneath `root` and return its text, capped at `max_bytes`.
///
/// The target is canonicalized and must stay inside `root`, so absolute paths,
/// `..` segments, and symlinks resolving outside the workspace are refused. Only
/// regular files are read; a NUL byte in the first 8 KiB is treated as binary.
/// A file cut mid-sequence by the byte cap loses that incomplete final character
/// instead of failing; any other invalid UTF-8 is refused rather than replaced.
///
/// # Arguments
///
/// * `root` - workspace root directory.
/// * `relative` - slash- or platform-separated path below `root`.
/// * `max_bytes` - maximum number of content bytes to decode.
///
/// # Returns
///
/// The bounded preview, or an error carrying a short user-facing reason.
pub fn read_preview(root: &Path, relative: &str, max_bytes: usize) -> Result<Preview, String> {
    let requested = Path::new(relative);
    if relative.is_empty() || requested.as_os_str().is_empty() {
        return Err("select a file".to_string());
    }
    if requested.is_absolute() {
        return Err("path escapes the workspace".to_string());
    }
    if requested.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err("path escapes the workspace".to_string());
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| "workspace folder is unavailable".to_string())?;
    let canonical_target = canonical_root
        .join(requested)
        .canonicalize()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => "file not found".to_string(),
            _ => "cannot read this file".to_string(),
        })?;
    if canonical_target == canonical_root || !canonical_target.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    let metadata = fs::metadata(&canonical_target).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "file not found".to_string(),
        _ => "cannot read this file".to_string(),
    })?;
    if !metadata.is_file() {
        return Err("not a file".to_string());
    }
    let extension = canonical_target
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension == "pdf" {
        return pdf_preview(&canonical_target, metadata.len(), max_bytes);
    }
    if matches!(
        extension.as_str(),
        "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp"
            | "html" | "htm"
    ) {
        return office_preview(&canonical_target, metadata.len(), max_bytes);
    }
    let read_limit = max_bytes.saturating_add(1).max(BINARY_SNIFF_BYTES) as u64;
    let file = File::open(&canonical_target).map_err(|_| "cannot read this file".to_string())?;
    let mut bytes = Vec::new();
    file.take(read_limit)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read this file".to_string())?;
    let sniffed = bytes.len().min(BINARY_SNIFF_BYTES);
    if bytes[..sniffed].contains(&0) {
        return Err("binary file".to_string());
    }
    let truncated = bytes.len() > max_bytes;
    if truncated {
        bytes.truncate(max_bytes);
    }
    let text = decode_text(&bytes, truncated)?;
    Ok(Preview {
        text,
        bytes: metadata.len(),
        truncated,
    })
}


/// Extract a bounded text preview from a PDF with `pdftotext`.
fn pdf_preview(path: &Path, bytes: u64, max_bytes: usize) -> Result<Preview, String> {
    let output = Command::new("pdftotext")
        .args(["-layout", "-l", "10"])
        .arg(path)
        .arg("-")
        .stdin(Stdio::null())
        .output()
        .map_err(|_| "pdftotext is not available".to_string())?;
    if !output.status.success() {
        return Err("cannot read this PDF".to_string());
    }
    let truncated = output.stdout.len() > max_bytes;
    let slice = &output.stdout[..output.stdout.len().min(max_bytes)];
    let text = String::from_utf8_lossy(slice).into_owned();
    Ok(Preview {
        text,
        bytes,
        truncated,
    })
}


/// Convert an Office or HTML document to text with LibreOffice for a bounded preview.
fn office_preview(path: &Path, bytes: u64, max_bytes: usize) -> Result<Preview, String> {
    let dir = std::env::temp_dir().join(format!(
        "dsh-rune-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default()
    ));
    fs::create_dir_all(&dir).map_err(|_| "cannot prepare the preview".to_string())?;
    let output = Command::new("libreoffice")
        .args(["--headless", "--convert-to", "txt:Text", "--outdir"])
        .arg(&dir)
        .arg(path)
        .stdin(Stdio::null())
        .output();
    let result = (|| -> Result<Preview, String> {
        let output = output.map_err(|_| "LibreOffice is not available".to_string())?;
        if !output.status.success() {
            return Err("cannot read this document".to_string());
        }
        let converted = fs::read_dir(&dir)
            .map_err(|_| "cannot read the preview".to_string())?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|candidate| candidate.extension().is_some_and(|ext| ext == "txt"))
            .ok_or_else(|| "LibreOffice produced no text".to_string())?;
        let mut text = fs::read(&converted).map_err(|_| "cannot read the preview".to_string())?;
        let truncated = text.len() > max_bytes;
        text.truncate(max_bytes);
        Ok(Preview {
            text: String::from_utf8_lossy(&text)
                .trim_start_matches('\u{feff}')
                .to_string(),
            bytes,
            truncated,
        })
    })();
    let _ = fs::remove_dir_all(&dir);
    result
}

/// Read an image beneath `root`, refusing paths outside it or files over `max_bytes`.
pub fn read_image(root: &Path, relative: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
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
    if !target.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    let metadata = fs::metadata(&target).map_err(|_| "cannot read this file".to_string())?;
    if !metadata.is_file() {
        return Err("not a file".to_string());
    }
    if metadata.len() > max_bytes {
        return Err("image is too large to preview".to_string());
    }
    fs::read(&target).map_err(|_| "cannot read this file".to_string())
}

/// Replace one workspace file with UTF-8 text after checking that the path stays inside the root.
pub fn write_file(root: &Path, relative: &str, contents: &str) -> Result<(), String> {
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
    let target = canonical_root.join(requested);
    let parent = target
        .parent()
        .ok_or_else(|| "file has no parent directory".to_string())?
        .canonicalize()
        .map_err(|_| "file directory is unavailable".to_string())?;
    if !parent.starts_with(&canonical_root) {
        return Err("path escapes the workspace".to_string());
    }
    let temp = parent.join(format!(".rune-save-{}", std::process::id()));
    fs::write(&temp, contents)
        .and_then(|()| fs::rename(&temp, &target))
        .map_err(|error| {
            let _ = fs::remove_file(&temp);
            format!("could not save {relative}: {error}")
        })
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

/// Read git facts for `root` by running `git` without a shell.
///
/// Commands inherit the process environment and run with `root` as their working
/// directory. Output is bounded to 64 KiB and 200 lines, so a hostile repository
/// cannot force unbounded work. A non-repository, a missing `git`, or any failing
/// command yields the corresponding defaults: `worktree` keeps the directory
/// name, `branch` stays empty, and counters stay 0.
///
/// # Arguments
///
/// * `root` - workspace root, which may or may not be inside a git worktree.
///
/// # Returns
///
/// The environment facts, never an error.
pub fn read_environment(root: &Path) -> Environment {
    let mut environment = Environment {
        worktree: directory_name(root),
        ..Environment::default()
    };
    let Some(status) = run_git(root, &["status", "--porcelain=v1"]) else {
        return environment;
    };
    environment.changes = count_changed_paths(&status);
    if let Some(branch) = run_git(root, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        let branch = branch.trim();
        environment.branch = if branch == "HEAD" {
            "detached HEAD".to_string()
        } else {
            branch.to_string()
        };
    }
    if let Some(top_level) = run_git(root, &["rev-parse", "--show-toplevel"]) {
        let top_level = Path::new(top_level.trim());
        if let Some(name) = top_level.file_name() {
            environment.worktree = name.to_string_lossy().into_owned();
        }
    }
    let (added, removed) = diff_totals(root);
    environment.added = added;
    environment.removed = removed;
    environment
}

/// Ignore-crate entry filter: prune configured directory names and symlinks.
fn skip_entry(entry: &DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if entry.path_is_symlink() {
        return false;
    }
    let Some(file_type) = entry.file_type() else {
        return true;
    };
    if !file_type.is_dir() {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    !PRUNED_DIR_NAMES
        .iter()
        .any(|pruned| name.eq_ignore_ascii_case(pruned))
}

/// Join path components with `/`, rejecting anything that is not relative.
fn slash_path(path: &Path) -> Option<String> {
    let mut segments: Vec<std::borrow::Cow<'_, str>> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(segment) => segments.push(segment.to_string_lossy()),
            _ => return None,
        }
    }
    if segments.is_empty() {
        return None;
    }
    Some(segments.join("/"))
}

/// Decode preview bytes, dropping only a character cut by the byte cap.
fn decode_text(bytes: &[u8], truncated: bool) -> Result<String, String> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(strip_bom(text)),
        Err(error) if truncated && error.error_len().is_none() => {
            match std::str::from_utf8(&bytes[..error.valid_up_to()]) {
                Ok(text) => Ok(strip_bom(text)),
                Err(_) => Err("not valid UTF-8".to_string()),
            }
        }
        Err(_) => Err("not valid UTF-8".to_string()),
    }
}

/// Remove a leading UTF-8 byte-order mark.
fn strip_bom(text: &str) -> String {
    text.strip_prefix('\u{feff}').unwrap_or(text).to_string()
}

/// Run `git -C root <args>` and return bounded standard output, or `None`.
fn run_git(root: &Path, args: &[&str]) -> Option<String> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let mut output = Vec::new();
    {
        let mut bounded = (&mut stdout).take(GIT_OUTPUT_LIMIT as u64);
        bounded.read_to_end(&mut output).ok()?;
    }
    // Drain what the bound left behind so the child cannot block on a full pipe.
    io::copy(&mut stdout, &mut io::sink()).ok()?;
    if !child.wait().ok()?.success() {
        return None;
    }
    Some(first_lines(
        String::from_utf8_lossy(&output).as_ref(),
        GIT_LINE_LIMIT,
    ))
}

/// Keep the first `limit` lines of command output.
fn first_lines(text: &str, limit: usize) -> String {
    let mut kept = String::new();
    for line in text.lines().take(limit) {
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

/// Count non-empty `git status --porcelain` lines.
fn count_changed_paths(status: &str) -> u32 {
    saturate_u32(
        status
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count() as u64,
    )
}

/// Sum insertions and deletions across unstaged and staged diffs.
fn diff_totals(root: &Path) -> (u32, u32) {
    let mut added: u64 = 0;
    let mut removed: u64 = 0;
    for args in [
        &["diff", "--numstat"][..],
        &["diff", "--cached", "--numstat"][..],
    ] {
        let Some(numstat) = run_git(root, args) else {
            continue;
        };
        for line in numstat.lines() {
            let mut columns = line.split('\t');
            let (Some(added_column), Some(removed_column)) = (columns.next(), columns.next())
            else {
                continue;
            };
            let (Ok(added_value), Ok(removed_value)) =
                (added_column.parse::<u64>(), removed_column.parse::<u64>())
            else {
                continue;
            };
            added = added.saturating_add(added_value);
            removed = removed.saturating_add(removed_value);
        }
    }
    (saturate_u32(added), saturate_u32(removed))
}

/// Clamp a counter into the UI-facing range.
fn saturate_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Basename of `root`, falling back to the resolved directory name.
fn directory_name(root: &Path) -> String {
    if let Some(name) = root.file_name().filter(|name| !name.is_empty()) {
        return name.to_string_lossy().into_owned();
    }
    match root.canonicalize() {
        Ok(canonical) => canonical
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| canonical.to_string_lossy().into_owned()),
        Err(_) => root.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    /// Self-cleaning temporary workspace directory.
    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let unique = COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "dsh-rune-files-{}-{label}-{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }

        fn dir(&self, relative: &str) -> PathBuf {
            let path = self.path.join(relative);
            fs::create_dir_all(&path).expect("create temp subdir");
            path
        }

        fn write(&self, relative: &str, contents: &[u8]) -> PathBuf {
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

    fn git_available() -> bool {
        Command::new("git")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    fn git(dir: &Path, args: &[&str]) -> bool {
        Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
    }

    #[test]
    fn scan_skips_noise_and_orders_levels() {
        let temp = TempDir::new("scan");
        for noise in [".git", "node_modules", "target", ".cache", "dist", "build", "out", ".venv", "venv"] {
            temp.write(&format!("{noise}/noise.bin"), b"noise");
        }
        temp.dir("src");
        temp.write("README.md", b"readme");
        temp.write("a.txt", b"a");
        temp.write("B.txt", b"b");
        temp.write("z.txt", b"z");
        temp.write("src/main.rs", b"fn main() {}");
        temp.write("src/lib.rs", b"lib");
        temp.write("ignored.txt", b"ignored");
        temp.write("ignored-dir/kept.txt", b"kept");
        temp.write("also-ignored.txt", b"ignored");
        temp.write(".hidden.md", b"hidden");
        temp.write(".gitignore", b"ignored.txt\nignored-dir/\n");
        temp.write(".ignore", b"also-ignored.txt\n");

        let entries = scan(temp.path(), 100);
        let relatives: Vec<&str> = entries.iter().map(|entry| entry.relative.as_str()).collect();
        assert_eq!(
            relatives,
            vec![
                "src",
                "a.txt",
                "B.txt",
                "README.md",
                "z.txt",
                "src/lib.rs",
                "src/main.rs"
            ]
        );
        assert!(entries[0].dir);
        assert_eq!(entries[0].depth, 0);
        assert_eq!(entries[0].bytes, 0);
        let a = &entries[1];
        assert!(!a.dir);
        assert_eq!(a.name, "a.txt");
        assert_eq!(a.bytes, 1);
        assert_eq!(entries[5].depth, 1);
        assert_eq!(entries[5].relative, "src/lib.rs");
    }

    #[test]
    fn scan_caps_results_and_tolerates_bad_roots() {
        let temp = TempDir::new("cap");
        for name in ["a", "b", "c", "d", "e"] {
            temp.write(&format!("{name}.txt"), b"x");
        }
        let capped = scan(temp.path(), 3);
        assert_eq!(capped.len(), 3);
        assert_eq!(
            capped
                .iter()
                .map(|entry| entry.relative.as_str())
                .collect::<Vec<_>>(),
            vec!["a.txt", "b.txt", "c.txt"]
        );
        assert!(scan(temp.path(), 0).is_empty());
        let plain_file = temp.write("plain.txt", b"x");
        assert!(scan(&plain_file, 10).is_empty());
        assert!(scan(&temp.path().join("missing"), 10).is_empty());
    }

    #[test]
    fn preview_reads_text_and_strips_bom() {
        let temp = TempDir::new("preview");
        temp.write("note.txt", "\u{feff}hello\nworld".as_bytes());
        let preview = read_preview(temp.path(), "note.txt", 1024).expect("read preview");
        assert_eq!(preview.text, "hello\nworld");
        assert_eq!(preview.bytes, 14);
        assert!(!preview.truncated);
    }

    #[test]
    fn preview_truncates_on_byte_cap() {
        let temp = TempDir::new("truncate");
        temp.write("ascii.txt", b"abcdef");
        let preview = read_preview(temp.path(), "ascii.txt", 3).expect("read preview");
        assert_eq!(preview.text, "abc");
        assert_eq!(preview.bytes, 6);
        assert!(preview.truncated);

        temp.write("unicode.txt", "añb".as_bytes());
        let cut = read_preview(temp.path(), "unicode.txt", 2).expect("read preview");
        assert_eq!(cut.text, "a");
        assert_eq!(cut.bytes, 4);
        assert!(cut.truncated);

        temp.write("empty.txt", b"");
        let empty = read_preview(temp.path(), "empty.txt", 16).expect("read preview");
        assert_eq!(empty.text, "");
        assert_eq!(empty.bytes, 0);
        assert!(!empty.truncated);
    }

    #[test]
    fn preview_refuses_binary_and_invalid_utf8() {
        let temp = TempDir::new("binary");
        temp.write("binary.dat", b"head\0tail");
        assert_eq!(
            read_preview(temp.path(), "binary.dat", 1024).unwrap_err(),
            "binary file"
        );
        temp.write("invalid.dat", &[0xFF, 0xFE, 0x41]);
        assert_eq!(
            read_preview(temp.path(), "invalid.dat", 1024).unwrap_err(),
            "not valid UTF-8"
        );
    }

    #[test]
    fn preview_refuses_escapes_and_non_files() {
        let temp = TempDir::new("escape");
        let workspace = temp.dir("workspace");
        temp.write("outside.txt", b"secret");
        temp.dir("workspace/nested");
        temp.write("workspace/nested/inside.txt", b"inside");
        let outside = temp.path().join("outside.txt");

        assert_eq!(
            read_preview(&workspace, "../outside.txt", 1024).unwrap_err(),
            "path escapes the workspace"
        );
        assert_eq!(
            read_preview(&workspace, &outside.to_string_lossy(), 1024).unwrap_err(),
            "path escapes the workspace"
        );
        assert_eq!(
            read_preview(&workspace, "nested", 1024).unwrap_err(),
            "not a file"
        );
        assert_eq!(
            read_preview(&workspace, "missing.txt", 1024).unwrap_err(),
            "file not found"
        );
        assert_eq!(
            read_preview(&workspace, "", 1024).unwrap_err(),
            "select a file"
        );
        assert_eq!(
            read_preview(&temp.path().join("missing-workspace"), "x.txt", 1024).unwrap_err(),
            "workspace folder is unavailable"
        );
        let inside = read_preview(&workspace, "nested/inside.txt", 1024).expect("nested preview");
        assert_eq!(inside.text, "inside");
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_skipped_and_cannot_escape() {
        let temp = TempDir::new("symlink");
        let workspace = temp.dir("workspace");
        temp.write("workspace/real.txt", b"real");
        let outside_dir = TempDir::new("symlink-target");
        outside_dir.write("secret.txt", b"secret");
        std::os::unix::fs::symlink(outside_dir.path(), workspace.join("linked-dir"))
            .expect("create directory symlink");
        std::os::unix::fs::symlink(outside_dir.path().join("secret.txt"), workspace.join("linked.txt"))
            .expect("create file symlink");

        let entries = scan(&workspace, 100);
        let relatives: Vec<&str> = entries.iter().map(|entry| entry.relative.as_str()).collect();
        assert_eq!(relatives, vec!["real.txt"]);
        assert_eq!(
            read_preview(&workspace, "linked.txt", 1024).unwrap_err(),
            "path escapes the workspace"
        );
    }

    #[test]
    fn environment_reports_repository_facts() {
        if !git_available() {
            return;
        }
        let temp = TempDir::new("repo");
        temp.write("file.txt", b"one\n");
        if !git(temp.path(), &["init", "-q"]) {
            return;
        }
        if !git(temp.path(), &["add", "file.txt"]) {
            return;
        }
        let committed = git(
            temp.path(),
            &[
                "-c",
                "user.name=Rune Tests",
                "-c",
                "user.email=rune@example.com",
                "commit",
                "-q",
                "-m",
                "init",
            ],
        );
        if !committed {
            return;
        }
        temp.write("file.txt", b"one\ntwo\n");

        let environment = read_environment(temp.path());
        let expected_worktree = temp
            .path()
            .file_name()
            .expect("temp dir name")
            .to_string_lossy()
            .into_owned();
        assert_eq!(environment.worktree, expected_worktree);
        assert!(!environment.branch.is_empty());
        assert_ne!(environment.branch, "detached HEAD");
        assert_eq!(environment.changes, 1);
        assert_eq!(environment.added, 1);
        assert_eq!(environment.removed, 0);
    }

    #[test]
    fn environment_defaults_outside_repository() {
        let temp = TempDir::new("no-repo");
        if git(temp.path(), &["rev-parse", "--git-dir"]) {
            return;
        }
        let environment = read_environment(temp.path());
        assert_eq!(environment.branch, "");
        assert_eq!(environment.changes, 0);
        assert_eq!(environment.added, 0);
        assert_eq!(environment.removed, 0);
        assert_eq!(
            environment.worktree,
            temp.path()
                .file_name()
                .expect("temp dir name")
                .to_string_lossy()
        );
    }

    #[test]
    fn writes_inside_the_workspace_and_rejects_escapes() {
        let temp = TempDir::new("write");
        fs::create_dir_all(temp.path.join("src")).expect("create src");
        fs::write(temp.path.join("src/lib.rs"), "before").expect("seed file");
        write_file(&temp.path, "src/lib.rs", "after\n").expect("write file");
        assert_eq!(
            fs::read_to_string(temp.path.join("src/lib.rs")).expect("read file"),
            "after\n"
        );
        assert!(write_file(&temp.path, "../outside", "no").is_err());
        assert!(write_file(&temp.path, "/tmp/outside", "no").is_err());
    }
}
