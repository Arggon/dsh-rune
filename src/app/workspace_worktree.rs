//! Local git worktree lifecycle for a Host workspace row, plus the
//! Host-first dispatch for worktree writes.
//!
//! Creating a worktree of the row's repository mirrors the DSH Web
//! worktree service (`packages/experimental/worktree`): the checkout
//! lands in the `.agents/worktrees` pool under the repository root,
//! is named `dsh-…` by default, and the active session's working
//! directory switches into it. Removing runs `git worktree remove`
//! without `--force` after a native Zenity confirmation and records
//! the checkout in the local session state so it can be restored at
//! the same directory; restoring never moves the calling session.
//!
//! Writes dispatch Host-first in remote mode with an active session
//! (`worktrees/createRemote` / `enterRemote` / `restoreRemote` /
//! `exitRemote`, service key `worktrees`): the Host performs the git
//! operation under the session's sandbox policy, records the creation
//! or entry in the session log (folded by follow — never appended
//! here), and returns the checkout, which this module registers and
//! switches to exactly like the local path. A typed unavailable
//! answer (namespace/method absent, gateway unavailable) falls back
//! ONCE to the local git operation below (the forge-twin precedent);
//! a concrete `worktrees/operation-failed` carrying a `WORKTREE_*`
//! prefix surfaces as a typed toast with NO local retry, because the
//! Host may already have retained branch/filesystem artifacts and a
//! local retry could double-create. Removal stays local: the Host
//! has no remove Remote (removal is archive reclamation).

use std::path::{Path, PathBuf};

use rune::Tx;
use serde_json::Value;

use super::App;

/// What one in-flight Host worktree request was for, so its response
/// folds into registration/switching (or the one local fallback).
/// Carries everything the local fallback needs, since the fallback
/// runs later, from the fold, without the original call frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WorktreeRemoteOp {
    /// `worktrees/createRemote` for `session_id` in `repo_root`:
    /// `name` is the prompted/generated name, `new_branch` whether the
    /// local fallback creates it. Fallback replays the local create.
    Create {
        session_id: String,
        repo_root: PathBuf,
        name: String,
        new_branch: bool,
    },
    /// `worktrees/restoreRemote` for the local removal record:
    /// `base_commit` is what the Host request carried (the recorded
    /// head, else the resolved repo HEAD). Fallback replays the local
    /// restore, which itself drops the record on success.
    Restore {
        session_id: String,
        record: crate::session_state::RemovedWorktree,
        base_commit: String,
    },
    /// `worktrees/enterRemote` of pool-relative `name`: the entered
    /// checkout folds into registration/switching only; there is no
    /// pre-existing local enter path to fall back to, so an
    /// unavailable answer registers locally via the pool listing.
    Enter { session_id: String, name: String },
    /// `worktrees/exitRemote`: the left worktree's `repositoryRoot`
    /// is the new working directory. `App::exit_worktree` dispatches
    /// it (no local fallback: an error toasts, never switches).
    Exit { session_id: String },
}

/// The `code` half of a `worktrees/operation-failed` message
/// (`WORKTREE_ALREADY_EXISTS: …`): the Host prefix that marks a
/// concrete refusal (no local fallback).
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

/// Whether an error on a Host worktree call reads as the typed
/// unavailable class (absent namespace/method, gateway unavailable)
/// that the local git operation may still answer, versus a concrete
/// Host refusal. Gateway errors carry `data.remoteCode` (fallback:
/// the `{code}: {message}` prefix; see `forge_unavailable`).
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
        // `worktrees/session-not-loaded` and
        // `worktrees/operation-failed` are concrete Host answers about
        // this request, never the absent-namespace class.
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
    // No structured code: local gateway errors carry the code as a
    // message prefix (`{code}: {message}`), where a concrete
    // `WORKTREE_*` prefix always wins over the unavailable reading.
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
    /// Host-recorded worktree creations of the active session, in
    /// creation order, folded from `plugin:worktree/created` records.
    #[allow(dead_code)]
    pub fn host_worktree_creations(&self) -> &[crate::model::session::WorktreeCreation] {
        &self.session.worktree_creations
    }

    /// Existing checkouts the active session entered, one per
    /// directory, folded from `plugin:worktree/entered` records.
    #[allow(dead_code)]
    pub fn host_worktree_entered(&self) -> &[crate::model::session::EnteredWorktree] {
        &self.session.worktree_entered
    }

    /// Host-recorded creations whose checkout no longer exists on
    /// disk: the restore candidates from the session log. The fold
    /// stays IO-free; existence is the call-site filter.
    #[allow(dead_code)]
    pub fn host_worktree_restore_candidates(
        &self,
    ) -> Vec<&crate::model::session::WorktreeCreation> {
        self.session
            .worktree_creations
            .iter()
            .filter(|creation| !Path::new(&creation.worktree.path).exists())
            .collect()
    }

    /// Whether a Host worktree write may dispatch: a bridge is present
    /// (remote backend), the runtime is ready, and an active session
    /// id is known. Local mode (or a session-less launch) never
    /// dispatches and goes straight to the local git operation.
    fn worktree_remote_dispatchable(&self) -> Option<String> {
        if !self.phase.is_ready() || self.bridge.is_none() || self.remote_origin().is_none() {
            return None;
        }
        let session_id = self.session.id.clone();
        (!session_id.is_empty()).then_some(session_id)
    }

    /// Create a worktree of `workspace_path`'s repository and switch
    /// the active session into it.
    ///
    /// The name comes from a native entry dialog seeded with a
    /// generated `dsh-` name; an empty entry (or a cancelled dialog)
    /// keeps the generated name. In remote mode with an active
    /// session the Host creates first; validation, pool placement,
    /// and the git run for the local fallback live in the pure layer.
    /// On success the checkout is registered as a Host workspace when
    /// it is not already listed, and the session working directory
    /// switches through the existing `session/working-directory/set`
    /// path (`pending_cwd`, consumed before the next prompt). Without
    /// a live session the checkout and registration still land; only
    /// the switch is skipped.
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

    /// The local git create (and its registration/switch/toast), shared
    /// by the direct path and the one Host-unavailable fallback.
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

    /// Remove the worktree checkout at `path`, after confirmation.
    ///
    /// Only checkouts inside the pool of their repository may be
    /// removed from here, and only clean, unlocked, non-prunable
    /// entries: git itself also refuses a dirty worktree without
    /// `--force`, and that refusal surfaces as a typed error. The
    /// branch is kept. `entry_branch` is the display name for the
    /// confirmation and the success toast. Removal always stays
    /// local (the Host has no remove Remote).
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
        // Capture the restore record before removal: the list entry
        // carries the HEAD the checkout was at; the branch comes from
        // the display name the confirmation used.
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

    /// Restore a locally removed worktree at its recorded directory.
    ///
    /// The recorded repository root must still be the top level of
    /// the repository the record belongs to. In remote mode with an
    /// active session the Host restores first (`baseCommit` is the
    /// recorded head, else the repository HEAD the local path would
    /// use); the branch is attached when it still exists, otherwise
    /// a new branch of the same name is created at the base commit.
    /// Uncommitted changes from before the removal are not recovered,
    /// and the calling session's working directory does not change.
    /// On success the record is dropped and the checkout registered;
    /// on failure the record is kept for a retry.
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
        // The Host requires a full base commit; resolve the recorded
        // head, else the repository HEAD from the local listing. An
        // unresolvable base stays on the local path (which accepts
        // `HEAD` directly).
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

    /// The local git restore (and its record-drop/toast), shared by
    /// the direct path and the one Host-unavailable fallback.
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

    /// Enter an existing pool worktree by name: registers it and
    /// switches the active session into it. Remote mode dispatches
    /// `worktrees/enterRemote` first (see the module docs); with no
    /// dispatchable remote this registers the pool checkout locally.
    /// The workspaces panel calls this from a pool row's Enter
    /// action; entering through the workspace picker instead starts
    /// a new session via `start_in_workspace`.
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

    /// The local enter fallback (pool join + register/switch), shared
    /// by the non-remote path and the one Host-unavailable fallback.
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

    /// Leave the worktree the active session is in
    /// (`worktrees/exitRemote`): the Host returns the checkout the
    /// session entered from, and the fold switches the session
    /// there. There is no local exit equivalent, so without a
    /// dispatchable remote this is a typed refusal — never a git
    /// operation. While another worktree request is pending this
    /// is a no-op (mirrors the enter guard).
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

    /// Fold one Host worktree response. Returns `Err(result)`
    /// untouched when the id belongs to another request. A typed
    /// unavailable answer falls back ONCE to the local operation
    /// (silent: no toast); a concrete `WORKTREE_*` refusal toasts
    /// with no local retry.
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
                // No pre-existing local enter path exists to replay;
                // register the pool checkout locally (name only — the
                // pool resolves from the active session root), once,
                // without re-dispatching to the Host.
                let name = name.clone();
                self.enter_worktree_named_local(&name, tx);
            }
            (_, Err(error)) => {
                self.notify(crate::t!("notify.error.worktree", error = error), tx);
            }
        }
        Ok(())
    }

    /// Fold a successful Host worktree value: register the returned
    /// checkout and switch the session like the local path. The
    /// session-log record folds via follow — never appended here.
    /// Restore forgets the local removal record (mirroring the local
    /// restore) and never moves the caller.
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
mod tests;

/// Pool-relative name of a checkout inside a repository's worktree
/// pool: the first component below `<root>/.agents/worktrees/`.
/// Returns `None` outside the pool (including the pool root itself).
/// Pure and IO-free; the same detection the workspaces panel uses
/// for its Enter/Exit gating.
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
