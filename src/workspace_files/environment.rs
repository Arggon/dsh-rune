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

/// Ignore-crate entry filter: prune configured directory names and symlinks.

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
