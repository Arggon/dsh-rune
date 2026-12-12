//! Local git worktree lifecycle for a Host workspace row.
//!
//! Creating a worktree of the row's repository mirrors the DSH Web
//! worktree service (`packages/experimental/worktree`): the checkout
//! lands in the `.agents/worktrees` pool under the repository root,
//! is named `dsh-…` by default, and the active session's working
//! directory switches into it. Removing runs
//! `git worktree remove` without `--force` after a native Zenity
//! confirmation. Host-record parity (session-log records, restore,
//! archive reclamation) still needs the wire and is out of scope.

use std::path::{Path, PathBuf};

use rune::Tx;

use super::App;

/// zenity `--entry` prompt for a worktree name; `None` when the user
/// cancels, zenity cannot open, or the entry is empty.
fn prompt_worktree_name(default_name: &str) -> Option<String> {
    let entry = format!("--entry-text={default_name}");
    let output = std::process::Command::new("zenity")
        .args([
            "--entry",
            "--title=Add worktree",
            "--text=Worktree name",
            entry.as_str(),
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let typed = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!typed.is_empty()).then_some(typed)
}

/// zenity `--question` confirmation for worktree removal, mirroring
/// the overwrite confirmation in `workspace_files::confirm_overwrite`:
/// the user must confirm explicitly; any failure to open the dialog
/// aborts. Never a silent removal.
fn confirm_remove_worktree(branch: &str, path: &Path) -> Result<bool, String> {
    let text = format!(
        "Remove worktree {branch}?\n\n{}\n\nThe branch is kept. Only a clean worktree can be removed.",
        path.display()
    );
    let output = std::process::Command::new("zenity")
        .args([
            "--question",
            "--title=Remove worktree",
            "--ok-label=Remove",
            "--cancel-label=Cancel",
        ])
        .arg(format!("--text={text}"))
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| format!("Could not open the removal confirmation: {error}"))?;
    if output.status.success() {
        return Ok(true);
    }
    match output.status.code() {
        Some(1) => Ok(false),
        code => Err(format!(
            "Removal confirmation failed ({})",
            code.map(|value| value.to_string())
                .unwrap_or_else(|| "no status".to_string())
        )),
    }
}

impl App {
    /// Create a worktree of `workspace_path`'s repository and switch
    /// the active session into it.
    ///
    /// The name comes from a native entry dialog seeded with a
    /// generated `dsh-` name; an empty entry (or a cancelled dialog)
    /// keeps the generated name. Validation, pool placement, and the
    /// git run live in the pure layer. On success the checkout is
    /// registered as a Host workspace when it is not already listed,
    /// and the session working directory switches through the existing
    /// `session/working-directory/set` path (`pending_cwd`, consumed
    /// before the next prompt). Without a live session the checkout
    /// and registration still land; only the switch is skipped.
    pub fn create_worktree_for(&mut self, workspace_path: &str, tx: &mut Tx) {
        let source = PathBuf::from(workspace_path);
        let Some(repo_root) = crate::workspace_files::repo_toplevel(&source) else {
            self.notify(
                crate::t!("notify.error.worktree", error = "not a git repository"),
                tx,
            );
            return;
        };
        let generated = crate::workspace_files::generated_worktree_name(&self.session.id);
        let name = prompt_worktree_name(&generated).unwrap_or(generated);
        let new_branch = !crate::workspace_files::branch_exists(&repo_root, &name);
        match crate::workspace_files::add_worktree(&repo_root, &name, new_branch) {
            Ok(entry) => {
                self.register_worktree_workspace(&entry.path);
                self.switch_session_to_worktree(&entry.path);
                self.notify(
                    crate::t!(
                        "notify.worktree_created",
                        branch = if entry.branch.is_empty() {
                            name.clone()
                        } else {
                            entry.branch
                        }
                    ),
                    tx,
                );
                self.refresh_inspector();
            }
            Err(error) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
    }

    /// Remove the worktree checkout at `path`, after confirmation.
    ///
    /// Only checkouts inside the pool of their repository may be
    /// removed from here, and only clean, unlocked, non-prunable
    /// entries: git itself also refuses a dirty worktree without
    /// `--force`, and that refusal surfaces as a typed error. The
    /// branch is kept. `entry_branch` is the display name for the
    /// confirmation and the success toast.
    pub fn remove_worktree_path(&mut self, path: &Path, entry_branch: &str, tx: &mut Tx) {
        let Some(repo_root) = crate::workspace_files::repo_toplevel(path) else {
            self.notify(
                crate::t!("notify.error.worktree", error = "not a git repository"),
                tx,
            );
            return;
        };
        let pool = repo_root.join(crate::workspace_files::WORKTREE_POOL);
        if crate::workspace_files::join_inside(&pool, "probe").is_err() || !path.starts_with(&pool)
        {
            self.notify(
                crate::t!(
                    "notify.error.worktree",
                    error = "worktree is outside the pool"
                ),
                tx,
            );
            return;
        }
        match confirm_remove_worktree(entry_branch, path) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
                return;
            }
        }
        match crate::workspace_files::remove_worktree(&repo_root, path) {
            Ok(()) => self.notify(
                crate::t!("notify.worktree_removed", branch = entry_branch),
                tx,
            ),
            Err(error) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
    }

    /// Register a worktree checkout in the Host workspace store when
    /// no row already names its canonical path. `create_workspace`
    /// always inserts a new row, so the dedup guard lives here.
    fn register_worktree_workspace(&mut self, checkout: &Path) {
        let target = checkout
            .canonicalize()
            .unwrap_or_else(|_| checkout.to_path_buf());
        if self
            .workspaces
            .iter()
            .any(|row| Path::new(&row.path) == target.as_path())
        {
            return;
        }
        let Some(home) = crate::history::home() else {
            return;
        };
        match crate::dsh_state::create_workspace(&home, &target, "") {
            Ok(workspace) if !self.workspaces.iter().any(|row| row.path == workspace.path) => {
                self.workspaces.push(workspace);
            }
            _ => {}
        }
    }

    /// Point the active session at a new worktree checkout.
    ///
    /// Only when a session is live (`session.id` set): the validated
    /// path goes through `pending_cwd`, which the send path applies
    /// with `session/working-directory/set` before the next prompt —
    /// the same path the workspace picker uses. The local session
    /// workspace string follows immediately so the inspector retargets,
    /// and the host event (`working-directory/change`) reconciles it.
    /// Without a live session the switch is skipped; the registration
    /// still stands.
    fn switch_session_to_worktree(&mut self, checkout: &Path) {
        if self.session.id.is_empty() {
            return;
        }
        let target = checkout.display().to_string();
        self.pending_cwd = Some(target.clone());
        self.session.workspace = target;
        self.inspector_root = None;
        self.files.clear();
        self.file_tree_expanded.clear();
        self.file_preview = None;
        self.selected_file = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_workspace(id: &str, path: &str) -> App {
        App {
            workspaces: vec![crate::dsh_state::Workspace {
                id: id.to_string(),
                title: "demo".to_string(),
                path: path.to_string(),
                session_ids: Vec::new(),
                is_default: false,
            }],
            ..App::default()
        }
    }

    #[test]
    fn create_worktree_refuses_a_non_repository_without_touching_the_draft() {
        let dir = std::env::temp_dir().join(format!("dsh-rune-wt-norepo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut app = app_with_workspace("ws-1", dir.to_str().expect("utf8 path"));
        app.draft = rune::TextEdit::new("keep me");
        let mut tx = Tx::default();
        app.create_worktree_for(dir.to_str().expect("utf8 path"), &mut tx);
        assert_eq!(app.draft.text, "keep me", "draft must stay untouched");
        assert_eq!(app.workspaces.len(), 1, "no workspace may be registered");
        assert!(app.pending_cwd.is_none(), "cwd must not move");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn switch_only_happens_with_a_live_session() {
        let mut app = App::default();
        let before = app.session.workspace.clone();
        app.switch_session_to_worktree(Path::new("/repo/.agents/worktrees/fx"));
        assert!(app.pending_cwd.is_none(), "no session, no switch");
        assert_eq!(app.session.workspace, before, "no session, workspace stays");

        app.session.id = "session-1".to_string();
        app.switch_session_to_worktree(Path::new("/repo/.agents/worktrees/fx"));
        assert_eq!(
            app.pending_cwd.as_deref(),
            Some("/repo/.agents/worktrees/fx")
        );
        assert_eq!(app.session.workspace, "/repo/.agents/worktrees/fx");
    }

    #[test]
    fn remove_refuses_a_path_outside_the_pool() {
        let mut app = app_with_workspace("ws-1", "/repo");
        let mut tx = Tx::default();
        app.remove_worktree_path(Path::new("/elsewhere/wt"), "fx", &mut tx);
        assert_eq!(app.workspaces.len(), 1);
    }

    #[test]
    fn registration_deduplicates_by_canonical_path() {
        // Seeded row already names the checkout: registration is a no-op
        // and never reaches the store.
        let mut app = app_with_workspace("ws-1", "/repo/.agents/worktrees/fx");
        app.register_worktree_workspace(Path::new("/repo/.agents/worktrees/fx"));
        assert_eq!(app.workspaces.len(), 1);
    }
}
