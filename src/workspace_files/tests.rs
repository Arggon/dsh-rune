use super::*;
use crate::workspace_files::test_support::TempDir;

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
    for noise in [
        ".git",
        "node_modules",
        "target",
        ".cache",
        "dist",
        "build",
        "out",
        ".venv",
        "venv",
    ] {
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
    let relatives: Vec<&str> = entries
        .iter()
        .map(|entry| entry.relative.as_str())
        .collect();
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
    assert_eq!(entries[1].relative, "src/lib.rs");
    let a = &entries[3];
    assert!(!a.dir);
    assert_eq!(a.name, "a.txt");
}

#[test]
fn scan_places_nested_children_directly_beneath_their_folder() {
    let temp = TempDir::new("nested-order");
    temp.write("b-dir/a.txt", b"a");
    temp.write("b-dir/sub/deep.txt", b"deep");
    temp.dir("c-dir");
    temp.write("a-file.txt", b"file");

    let entries = scan(temp.path(), 100);
    let relatives: Vec<&str> = entries
        .iter()
        .map(|entry| entry.relative.as_str())
        .collect();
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

fn visible_relatives<'a>(
    entries: &'a [FileEntry],
    expanded: &std::collections::BTreeSet<String>,
) -> Vec<&'a str> {
    visible_entries(entries, expanded)
        .iter()
        .map(|row| row.entry.relative.as_str())
        .collect()
}

#[test]
fn flatten_default_collapsed_shows_only_root_rows() {
    let entries = flatten_fixture();
    let visible = visible_entries(&entries, &std::collections::BTreeSet::new());
    let relatives: Vec<&str> = visible
        .iter()
        .map(|row| row.entry.relative.as_str())
        .collect();
    assert_eq!(relatives, vec!["b-dir", "c-dir", "a-file.txt"]);
    assert!(visible.iter().all(|row| !row.expanded));
}

#[test]
fn flatten_expand_reveals_children_directly_beneath_folder() {
    let entries = flatten_fixture();
    let expanded: std::collections::BTreeSet<String> =
        ["b-dir"].into_iter().map(str::to_string).collect();
    let visible = visible_entries(&entries, &expanded);
    let relatives: Vec<&str> = visible
        .iter()
        .map(|row| row.entry.relative.as_str())
        .collect();
    // sub is revealed beneath b-dir; deep.txt stays hidden under sub.
    assert_eq!(
        relatives,
        vec!["b-dir", "b-dir/sub", "b-dir/a.txt", "c-dir", "a-file.txt"]
    );
    assert!(visible[0].expanded);
    assert!(!visible[1].expanded);
    assert_eq!(visible[1].entry.depth, 1);
}

#[test]
fn flatten_collapse_hides_children() {
    let entries = flatten_fixture();
    let mut expanded: std::collections::BTreeSet<String> = ["b-dir", "b-dir/sub"]
        .into_iter()
        .map(str::to_string)
        .collect();
    assert_eq!(visible_relatives(&entries, &expanded).len(), entries.len());
    expanded.remove("b-dir");
    assert_eq!(
        visible_relatives(&entries, &expanded),
        vec!["b-dir", "c-dir", "a-file.txt"]
    );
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
    assert!(!preview.truncated);
}

#[test]
fn preview_truncates_on_byte_cap() {
    let temp = TempDir::new("truncate");
    temp.write("ascii.txt", b"abcdef");
    let preview = read_preview(temp.path(), "ascii.txt", 3).expect("read preview");
    assert_eq!(preview.text, "abc");
    assert!(preview.truncated);

    temp.write("unicode.txt", "añb".as_bytes());
    let cut = read_preview(temp.path(), "unicode.txt", 2).expect("read preview");
    assert_eq!(cut.text, "a");
    assert!(cut.truncated);

    temp.write("empty.txt", b"");
    let empty = read_preview(temp.path(), "empty.txt", 16).expect("read preview");
    assert_eq!(empty.text, "");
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
    std::os::unix::fs::symlink(
        outside_dir.path().join("secret.txt"),
        workspace.join("linked.txt"),
    )
    .expect("create file symlink");

    let entries = scan(&workspace, 100);
    let relatives: Vec<&str> = entries
        .iter()
        .map(|entry| entry.relative.as_str())
        .collect();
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
    fs::create_dir_all(temp.path().join("src")).expect("create src");
    fs::write(temp.path().join("src/lib.rs"), "before").expect("seed file");
    write_file(temp.path(), "src/lib.rs", "after\n").expect("write file");
    assert_eq!(
        fs::read_to_string(temp.path().join("src/lib.rs")).expect("read file"),
        "after\n"
    );
    assert!(write_file(temp.path(), "../outside", "no").is_err());
    assert!(write_file(temp.path(), "/tmp/outside", "no").is_err());
}
#[test]
fn copy_uploads_copies_files_by_name_and_rejects_directories() {
    let root = TempDir::new("upload-root");
    let outside = TempDir::new("upload-src");
    let source = outside.write("report.md", b"hello");
    assert_eq!(
        copy_uploads(root.path(), std::slice::from_ref(&source)).expect("copy"),
        1
    );
    assert_eq!(
        fs::read(root.path().join("report.md")).expect("read back"),
        b"hello"
    );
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
    assert_eq!(
        file_url(Path::new("/work/my docs/a b.pdf")),
        "file:///work/my%20docs/a%20b.pdf"
    );
}

#[test]
fn join_inside_validates_copy_path_targets() {
    let root = Path::new("/work");
    assert_eq!(
        join_inside(root, "docs/report.pdf").expect("join"),
        Path::new("/work/docs/report.pdf")
    );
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
    assert_eq!(
        upload_conflicts(root.path(), &[source.clone(), fresh, source]),
        vec!["report.md".to_string()]
    );
}

#[test]
fn render_source_stays_inside_the_workspace() {
    let root = TempDir::new("render-root");
    root.write("docs/report.pdf", b"%PDF");
    assert!(
        render_source(root.path(), "docs/report.pdf")
            .expect("resolve")
            .ends_with("docs/report.pdf")
    );
    assert!(render_source(root.path(), "../escape.pdf").is_err());
    assert!(render_source(root.path(), "docs").is_err());
}

#[test]
fn restore_argv_attach_vs_recreate_at_base() {
    let path = Path::new("/repo/.agents/worktrees/fx");
    assert_eq!(
        super::environment::worktree_attach_argv(path, "fx"),
        vec![
            "worktree".to_string(),
            "add".to_string(),
            "/repo/.agents/worktrees/fx".to_string(),
            "fx".to_string()
        ]
    );
    assert_eq!(
        super::environment::worktree_add_at_argv(path, "fx", "abc123"),
        vec![
            "worktree".to_string(),
            "add".to_string(),
            "/repo/.agents/worktrees/fx".to_string(),
            "-b".to_string(),
            "fx".to_string(),
            "--".to_string(),
            "abc123".to_string()
        ]
    );
    assert!(
        !super::environment::worktree_add_at_argv(path, "fx", "abc123")
            .iter()
            .any(|a| a == "--force")
    );
}

#[test]
fn restore_guards_path_exists_locked_and_pool() {
    let path = Path::new("/repo/.agents/worktrees/fx");
    assert!(!super::environment::restore_path_is_free(path, |_| true));
    assert!(super::environment::restore_path_is_free(path, |_| false));
    let locked = vec![super::environment::WorktreeEntry {
        path: path.to_path_buf(),
        head: "h".into(),
        branch: "fx".into(),
        bare: false,
        detached: false,
        locked: true,
        prunable: false,
    }];
    assert!(super::environment::restore_target_locked(&locked, path));
    assert!(!super::environment::restore_target_locked(
        &locked,
        Path::new("/repo/.agents/worktrees/other")
    ));
    // Record-on-remove capture: list parse yields head+branch for the record.
    let entries = super::environment::parse_worktree_list(
        "worktree /repo/.agents/worktrees/fx\nHEAD deadbeefcafe\nbranch refs/heads/fx\n",
    );
    assert_eq!(entries[0].head, "deadbeefcafe");
    assert_eq!(entries[0].branch, "fx");
    assert_eq!(entries[0].path, path);
    // Pool containment for restore targets.
    assert!(path.starts_with(Path::new("/repo").join(WORKTREE_POOL)));
    assert!(!Path::new("/tmp/fx").starts_with(Path::new("/repo").join(WORKTREE_POOL)));
}
