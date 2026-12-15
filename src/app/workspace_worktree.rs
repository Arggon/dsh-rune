use std::path::{Path, PathBuf};

use rune::Tx;
use serde_json::Value;

use super::App;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WorktreeRemoteOp {
    Create {
        session_id: String,
        repo_root: PathBuf,
        name: String,
        new_branch: bool,
    },
    Restore {
        session_id: String,
        record: crate::session_state::RemovedWorktree,
        base_commit: String,
    },
    Enter {
        session_id: String,
        name: String,
    },
    Exit {
        session_id: String,
    },
}

fn worktree_error_prefix(message: &str) -> Option<&str> {
    let prefix = message.split_once(": ").map(|(prefix, _)| prefix)?;
    prefix
        .strip_prefix("WORKTREE_")
        .map(|_| prefix)
        .filter(|prefix| {
            prefix
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
        })
}

fn worktree_remote_unavailable(error: &crate::runtime::RpcError) -> bool {
    let code = error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .or_else(|| {
            error
                .data
                .as_ref()
                .and_then(|data| data.get("remoteUnsupported"))
        });
    if let Some(code) = code.and_then(Value::as_str) {
        let tail = code.rsplit('/').next().unwrap_or_default();
        if matches!(tail, "unavailable" | "unknown" | "unsupported")
            || code.contains("unknown namespace")
            || code.contains("unknown method")
        {
            return true;
        }
        if matches!(tail, "session-not-loaded" | "operation-failed") {
            return false;
        }
    }
    if worktree_error_prefix(&error.message).is_some() {
        return false;
    }
    let message = error.message.as_str();
    message.contains("unknown namespace")
        || message.contains("unknown method")
        || message.contains("is not available over a gateway connection")
        || message.contains("gateway/http-")
        || message.contains("gateway HTTP status")
        || message.contains("gateway rejected")
        || message.contains(": unavailable")
}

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
    #[cfg(test)]
    pub fn host_worktree_creations(&self) -> &[crate::model::session::WorktreeCreation] {
        &self.session.worktree_creations
    }

    #[cfg(test)]
    pub fn host_worktree_entered(&self) -> &[crate::model::session::EnteredWorktree] {
        &self.session.worktree_entered
    }

    #[cfg(test)]
    pub fn host_worktree_restore_candidates(
        &self,
    ) -> Vec<&crate::model::session::WorktreeCreation> {
        self.session
            .worktree_creations
            .iter()
            .filter(|creation| !Path::new(&creation.worktree.path).exists())
            .collect()
    }

    fn worktree_remote_dispatchable(&self) -> Option<String> {
        if !self.phase.is_ready() || self.bridge.is_none() || self.remote_origin().is_none() {
            return None;
        }
        let session_id = self.session.id.clone();
        (!session_id.is_empty()).then_some(session_id)
    }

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
        if let Some(session_id) = self.worktree_remote_dispatchable() {
            if self.worktree_remote_request.is_some() {
                return;
            }
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.worktree_create(&session_id, Some(&name), None, None);
            self.worktree_remote_request = Some((
                request,
                WorktreeRemoteOp::Create {
                    session_id: session_id.clone(),
                    repo_root: repo_root.clone(),
                    name: name.clone(),
                    new_branch,
                },
            ));
            tx.instant();
            return;
        }
        self.create_worktree_local(&repo_root, &name, new_branch, tx);
    }

    fn create_worktree_local(
        &mut self,
        repo_root: &Path,
        name: &str,
        new_branch: bool,
        tx: &mut Tx,
    ) {
        match crate::workspace_files::add_worktree(repo_root, name, new_branch) {
            Ok(entry) => {
                self.register_worktree_workspace(&entry.path);
                self.switch_session_to_worktree(&entry.path);
                self.notify(
                    crate::t!(
                        "notify.worktree_created",
                        branch = if entry.branch.is_empty() {
                            name.to_string()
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
        let head = crate::workspace_files::list_worktrees(&repo_root)
            .into_iter()
            .find(|entry| entry.path == path)
            .map(|entry| entry.head)
            .unwrap_or_default();
        match crate::workspace_files::remove_worktree(&repo_root, path) {
            Ok(()) => {
                self.session_state
                    .record_removed_worktree(crate::session_state::RemovedWorktree {
                        path: path.to_path_buf(),
                        branch: entry_branch.to_string(),
                        head,
                        repo_root: repo_root.clone(),
                    });
                self.session_state.save();
                self.notify(
                    crate::t!("notify.worktree_removed", branch = entry_branch),
                    tx,
                );
            }
            Err(error) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
    }

    pub fn restore_worktree_path(
        &mut self,
        record: &crate::session_state::RemovedWorktree,
        tx: &mut Tx,
    ) {
        let Some(repo_root) = crate::workspace_files::repo_toplevel(&record.repo_root) else {
            self.notify(
                crate::t!("notify.error.worktree", error = "not a git repository"),
                tx,
            );
            return;
        };
        if repo_root != record.repo_root {
            self.notify(
                crate::t!(
                    "notify.error.worktree",
                    error = crate::workspace_files::WorktreeError::RepoMismatch {
                        recorded: record.repo_root.clone(),
                        current: repo_root.clone(),
                    }
                ),
                tx,
            );
            return;
        }
        let base = if record.head.is_empty() {
            "HEAD".to_string()
        } else {
            record.head.clone()
        };
        let base_commit = if !record.head.is_empty() {
            record.head.clone()
        } else {
            crate::workspace_files::list_worktrees(&repo_root)
                .into_iter()
                .find(|entry| entry.path == repo_root)
                .map(|entry| entry.head)
                .filter(|head| !head.is_empty())
                .unwrap_or_default()
        };
        let base_is_full_sha = (base_commit.len() == 40 || base_commit.len() == 64)
            && base_commit.chars().all(|ch| ch.is_ascii_hexdigit());
        if base_is_full_sha && let Some(session_id) = self.worktree_remote_dispatchable() {
            if self.worktree_remote_request.is_some() {
                return;
            }
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.worktree_restore(
                &session_id,
                &record.path.display().to_string(),
                &record.branch,
                &base_commit,
                &record.repo_root.display().to_string(),
            );
            self.worktree_remote_request = Some((
                request,
                WorktreeRemoteOp::Restore {
                    session_id: session_id.clone(),
                    record: record.clone(),
                    base_commit,
                },
            ));
            tx.instant();
            return;
        }
        self.restore_worktree_local(&repo_root, record, &base, tx);
    }

    fn restore_worktree_local(
        &mut self,
        repo_root: &Path,
        record: &crate::session_state::RemovedWorktree,
        base: &str,
        tx: &mut Tx,
    ) {
        match crate::workspace_files::restore_worktree(
            repo_root,
            &record.repo_root,
            &record.path,
            &record.branch,
            base,
        ) {
            Ok(entry) => {
                self.session_state.forget_removed_worktree(&record.path);
                self.session_state.save();
                self.register_worktree_workspace(&entry.path);
                self.notify(
                    crate::t!("notify.worktree_restored", branch = record.branch),
                    tx,
                );
                self.refresh_inspector();
            }
            Err(error) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
    }

    pub fn enter_worktree_named(&mut self, name: &str, tx: &mut Tx) {
        if let Some(session_id) = self.worktree_remote_dispatchable() {
            if self.worktree_remote_request.is_some() {
                return;
            }
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.worktree_enter(&session_id, name);
            self.worktree_remote_request = Some((
                request,
                WorktreeRemoteOp::Enter {
                    session_id: session_id.clone(),
                    name: name.to_string(),
                },
            ));
            tx.instant();
            return;
        }
        self.enter_worktree_named_local(name, tx);
    }

    fn enter_worktree_named_local(&mut self, name: &str, tx: &mut Tx) {
        let source = PathBuf::from(self.session.workspace.clone());
        let Some(repo_root) = crate::workspace_files::repo_toplevel(&source) else {
            self.notify(
                crate::t!("notify.error.worktree", error = "not a git repository"),
                tx,
            );
            return;
        };
        let pool = repo_root.join(crate::workspace_files::WORKTREE_POOL);
        match crate::workspace_files::join_inside(&pool, name) {
            Ok(checkout) => {
                self.register_worktree_workspace(&checkout);
                self.switch_session_to_worktree(&checkout);
                self.refresh_inspector();
            }
            Err(error) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
    }

    pub fn exit_worktree(&mut self, tx: &mut Tx) {
        if self.worktree_remote_request.is_some() {
            return;
        }
        let Some(session_id) = self.worktree_remote_dispatchable() else {
            self.notify(
                crate::t!(
                    "notify.error.worktree",
                    error = "worktree exit needs a remote session"
                ),
                tx,
            );
            return;
        };
        let Some(bridge) = &self.bridge else { return };
        let request = bridge.worktree_exit(&session_id);
        self.worktree_remote_request = Some((request, WorktreeRemoteOp::Exit { session_id }));
        tx.instant();
    }

    pub(crate) fn fold_worktree_remote_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        let Some((request, ref op)) = self.worktree_remote_request else {
            return Err(result);
        };
        if request != id {
            return Err(result);
        }
        let op = op.clone();
        self.worktree_remote_request.take();
        match (&op, result) {
            (_, Ok(value)) => self.fold_worktree_remote_ok(&op, &value, tx),
            (
                WorktreeRemoteOp::Create {
                    repo_root,
                    name,
                    new_branch,
                    ..
                },
                Err(error),
            ) if worktree_remote_unavailable(&error) => {
                let repo_root = repo_root.clone();
                let name = name.clone();
                self.create_worktree_local(&repo_root, &name, *new_branch, tx);
            }
            (
                WorktreeRemoteOp::Restore {
                    record,
                    base_commit,
                    ..
                },
                Err(error),
            ) if worktree_remote_unavailable(&error) => {
                let repo_root = record.repo_root.clone();
                self.restore_worktree_local(&repo_root, record, base_commit, tx);
            }
            (WorktreeRemoteOp::Enter { name, .. }, Err(error))
                if worktree_remote_unavailable(&error) =>
            {
                let name = name.clone();
                self.enter_worktree_named_local(&name, tx);
            }
            (_, Err(error)) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
        Ok(())
    }

    fn fold_worktree_remote_ok(&mut self, op: &WorktreeRemoteOp, value: &Value, tx: &mut Tx) {
        let path = value
            .get("path")
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        match op {
            WorktreeRemoteOp::Create { .. } | WorktreeRemoteOp::Enter { .. } => {
                let Some(checkout) = path.map(PathBuf::from) else {
                    return;
                };
                let branch = value
                    .get("branch")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                self.register_worktree_workspace(&checkout);
                self.switch_session_to_worktree(&checkout);
                if matches!(op, WorktreeRemoteOp::Create { .. }) {
                    self.notify(crate::t!("notify.worktree_created", branch = branch), tx);
                }
                self.refresh_inspector();
            }
            WorktreeRemoteOp::Restore { record, .. } => {
                self.session_state.forget_removed_worktree(&record.path);
                self.session_state.save();
                let checkout = path
                    .map(PathBuf::from)
                    .unwrap_or_else(|| record.path.clone());
                self.register_worktree_workspace(&checkout);
                self.notify(
                    crate::t!("notify.worktree_restored", branch = record.branch),
                    tx,
                );
                self.refresh_inspector();
            }
            WorktreeRemoteOp::Exit { .. } => {
                let Some(repository_root) = value
                    .get("repositoryRoot")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty())
                    .map(PathBuf::from)
                else {
                    return;
                };
                self.switch_session_to_worktree(&repository_root);
                self.refresh_inspector();
            }
        }
    }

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
mod tests;

pub(crate) fn pool_relative_name(path: &std::path::Path) -> Option<String> {
    let pool = Path::new(crate::workspace_files::WORKTREE_POOL);
    let components: Vec<_> = path.components().collect();
    let pool_len = pool.components().count();
    for start in 0..components.len() {
        let window: Vec<_> = components[start..]
            .iter()
            .take(pool_len)
            .map(|c| c.as_os_str())
            .collect();
        let matches = window.len() == pool_len
            && pool
                .components()
                .zip(window.iter())
                .all(|(want, got)| want.as_os_str() == *got);
        if matches {
            return components
                .get(start + pool_len)
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .filter(|name| !name.is_empty());
        }
    }
    None
}
