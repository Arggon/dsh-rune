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

mod environment;
mod preview;
mod tree;

pub use self::environment::read_environment;
pub use self::preview::{read_image, read_preview, write_file};
pub use self::tree::scan;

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
