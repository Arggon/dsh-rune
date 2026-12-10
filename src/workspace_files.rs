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
        let name = source.file_name().ok_or_else(|| format!("cannot upload {}: no file name", source.display()))?;
        if !source.is_file() {
            return Err(format!("cannot upload {}: not a file", source.display()));
        }
        fs::copy(source, root.join(name)).map_err(|error| format!("cannot upload {}: {error}", source.display()))?;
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
    let mut text = format!("Replace {} existing file(s)?\n\n{}", names.len(), listed.join("\n"));
    if names.len() > listed.len() {
        text.push_str(&format!("\nand {} more", names.len() - listed.len()));
    }
    let output = Command::new("zenity")
        .args(["--question", "--title=Overwrite files", "--ok-label=Overwrite", "--cancel-label=Cancel"])
        .arg(format!("--text={text}"))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("Could not open the overwrite confirmation: {error}"))?;
    if output.status.success() {
        return Ok(true);
    }
    match output.status.code() {
        Some(1) => Ok(false),
        code => Err(format!("Overwrite confirmation failed ({})", code.map(|value| value.to_string()).unwrap_or_else(|| "no status".to_string()))),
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
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default().to_ascii_lowercase();
    match extension.as_str() {
        "pdf" | "html" | "htm" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" => Some(RenderKind::Direct),
        "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp" => Some(RenderKind::Convert),
        _ => None,
    }
}

/// Resolve a workspace-relative render source inside `root`.
pub fn render_source(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let requested = Path::new(relative);
    if relative.is_empty() || requested.is_absolute() || requested.components().any(|component| matches!(component, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
        return Err("path escapes the workspace".to_string());
    }
    let canonical_root = root.canonicalize().map_err(|_| "workspace folder is unavailable".to_string())?;
    let target = canonical_root.join(requested).canonicalize().map_err(|_| "file not found".to_string())?;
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
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => url.push(byte as char),
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

/// Convert a document to PDF in a fresh temp directory and return its path.
///
/// The caller owns the temp directory and removes it when done with the file.
pub fn converted_pdf(path: &Path) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("dsh-rune-render-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| duration.as_nanos()).unwrap_or_default()));
    fs::create_dir_all(&dir).map_err(|_| "cannot prepare the rendered preview".to_string())?;
    let output = Command::new("libreoffice").args(["--headless", "--convert-to", "pdf", "--outdir"]).arg(&dir).arg(path).stdin(Stdio::null()).output().map_err(|_| "LibreOffice is not available".to_string())?;
    if !output.status.success() {
        let _ = fs::remove_dir_all(&dir);
        return Err("cannot render this document".to_string());
    }
    fs::read_dir(&dir).map_err(|_| "cannot read the rendered preview".to_string())?.filter_map(Result::ok).map(|entry| entry.path()).find(|candidate| candidate.extension().is_some_and(|ext| ext == "pdf")).ok_or_else(|| "LibreOffice produced no PDF".to_string())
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

pub use self::environment::read_environment;
pub use self::preview::{read_image, read_preview, write_file};
pub use self::tree::{scan, visible_entries};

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
    fn scan_skips_noise_and_orders_depth_first() {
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
        // Depth-first pre-order: the src children sit directly beneath src,
        // before the root files that follow it.
        assert_eq!(
            relatives,
            vec![
                "src",
                "src/lib.rs",
                "src/main.rs",
                "a.txt",
                "B.txt",
                "README.md",
                "z.txt"
            ]
        );
        assert!(entries[0].dir);
        assert_eq!(entries[0].depth, 0);
        assert_eq!(entries[0].bytes, 0);
        assert_eq!(entries[1].relative, "src/lib.rs");
        assert_eq!(entries[1].depth, 1);
        let a = &entries[3];
        assert!(!a.dir);
        assert_eq!(a.name, "a.txt");
        assert_eq!(a.bytes, 1);
    }

    #[test]
    fn scan_places_nested_children_directly_beneath_their_folder() {
        let temp = TempDir::new("nested-order");
        temp.write("b-dir/a.txt", b"a");
        temp.write("b-dir/sub/deep.txt", b"deep");
        temp.dir("c-dir");
        temp.write("a-file.txt", b"file");

        let entries = scan(temp.path(), 100);
        let relatives: Vec<&str> = entries.iter().map(|entry| entry.relative.as_str()).collect();
        // Folders before files only among siblings: b-dir and c-dir precede
        // a-file.txt at the root, but c-dir waits below b-dir's whole subtree,
        // and b-dir/sub precedes b-dir/a.txt inside b-dir.
        assert_eq!(
            relatives,
            vec![
                "b-dir",
                "b-dir/sub",
                "b-dir/sub/deep.txt",
                "b-dir/a.txt",
                "c-dir",
                "a-file.txt"
            ]
        );
        let depths: Vec<usize> = entries.iter().map(|entry| entry.depth).collect();
        assert_eq!(depths, vec![0, 1, 2, 1, 0, 0]);
    }

    fn flatten_fixture() -> Vec<FileEntry> {
        let entry = |name: &str, relative: &str, dir: bool, depth: usize| FileEntry {
            name: name.to_string(),
            relative: relative.to_string(),
            dir,
            depth,
            bytes: 0,
        };
        vec![
            entry("b-dir", "b-dir", true, 0),
            entry("sub", "b-dir/sub", true, 1),
            entry("deep.txt", "b-dir/sub/deep.txt", false, 2),
            entry("a.txt", "b-dir/a.txt", false, 1),
            entry("c-dir", "c-dir", true, 0),
            entry("a-file.txt", "a-file.txt", false, 0),
        ]
    }

    fn visible_relatives<'a>(entries: &'a [FileEntry], expanded: &std::collections::BTreeSet<String>) -> Vec<&'a str> {
        visible_entries(entries, expanded).iter().map(|row| row.entry.relative.as_str()).collect()
    }

    #[test]
    fn flatten_default_collapsed_shows_only_root_rows() {
        let entries = flatten_fixture();
        let visible = visible_entries(&entries, &std::collections::BTreeSet::new());
        let relatives: Vec<&str> = visible.iter().map(|row| row.entry.relative.as_str()).collect();
        assert_eq!(relatives, vec!["b-dir", "c-dir", "a-file.txt"]);
        assert!(visible.iter().all(|row| !row.expanded));
    }

    #[test]
    fn flatten_expand_reveals_children_directly_beneath_folder() {
        let entries = flatten_fixture();
        let expanded: std::collections::BTreeSet<String> = ["b-dir"].into_iter().map(str::to_string).collect();
        let visible = visible_entries(&entries, &expanded);
        let relatives: Vec<&str> = visible.iter().map(|row| row.entry.relative.as_str()).collect();
        // sub is revealed beneath b-dir; deep.txt stays hidden under sub.
        assert_eq!(relatives, vec!["b-dir", "b-dir/sub", "b-dir/a.txt", "c-dir", "a-file.txt"]);
        assert!(visible[0].expanded);
        assert!(!visible[1].expanded);
        assert_eq!(visible[1].entry.depth, 1);
    }

    #[test]
    fn flatten_collapse_hides_children() {
        let entries = flatten_fixture();
        let mut expanded: std::collections::BTreeSet<String> = ["b-dir", "b-dir/sub"].into_iter().map(str::to_string).collect();
        assert_eq!(visible_relatives(&entries, &expanded).len(), entries.len());
        expanded.remove("b-dir");
        assert_eq!(visible_relatives(&entries, &expanded), vec!["b-dir", "c-dir", "a-file.txt"]);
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
    #[test]
    fn copy_uploads_copies_files_by_name_and_rejects_directories() {
        let root = TempDir::new("upload-root");
        let outside = TempDir::new("upload-src");
        let source = outside.write("report.md", b"hello");
        assert_eq!(copy_uploads(root.path(), std::slice::from_ref(&source)).expect("copy"), 1);
        assert_eq!(fs::read(root.path().join("report.md")).expect("read back"), b"hello");
        let dir = outside.dir("subdir");
        assert!(copy_uploads(root.path(), &[dir]).is_err());
        assert!(copy_uploads(root.path(), &[outside.path().join("missing.txt")]).is_err());
    }

    #[test]
    fn render_kind_and_file_url_cover_documents() {
        assert_eq!(render_kind(Path::new("a.PDF")), Some(RenderKind::Direct));
        assert_eq!(render_kind(Path::new("a.html")), Some(RenderKind::Direct));
        assert_eq!(render_kind(Path::new("a.docx")), Some(RenderKind::Convert));
        assert_eq!(render_kind(Path::new("a.rs")), None);
        assert_eq!(file_url(Path::new("/work/my docs/a b.pdf")), "file:///work/my%20docs/a%20b.pdf");
    }

    #[test]
    fn join_inside_validates_copy_path_targets() {
        let root = Path::new("/work");
        assert_eq!(join_inside(root, "docs/report.pdf").expect("join"), Path::new("/work/docs/report.pdf"));
        assert!(join_inside(root, "../escape.pdf").is_err());
        assert!(join_inside(root, "/etc/passwd").is_err());
        assert!(join_inside(root, "").is_err());
    }

    #[test]
    fn upload_conflicts_lists_existing_targets_once() {
        let root = TempDir::new("conflict-root");
        let outside = TempDir::new("conflict-src");
        root.write("report.md", b"old");
        let source = outside.write("report.md", b"new");
        let fresh = outside.write("fresh.md", b"fresh");
        assert_eq!(upload_conflicts(root.path(), &[source.clone(), fresh, source]), vec!["report.md".to_string()]);
    }

    #[test]
    fn render_source_stays_inside_the_workspace() {
        let root = TempDir::new("render-root");
        root.write("docs/report.pdf", b"%PDF");
        assert!(render_source(root.path(), "docs/report.pdf").expect("resolve").ends_with("docs/report.pdf"));
        assert!(render_source(root.path(), "../escape.pdf").is_err());
        assert!(render_source(root.path(), "docs").is_err());
    }

}
