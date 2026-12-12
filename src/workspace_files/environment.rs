use super::*;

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

/// Run `git -C root <args>` and return bounded standard output, or `None`.
pub(super) fn run_git(root: &Path, args: &[&str]) -> Option<String> {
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
pub(super) fn first_lines(text: &str, limit: usize) -> String {
    let mut kept = String::new();
    for line in text.lines().take(limit) {
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

/// Count non-empty `git status --porcelain` lines.
pub(super) fn count_changed_paths(status: &str) -> u32 {
    saturate_u32(
        status
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count() as u64,
    )
}

/// Sum insertions and deletions across unstaged and staged diffs.
pub(super) fn diff_totals(root: &Path) -> (u32, u32) {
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
pub(super) fn saturate_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Basename of `root`, falling back to the resolved directory name.
pub(super) fn directory_name(root: &Path) -> String {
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

/// Subdirectory of the repository root holding Rune-managed worktree
/// checkouts. Mirrors the DSH Web worktree service pool default
/// (`directory: '.agents/worktrees'` in
/// `packages/experimental/worktree/src/index.ts`), so a checkout made
/// by either client lands where the other expects it.
pub const WORKTREE_POOL: &str = ".agents/worktrees";

/// Prefix of automatically generated worktree branch and checkout
/// names. Mirrors the DSH Web worktree service default
/// (`namePrefix: 'dsh-'`).
pub const WORKTREE_NAME_PREFIX: &str = "dsh-";

/// One registered worktree from `git worktree list --porcelain`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorktreeEntry {
    /// Absolute checkout path (`worktree <path>` line).
    pub path: PathBuf,
    /// Commit the checkout is at (`HEAD <sha>` line); empty when absent.
    pub head: String,
    /// Short branch name without `refs/heads/`; empty when the entry
    /// is detached or bare.
    pub branch: String,
    /// Whether the entry is a bare repository (`bare` line).
    pub bare: bool,
    /// Whether the entry is detached (`detached` line).
    pub detached: bool,
    /// Whether the entry is locked (`locked` line, with optional reason).
    pub locked: bool,
    /// Whether git reports the entry prunable (`prunable ...` line).
    pub prunable: bool,
}

impl WorktreeEntry {
    /// Removable locally: not bare, locked, or prunable (Web `removal.ts`).
    pub fn removable(&self) -> bool {
        !self.bare && !self.locked && !self.prunable
    }
}

/// Why a local worktree operation was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorktreeError {
    /// The caller-supplied name is not a safe relative branch and
    /// checkout name.
    InvalidName(String),
    /// The computed checkout path escapes the worktree pool.
    PathEscapesPool(PathBuf),
    /// The checkout path already exists on disk.
    PathExists(PathBuf),
    /// The branch to create already exists.
    BranchExists(String),
    /// Bare, locked, or prunable.
    NotRemovable(PathBuf),
    /// Locked registration refuses restore (Web `WORKTREE_LOCKED`).
    Locked(PathBuf),
    /// Recorded root no longer matches the current top level.
    RepoMismatch { recorded: PathBuf, current: PathBuf },
    /// Git missing/failing; carries bounded stderr tail.
    GitFailed(String),
}

impl std::fmt::Display for WorktreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorktreeError::InvalidName(name) => write!(f, "invalid worktree name: {name}"),
            WorktreeError::PathEscapesPool(path) => {
                write!(f, "worktree path escapes the pool: {}", path.display())
            }
            WorktreeError::PathExists(path) => {
                write!(f, "worktree path already exists: {}", path.display())
            }
            WorktreeError::BranchExists(branch) => {
                write!(f, "worktree branch already exists: {branch}")
            }
            WorktreeError::NotRemovable(path) => {
                write!(f, "worktree is not removable: {}", path.display())
            }
            WorktreeError::Locked(path) => {
                write!(f, "worktree registration is locked: {}", path.display())
            }
            WorktreeError::RepoMismatch { recorded, current } => write!(
                f,
                "recorded repository {} does not match current repository {}",
                recorded.display(),
                current.display()
            ),
            WorktreeError::GitFailed(detail) => write!(f, "git worktree failed: {detail}"),
        }
    }
}

impl std::error::Error for WorktreeError {}

/// Validate a worktree name like Web `relativePath` + no leading dash.
pub fn validate_worktree_name(name: &str) -> Result<(), WorktreeError> {
    if name.is_empty()
        || name.starts_with('-')
        || name.contains('\\')
        || name.contains(':')
        || name
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(WorktreeError::InvalidName(name.to_string()));
    }
    Ok(())
}

/// Checkout path for `name` inside the pool under `repo_root`, guarded
/// by the shared `join_inside` check so a name can never escape the
/// pool directory. Does not touch the filesystem.
pub fn worktree_checkout_path(repo_root: &Path, name: &str) -> Result<PathBuf, WorktreeError> {
    validate_worktree_name(name)?;
    let pool = repo_root.join(WORKTREE_POOL);
    join_inside(&pool, name).map_err(|_| WorktreeError::PathEscapesPool(pool.join(name)))
}

/// Generate a worktree name like the DSH Web service
/// (`generatedWorktreeName` in `name.ts`): the `dsh-` prefix, the
/// first eight hex digits of the first UUID in the session id, a
/// hyphen, and four random hex digits; a session id without a UUID
/// gets eight random hex digits after the prefix. The name is unique
/// only with high probability, so creation still rejects an existing
/// branch or path.
pub fn generated_worktree_name(session_id: &str) -> String {
    let lowered = session_id.to_lowercase();
    let segments: Vec<&str> = lowered.split('-').collect();
    let uuid_prefix = segments.windows(5).find_map(|window| {
        let lens: Vec<usize> = window.iter().map(|part| part.len()).collect();
        let hex = window
            .iter()
            .all(|part| part.chars().all(|ch| ch.is_ascii_hexdigit()));
        (lens == [8, 4, 4, 4, 12] && hex).then_some(window[0])
    });
    match uuid_prefix {
        Some(prefix) => format!("{WORKTREE_NAME_PREFIX}{prefix}-{}", random_hex(2)),
        None => format!("{WORKTREE_NAME_PREFIX}{}", random_hex(4)),
    }
}

/// `bytes` random bytes as `2 * bytes` lower-case hex digits read
/// from `/dev/urandom`, falling back to a clock/pid mix when the
/// device is unavailable.
fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    let filled = std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut buf))
        .is_ok();
    if !filled {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let seed = nanos ^ u128::from(std::process::id()).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for (index, byte) in buf.iter_mut().enumerate() {
            *byte = (seed >> ((index % 16) * 8)) as u8;
        }
    }
    buf.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// argv (after `git -C <root>`) of `git worktree list --porcelain`.
///
/// Kept as the single grammar source for the listing; `list_worktrees`
/// spells the same argv inline for `run_git`, and tests pin both.
#[allow(dead_code)]
pub fn worktree_list_argv() -> Vec<String> {
    ["worktree", "list", "--porcelain"]
        .iter()
        .map(|arg| (*arg).to_string())
        .collect()
}

/// argv (after `git -C <root>`) of `git worktree add <path> -b <branch>`:
/// create branch `branch` at the repository HEAD in a new checkout at
/// `path`. Pure builder; see `add_worktree` for the runner.
pub fn worktree_add_argv(path: &Path, branch: &str) -> Vec<String> {
    vec![
        "worktree".into(),
        "add".into(),
        path.to_string_lossy().into_owned(),
        "-b".into(),
        branch.into(),
    ]
}

/// argv (after `git -C <root>`) of `git worktree add <path> <branch>`:
/// attach the existing branch `branch` in a new checkout at `path`.
/// Pure builder; see `add_worktree` for the runner.
pub fn worktree_attach_argv(path: &Path, branch: &str) -> Vec<String> {
    vec![
        "worktree".into(),
        "add".into(),
        path.to_string_lossy().into_owned(),
        branch.into(),
    ]
}

/// argv (after `git -C <root>`) of `git worktree remove -- <path>`.
/// Never `--force`: git refuses a dirty or locked checkout and that
/// refusal surfaces as [`WorktreeError::GitFailed`]. The branch is
/// kept. Pure builder; see `remove_worktree` for the runner.
pub fn worktree_remove_argv(path: &Path) -> Vec<String> {
    vec![
        "worktree".into(),
        "remove".into(),
        "--".into(),
        path.to_string_lossy().into_owned(),
    ]
}

/// argv of `git worktree add <path> -b <branch> <base>`: recreate
/// `branch` at `base`; pure builder, see `restore_worktree`.
pub fn worktree_add_at_argv(path: &Path, branch: &str, base: &str) -> Vec<String> {
    vec![
        "worktree".into(),
        "add".into(),
        path.to_string_lossy().into_owned(),
        "-b".into(),
        branch.into(),
        "--".into(),
        base.into(),
    ]
}

/// Env vars cleared before worktree git runs (Web `GIT_ENV`).
pub const WORKTREE_GIT_ENV_CLEAR: &str = "GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR GIT_INDEX_FILE GIT_OBJECT_DIRECTORY GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_CONFIG GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT GIT_CEILING_DIRECTORIES GIT_PREFIX GIT_SHALLOW_FILE GIT_GRAFT_FILE GIT_REPLACE_REF_BASE GIT_ATTR_SOURCE";

/// Whether `path` may be created, given an existence probe.
pub fn restore_path_is_free(path: &Path, exists: impl Fn(&Path) -> bool) -> bool {
    !exists(path)
}

/// Whether `path` still has a locked registration in `entries`.
pub fn restore_target_locked(entries: &[WorktreeEntry], path: &Path) -> bool {
    entries
        .iter()
        .any(|entry| entry.path == path && entry.locked)
}

/// Parse `git worktree list --porcelain` into entries (blank-separated).
pub fn parse_worktree_list(porcelain: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    let mut current: Option<WorktreeEntry> = None;
    for line in porcelain.lines() {
        if line.is_empty() {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            continue;
        }
        if let Some(path) = line.strip_prefix("worktree ") {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            current = Some(WorktreeEntry {
                path: PathBuf::from(path),
                head: String::new(),
                branch: String::new(),
                bare: false,
                detached: false,
                locked: false,
                prunable: false,
            });
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        if let Some(head) = line.strip_prefix("HEAD ") {
            entry.head = head.trim().to_string();
        } else if let Some(branch) = line.strip_prefix("branch refs/heads/") {
            entry.branch = branch.trim().to_string();
        } else if line == "detached" {
            entry.detached = true;
        } else if line == "bare" {
            entry.bare = true;
        } else if line == "locked" || line.starts_with("locked ") {
            entry.locked = true;
        } else if line == "prunable" || line.starts_with("prunable ") {
            entry.prunable = true;
        }
    }
    if let Some(entry) = current.take() {
        entries.push(entry);
    }
    entries
}

/// Run one worktree mutation; failure carries bounded `forge::stderr_tail`.
fn run_worktree_git(root: &Path, argv: &[String]) -> Result<String, WorktreeError> {
    let mut command = Command::new("git");
    command
        .args("-c core.hooksPath=/dev/null -c core.fsmonitor=false".split(' '))
        .arg("-C")
        .arg(root)
        .args(argv)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LFS_SKIP_SMUDGE", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for key in WORKTREE_GIT_ENV_CLEAR.split(' ') {
        command.env_remove(key);
    }
    let mut child = command
        .spawn()
        .map_err(|error| WorktreeError::GitFailed(error.to_string()))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| WorktreeError::GitFailed("git stdout was not captured".to_string()))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| WorktreeError::GitFailed("git stderr was not captured".to_string()))?;
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        {
            let mut bounded = (&mut stderr).take(GIT_OUTPUT_LIMIT as u64);
            bounded.read_to_end(&mut buf).ok();
        }
        io::copy(&mut stderr, &mut io::sink()).ok();
        buf
    });
    let mut out = Vec::new();
    {
        let mut bounded = (&mut stdout).take(GIT_OUTPUT_LIMIT as u64);
        bounded.read_to_end(&mut out).ok();
    }
    io::copy(&mut stdout, &mut io::sink()).ok();
    let err = err_thread.join().unwrap_or_default();
    let status = child
        .wait()
        .map_err(|error| WorktreeError::GitFailed(error.to_string()))?;
    let stdout_text = String::from_utf8_lossy(&out).into_owned();
    if status.success() {
        Ok(stdout_text)
    } else {
        let stderr_text = String::from_utf8_lossy(&err).into_owned();
        let tail: String = crate::forge::stderr_tail(&stderr_text, &stdout_text)
            .chars()
            .take(300)
            .collect();
        Err(WorktreeError::GitFailed(format!(
            "git {} exited {}; {tail}",
            argv.join(" "),
            status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "by signal".to_string())
        )))
    }
}

/// Repository top level containing `root` (`git rev-parse
/// --show-toplevel`), or `None` outside a repository.
pub fn repo_toplevel(root: &Path) -> Option<PathBuf> {
    let top = run_git(root, &["rev-parse", "--show-toplevel"])?;
    let top = top.trim();
    // `run_git` trims to the first GIT_LINE_LIMIT lines; the top level
    // is a single line, so anything past it cannot occur.
    (!top.is_empty()).then(|| PathBuf::from(top.lines().next().unwrap_or(top)))
}

/// Whether `refs/heads/<branch>` already exists in the repository at
/// `root`.
pub fn branch_exists(root: &Path, branch: &str) -> bool {
    let reference = format!("refs/heads/{branch}");
    run_git(root, &["show-ref", "--verify", "--quiet", &reference]).is_some()
}

/// Registered worktrees of the repository containing `root`, via
/// `git worktree list --porcelain`. Empty (not an error) when git or
/// the repository is unavailable, matching `read_environment`.
pub fn list_worktrees(root: &Path) -> Vec<WorktreeEntry> {
    match run_git(root, &["worktree", "list", "--porcelain"]) {
        Some(output) => parse_worktree_list(&output),
        None => Vec::new(),
    }
}

/// Create the pool directory under `repo_root` when missing and, only
/// for a pool this call created, drop a self-ignoring `.gitignore`
/// (`*`) into it with `create_new` semantics, mirroring the DSH Web
/// service's `prepareDirectory`. An existing pool keeps its files
/// untouched.
pub fn ensure_pool_gitignore(repo_root: &Path) -> Result<(), WorktreeError> {
    use std::io::Write as _;
    let pool = repo_root.join(WORKTREE_POOL);
    let existed = pool.is_dir();
    std::fs::create_dir_all(&pool).map_err(|error| WorktreeError::GitFailed(error.to_string()))?;
    if existed {
        return Ok(());
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(pool.join(".gitignore"))
    {
        Ok(mut file) => file
            .write_all(b"*\n")
            .map_err(|error| WorktreeError::GitFailed(error.to_string())),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(WorktreeError::GitFailed(error.to_string())),
    }
}

/// Create a pool worktree at `repo_root` (expected `--show-toplevel`).
pub fn add_worktree(
    repo_root: &Path,
    name: &str,
    new_branch: bool,
) -> Result<WorktreeEntry, WorktreeError> {
    let path = worktree_checkout_path(repo_root, name)?;
    if path.exists() {
        return Err(WorktreeError::PathExists(path));
    }
    if new_branch && branch_exists(repo_root, name) {
        return Err(WorktreeError::BranchExists(name.to_string()));
    }
    ensure_pool_gitignore(repo_root)?;
    let argv = if new_branch {
        worktree_add_argv(&path, name)
    } else {
        worktree_attach_argv(&path, name)
    };
    run_worktree_git(repo_root, &argv)?;
    Ok(list_worktrees(repo_root)
        .into_iter()
        .find(|entry| entry.path == path)
        .unwrap_or(WorktreeEntry {
            path: path.clone(),
            head: String::new(),
            branch: name.to_string(),
            bare: false,
            detached: false,
            locked: false,
            prunable: false,
        }))
}

/// Remove `path` without `--force`; branch kept (see `WorktreeError`).
pub fn remove_worktree(repo_root: &Path, path: &Path) -> Result<(), WorktreeError> {
    let entries = list_worktrees(repo_root);
    let blocked = entries
        .iter()
        .find(|entry| entry.path == path)
        .is_some_and(|entry| !entry.removable());
    if blocked {
        return Err(WorktreeError::NotRemovable(path.to_path_buf()));
    }
    let argv = worktree_remove_argv(path);
    run_worktree_git(repo_root, &argv)?;
    Ok(())
}

/// Restore at recorded `path`: attach the branch if kept, else
/// create it at `base` (recorded head, else HEAD; caller resolves).
/// Refuses existing dir, outside-pool path, root mismatch, locked
/// registration. Non-force; uncommitted changes not recovered. Repo filters apply; only runner env + `-c` prefix mirror Web.
pub fn restore_worktree(
    repo_root: &Path,
    recorded_repo_root: &Path,
    path: &Path,
    branch: &str,
    base: &str,
) -> Result<WorktreeEntry, WorktreeError> {
    if recorded_repo_root != repo_root {
        return Err(WorktreeError::RepoMismatch {
            recorded: recorded_repo_root.to_path_buf(),
            current: repo_root.to_path_buf(),
        });
    }
    let pool = repo_root.join(WORKTREE_POOL);
    if !path.starts_with(&pool) || join_inside(&pool, "probe").is_err() {
        return Err(WorktreeError::PathEscapesPool(path.to_path_buf()));
    }
    if !restore_path_is_free(path, Path::exists) {
        return Err(WorktreeError::PathExists(path.to_path_buf()));
    }
    let entries = list_worktrees(repo_root);
    if restore_target_locked(&entries, path) {
        return Err(WorktreeError::Locked(path.to_path_buf()));
    }
    let branch_kept = branch_exists(repo_root, branch);
    if !branch_kept {
        validate_worktree_name(branch)?;
    }
    ensure_pool_gitignore(repo_root)?;
    let argv = if branch_kept {
        worktree_attach_argv(path, branch)
    } else {
        worktree_add_at_argv(path, branch, base)
    };
    run_worktree_git(repo_root, &argv)?;
    Ok(list_worktrees(repo_root)
        .into_iter()
        .find(|entry| entry.path == path)
        .unwrap_or(WorktreeEntry {
            path: path.to_path_buf(),
            head: String::new(),
            branch: branch.to_string(),
            bare: false,
            detached: false,
            locked: false,
            prunable: false,
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_string()).collect()
    }

    #[test]
    fn worktree_name_validation_matches_web_relative_path() {
        for ok in ["feature-x", "dsh-abc123", "team/branch"] {
            assert_eq!(validate_worktree_name(ok), Ok(()), "{ok}");
        }
        for bad in [
            "", "-dash", "a\\b", "a:b", "../up", "a//b", "/abs", "a/", ".", "..",
        ] {
            assert!(validate_worktree_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn checkout_path_stays_inside_pool() {
        let root = Path::new("/repo");
        assert_eq!(
            worktree_checkout_path(root, "feature-x").expect("inside"),
            Path::new("/repo/.agents/worktrees/feature-x")
        );
        assert!(worktree_checkout_path(root, "../escape").is_err());
        assert!(worktree_checkout_path(root, "a/../../escape").is_err());
    }

    #[test]
    fn generated_name_uses_uuid_prefix_and_dsh_prefix() {
        let name = generated_worktree_name("session-1F2e3A4b-1234-5678-9abc-def012345678-x");
        assert!(name.starts_with("dsh-1f2e3a4b-"), "{name}");
        assert_eq!(name.len(), "dsh-1f2e3a4b-".len() + 4, "{name}");
        assert!(
            name["dsh-1f2e3a4b-".len()..]
                .chars()
                .all(|ch| ch.is_ascii_hexdigit()),
            "{name}"
        );
        let plain = generated_worktree_name("plain-id");
        assert!(plain.starts_with("dsh-"), "{plain}");
        assert_eq!(plain.len(), "dsh-".len() + 8, "{plain}");
        assert!(
            plain["dsh-".len()..]
                .chars()
                .all(|ch| ch.is_ascii_hexdigit()),
            "{plain}"
        );
    }

    #[test]
    fn argv_builders_match_git_worktree_grammar() {
        let path = Path::new("/repo/.agents/worktrees/fx");
        assert_eq!(
            worktree_add_argv(path, "fx"),
            argv(&["worktree", "add", "/repo/.agents/worktrees/fx", "-b", "fx"])
        );
        assert_eq!(
            worktree_attach_argv(path, "fx"),
            argv(&["worktree", "add", "/repo/.agents/worktrees/fx", "fx"])
        );
        assert_eq!(
            worktree_remove_argv(path),
            argv(&["worktree", "remove", "--", "/repo/.agents/worktrees/fx"])
        );
        assert_eq!(
            worktree_list_argv(),
            argv(&["worktree", "list", "--porcelain"])
        );
        assert!(
            !worktree_remove_argv(path)
                .iter()
                .any(|arg| arg == "--force"),
            "remove must never force"
        );
    }

    #[test]
    fn porcelain_parser_reads_every_field_kind() {
        // Shape captured from `git worktree list --porcelain` (git 2.56)
        // in this repository, extended with the bare, detached, locked,
        // and prunable variants the same command emits elsewhere.
        let porcelain = "\
worktree /repo
HEAD d7b77e3a1b42f292420c76c9013c4ee9f6252db3
branch refs/heads/main

worktree /repo/.agents/worktrees/fx
HEAD 0123456789abcdef0123456789abcdef01234567
branch refs/heads/fx

worktree /tmp/bare.git
bare

worktree /repo/detached
HEAD aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
detached

worktree /repo/locked-one
HEAD bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
branch refs/heads/locked-one
locked reason here

worktree /gone
HEAD cccccccccccccccccccccccccccccccccccccccc
prunable gitdir file points to non-existent location
";
        let entries = parse_worktree_list(porcelain);
        assert_eq!(entries.len(), 6);
        assert_eq!(entries[0].branch, "main");
        assert_eq!(entries[0].head, "d7b77e3a1b42f292420c76c9013c4ee9f6252db3");
        assert!(entries[0].removable());
        assert_eq!(entries[1].branch, "fx");
        assert!(entries[1].removable());
        assert!(entries[2].bare && !entries[2].removable());
        assert!(entries[3].detached && entries[3].branch.is_empty());
        assert!(entries[4].locked && !entries[4].removable());
        assert!(entries[5].prunable && !entries[5].removable());
    }

    #[test]
    fn porcelain_parser_tolerates_garbage_and_missing_trailing_blank() {
        assert!(parse_worktree_list("").is_empty());
        assert!(parse_worktree_list("garbage\n\nmore garbage\n").is_empty());
        let one = parse_worktree_list("worktree /only\nHEAD deadbeef\n");
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].path, PathBuf::from("/only"));
        assert_eq!(one[0].head, "deadbeef");
    }
}
