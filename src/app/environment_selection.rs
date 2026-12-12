//! Execution-environment picker state: hosts, committed selection, and the
//! deferred selection queued before the host knows a locally minted session.

use rune::Tx;
use serde_json::Value;

use super::App;

/// One non-local execution environment from `environmentOption/state`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EnvironmentHost {
    pub handle: String,
    pub display_name: String,
}

/// Committed selection: host handle plus absolute cwd in that environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EnvironmentSelection {
    pub host: String,
    pub cwd: String,
}

/// Snapshot of `environmentOption/state` for the current session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EnvironmentState {
    pub hosts: Vec<EnvironmentHost>,
    pub selection: Option<EnvironmentSelection>,
    pub start_directory: String,
}

/// One directory entry from `environmentOption/listDirectories`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct EnvironmentDirectory {
    pub name: String,
    pub path: String,
    pub hidden: bool,
}

/// Parsed `environmentOption/listDirectories` result.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EnvironmentListing {
    pub path: String,
    pub root: String,
    pub crumbs: Vec<EnvironmentDirectory>,
    pub directories: Vec<EnvironmentDirectory>,
    pub truncated: bool,
}

/// The picker asks for state, then maybe lists a directory before the
/// user commits a selection. Failures are typed errors, never panics.
#[derive(Clone, Debug, Default)]
pub(crate) struct EnvironmentStateStore {
    pub status: EnvironmentStatus,
    pub state: Option<EnvironmentState>,
    pub state_request: Option<u64>,
    pub list_request: Option<u64>,
    pub set_request: Option<u64>,
    pub clear_request: Option<u64>,
    pub pending_selection: Option<EnvironmentSelection>,
    /// A selection queued before first materialization, applied after the
    /// first successful prompt (see module design note in the slice docs).
    pub pending_apply: Option<EnvironmentSelection>,
    pub listing: Option<EnvironmentListing>,
    pub selected_handle: Option<String>,
    pub cwd_draft: rune::TextEdit,
    pub error: Option<String>,
    pub busy: bool,
    /// Directory the browser is currently showing, as requested (the
    /// listing's canonical path after a successful read). Reset on dialog
    /// open to the committed selection cwd, else `startDirectory`.
    pub browse_path: String,
    /// Parent offered by a `not-a-directory` list failure: `Some(parent)`
    /// when the environment named one, `Some(None)` at its root, and
    /// `None` when no such failure is pending. The Up affordance renders
    /// only for `Some(Some(_))` and disables at the root.
    pub list_error_parent: Option<Option<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EnvironmentStatus {
    #[default]
    Unknown,
    Loading,
    Ready,
    Unavailable,
}

pub(crate) fn parse_environment_state(value: &Value) -> Option<EnvironmentState> {
    let hosts = value.get("hosts")?.as_array()?;
    let hosts = hosts
        .iter()
        .filter_map(|host| {
            Some(EnvironmentHost {
                handle: host.get("handle")?.as_str()?.to_string(),
                display_name: host
                    .get("displayName")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect();
    let selection = value.get("selection").and_then(parse_environment_selection);
    let start_directory = value
        .get("startDirectory")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    Some(EnvironmentState {
        hosts,
        selection,
        start_directory,
    })
}

pub(crate) fn parse_environment_selection(value: &Value) -> Option<EnvironmentSelection> {
    Some(EnvironmentSelection {
        host: value.get("host")?.as_str()?.to_string(),
        cwd: value.get("cwd")?.as_str()?.to_string(),
    })
}

pub(crate) fn parse_environment_listing(value: &Value) -> Option<EnvironmentListing> {
    let directories = value
        .get("directories")?
        .as_array()?
        .iter()
        .filter_map(parse_environment_directory)
        .collect();
    let crumbs = value
        .get("crumbs")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(parse_environment_directory)
                .collect()
        })
        .unwrap_or_default();
    Some(EnvironmentListing {
        path: value.get("path")?.as_str()?.to_string(),
        root: value.get("root")?.as_str()?.to_string(),
        crumbs,
        directories,
        truncated: value
            .get("truncated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn parse_environment_directory(value: &Value) -> Option<EnvironmentDirectory> {
    Some(EnvironmentDirectory {
        name: value.get("name")?.as_str()?.to_string(),
        path: value.get("path")?.as_str()?.to_string(),
        hidden: value
            .get("hidden")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// Parent named by a `not-a-directory` list failure, as the store keeps
/// it: `Some(Some(parent))` to navigate to, `Some(None)` at the root (or
/// when the detail is absent), `None` for any other failure. Host details
/// ride `RpcError::data` beside `remoteCode` (the remote backend merges
/// detail keys in `response_error`): `{path, parent: string|null}`
/// (`environmentOption` types.ts).
fn parse_not_directory_parent(error: &crate::runtime::RpcError) -> Option<Option<String>> {
    let code = error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .and_then(Value::as_str);
    if code != Some("environmentOption/not-a-directory") {
        return None;
    }
    let parent = error
        .data
        .as_ref()
        .and_then(|data| data.get("parent"))
        .and_then(Value::as_str)
        .map(str::to_string);
    Some(parent)
}

/// The initial browsing path for a dialog open, mirroring Web: the
/// directory browser starts at `startDirectory` (EnvironmentOption.tsx
/// `listDirectory` falls back to it). A committed selection for the
/// browsed host is the better anchor when one exists.
fn initial_browse_path(state: &EnvironmentState, handle: &str) -> String {
    if let Some(selection) = &state.selection
        && selection.host == handle
        && !selection.cwd.is_empty()
    {
        return selection.cwd.clone();
    }
    if !state.start_directory.is_empty() {
        return state.start_directory.clone();
    }
    "/".to_string()
}

/// Navigate the directory browser to `path` in `handle`: stamp the
/// requested path, sync the typed-path draft, and dispatch a fresh
/// `listDirectories`. No client cache: every navigation refetches, as
/// Web does (`launchListing` per navigation in DirectoryBrowser).
fn navigate_environment_listing(app: &mut App, handle: &str, path: &str, tx: &mut Tx) {
    if handle.is_empty() || path.is_empty() {
        return;
    }
    app.environment_store.selected_handle = Some(handle.to_string());
    app.environment_store.browse_path = path.to_string();
    app.environment_store.cwd_draft = rune::TextEdit::new(path.to_string());
    app.list_environment_directories(handle, path, tx);
}

impl App {
    /// Whether the environment chip should render. Hidden while the host
    /// has not answered, when unavailable, and when no hosts exist and no
    /// selection is committed (Web parity).
    pub(crate) fn environment_chip_visible(&self) -> bool {
        match &self.environment_store.state {
            Some(state) => !state.hosts.is_empty() || state.selection.is_some(),
            None => false,
        }
    }

    /// Label for the composer chip: committed selection when present,
    /// otherwise the first host (the picker defaults to it).
    pub(crate) fn environment_chip_label(&self) -> String {
        let Some(state) = &self.environment_store.state else {
            return String::new();
        };
        if let Some(selection) = &state.selection {
            return state
                .hosts
                .iter()
                .find(|host| host.handle == selection.host)
                .map(|host| host.display_name.clone())
                .unwrap_or_else(|| selection.host.clone());
        }
        state
            .hosts
            .first()
            .map(|host| host.display_name.clone())
            .unwrap_or_default()
    }

    /// Fetch state for the current session. No-op without a bridge, an
    /// empty session id, a request already in flight, or a writer-held
    /// session. Refresh-based: called on open and on chip open only.
    pub(crate) fn request_environment_state(&mut self, tx: &mut Tx) {
        match self.environment_store.status {
            EnvironmentStatus::Loading | EnvironmentStatus::Unavailable => return,
            EnvironmentStatus::Unknown | EnvironmentStatus::Ready => {}
        }
        if self.environment_store.state_request.is_some()
            || self.session.id.is_empty()
            || self.session_held(&self.session.id.clone())
        {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.environment_store.status = EnvironmentStatus::Loading;
        self.environment_store.state_request =
            Some(bridge.environment_state(&self.session.id.clone()));
        tx.instant();
    }

    /// Open the picker: refresh state first (Web `ensure` semantics).
    pub(crate) fn open_environment_menu(&mut self, tx: &mut Tx) {
        self.overlay = super::types::Overlay::EnvironmentMenu;
        // Reset browsing to the Web starting level for the host the
        // picker will show. State may still be loading; the host-row and
        // listing flows re-anchor when it lands.
        if let Some(state) = self.environment_store.state.clone() {
            let handle = self
                .environment_store
                .selected_handle
                .clone()
                .filter(|h| state.hosts.iter().any(|host| &host.handle == h))
                .or_else(|| state.selection.as_ref().map(|sel| sel.host.clone()))
                .or_else(|| state.hosts.first().map(|host| host.handle.clone()));
            if let Some(handle) = handle {
                let start = initial_browse_path(&state, &handle);
                self.environment_store.selected_handle = Some(handle);
                self.environment_store.browse_path = start.clone();
                self.environment_store.cwd_draft = rune::TextEdit::new(start);
            }
        }
        self.request_environment_state(tx);
    }

    pub(crate) fn close_environment_menu(&mut self) {
        if matches!(self.overlay, super::types::Overlay::EnvironmentMenu) {
            self.overlay = super::types::Overlay::None;
        }
    }

    /// List one directory in the chosen environment. Typed failures land
    /// in `environment_store.error`.
    pub(crate) fn list_environment_directories(&mut self, handle: &str, path: &str, tx: &mut Tx) {
        if handle.is_empty() || path.is_empty() {
            return;
        }
        if self.environment_store.list_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.environment_store.error =
                Some(crate::t!("notify.error.environment_unavailable").to_string());
            tx.instant();
            return;
        };
        self.environment_store.selected_handle = Some(handle.to_string());
        self.environment_store.browse_path = path.to_string();
        self.environment_store.list_error_parent = None;
        self.environment_store.list_request =
            Some(bridge.environment_list_directories(handle, path));
        tx.instant();
    }

    /// Navigate the browser to a crumb (breadcrumb click) or a child
    /// directory row (descend). Both refetch the target level.
    pub(crate) fn navigate_environment_to(&mut self, path: &str, tx: &mut Tx) {
        let Some(handle) = self.environment_store.selected_handle.clone() else {
            return;
        };
        navigate_environment_listing(self, &handle, path, tx);
    }

    /// Up affordance after a `not-a-directory` failure: navigate to the
    /// parent the error named. A null parent (the environment root) has
    /// nowhere to go, so this is a no-op and the button stays disabled.
    pub(crate) fn navigate_environment_up(&mut self, tx: &mut Tx) {
        let Some(Some(parent)) = self.environment_store.list_error_parent.clone() else {
            return;
        };
        let Some(handle) = self.environment_store.selected_handle.clone() else {
            return;
        };
        navigate_environment_listing(self, &handle, &parent, tx);
    }

    /// "Use this directory": commit the currently browsed listing path
    /// for the selected host through the existing setSelection flow.
    pub(crate) fn use_current_environment_directory(&mut self, tx: &mut Tx) {
        let Some(handle) = self.environment_store.selected_handle.clone() else {
            return;
        };
        let cwd = self
            .environment_store
            .listing
            .as_ref()
            .map(|listing| listing.path.clone())
            .filter(|path| !path.is_empty())
            .unwrap_or_else(|| self.environment_store.browse_path.clone());
        if cwd.is_empty() {
            return;
        }
        self.environment_store.cwd_draft = rune::TextEdit::new(cwd.clone());
        self.select_environment(&handle, &cwd, tx);
    }

    /// Commit a selection from the picker. The host `session` lookup
    /// behind every environment call resumes a stored session or fails
    /// `session/not-found` for unknown ids, so an early setSelection
    /// cannot materialize a locally minted session: when state has not
    /// resolved host-side yet (`Unknown`/`Unavailable`/empty id), the
    /// selection queues for apply after the first successful prompt
    /// instead of dispatching now. Queued selections never block send.
    pub(crate) fn select_environment(&mut self, handle: &str, cwd: &str, tx: &mut Tx) {
        if handle.is_empty() || cwd.trim().is_empty() {
            self.environment_store.error =
                Some(crate::t!("notify.error.environment_invalid_cwd").to_string());
            tx.instant();
            return;
        }
        let selection = EnvironmentSelection {
            host: handle.to_string(),
            cwd: cwd.trim().to_string(),
        };
        if self.environment_store.set_request.is_some()
            || self.environment_store.clear_request.is_some()
        {
            return;
        }
        let host_known = self.environment_store.status == EnvironmentStatus::Ready
            && !self.session.id.is_empty();
        if !host_known {
            self.environment_store.pending_apply = Some(selection);
            self.environment_store.error = None;
            self.close_environment_menu();
            tx.instant();
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.environment_store.error =
                Some(crate::t!("notify.error.environment_unavailable").to_string());
            tx.instant();
            return;
        };
        if self.session_held(&self.session.id.clone()) {
            self.environment_store.error =
                Some(crate::t!("notify.error.environment_unavailable").to_string());
            tx.instant();
            return;
        }
        self.environment_store.busy = true;
        self.environment_store.error = None;
        self.environment_store.set_request = Some(bridge.environment_set_selection(
            &self.session.id.clone(),
            &selection.host,
            &selection.cwd,
        ));
        self.close_environment_menu();
        tx.instant();
    }

    /// Clear the committed selection back to the local machine.
    pub(crate) fn clear_environment_selection(&mut self, tx: &mut Tx) {
        self.environment_store.pending_apply = None;
        self.environment_store.pending_selection = None;
        if self.session.id.is_empty() || self.session_held(&self.session.id.clone()) {
            if let Some(state) = &mut self.environment_store.state {
                state.selection = None;
            }
            self.close_environment_menu();
            tx.instant();
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.environment_store.error =
                Some(crate::t!("notify.error.environment_unavailable").to_string());
            tx.instant();
            return;
        };
        if self.environment_store.clear_request.is_some() {
            return;
        }
        self.environment_store.busy = true;
        self.environment_store.error = None;
        self.environment_store.clear_request =
            Some(bridge.environment_clear_selection(&self.session.id.clone()));
        self.close_environment_menu();
        tx.instant();
    }

    /// After the first successful prompt of a locally minted session, the
    /// host record now exists: dispatch the queued selection, if any.
    /// Fire-and-forget: failures surface in the store error, never block.
    pub(crate) fn apply_pending_environment_selection(&mut self, tx: &mut Tx) {
        let Some(selection) = self.environment_store.pending_apply.take() else {
            return;
        };
        if self.session.id.is_empty() || self.session_held(&self.session.id.clone()) {
            self.environment_store.pending_apply = Some(selection);
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.environment_store.pending_apply = Some(selection);
            return;
        };
        if self.environment_store.set_request.is_some() {
            self.environment_store.pending_apply = Some(selection);
            return;
        }
        self.environment_store.busy = true;
        self.environment_store.set_request = Some(bridge.environment_set_selection(
            &self.session.id.clone(),
            &selection.host,
            &selection.cwd,
        ));
        tx.instant();
    }

    /// Fold one `environmentOption/*` response. Returns `Err(result)`
    /// untouched when the id belongs to another request.
    pub(crate) fn fold_environment_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.environment_store.state_request {
            self.environment_store.state_request = None;
            match result {
                Ok(value) => match parse_environment_state(&value) {
                    Some(state) => {
                        self.environment_store.status = EnvironmentStatus::Ready;
                        self.environment_store.state = Some(state);
                        self.environment_store.error = None;
                    }
                    None => {
                        self.environment_store.status = EnvironmentStatus::Unavailable;
                        self.environment_store.state = None;
                    }
                },
                Err(_) => {
                    self.environment_store.status = EnvironmentStatus::Unavailable;
                    self.environment_store.state = None;
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.environment_store.list_request {
            self.environment_store.list_request = None;
            match result {
                Ok(value) => match parse_environment_listing(&value) {
                    Some(listing) => {
                        self.environment_store.browse_path = listing.path.clone();
                        self.environment_store.cwd_draft =
                            rune::TextEdit::new(listing.path.clone());
                        self.environment_store.list_error_parent = None;
                        self.environment_store.listing = Some(listing);
                        self.environment_store.error = None;
                    }
                    None => {
                        self.environment_store.error =
                            Some(crate::t!("notify.error.environment_unavailable").to_string());
                    }
                },
                Err(error) => {
                    // Only a listing failure arms Up: a refused selection
                    // names a path too, but there is no browser level to
                    // walk out of. `parent: null` at the root keeps
                    // `Some(None)` so the UI disables Up rather than
                    // hiding the affordance.
                    self.environment_store.list_error_parent = parse_not_directory_parent(&error);
                    self.set_environment_error(&error);
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.environment_store.set_request {
            self.environment_store.set_request = None;
            self.environment_store.busy = false;
            match result {
                Ok(value) => match parse_environment_selection(&value) {
                    Some(selection) => {
                        if let Some(state) = &mut self.environment_store.state {
                            state.selection = Some(selection.clone());
                        }
                        self.environment_store.pending_selection = Some(selection);
                        self.environment_store.error = None;
                    }
                    None => {
                        self.environment_store.error =
                            Some(crate::t!("notify.error.environment_unavailable").to_string());
                    }
                },
                Err(error) => {
                    self.set_environment_error(&error);
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.environment_store.clear_request {
            self.environment_store.clear_request = None;
            self.environment_store.busy = false;
            match result {
                Ok(_) => {
                    if let Some(state) = &mut self.environment_store.state {
                        state.selection = None;
                    }
                    self.environment_store.pending_selection = None;
                    self.environment_store.pending_apply = None;
                    self.environment_store.error = None;
                }
                Err(error) => {
                    self.set_environment_error(&error);
                }
            }
            tx.instant();
            return Ok(());
        }
        Err(result)
    }

    fn set_environment_error(&mut self, error: &crate::runtime::RpcError) {
        let code = error
            .data
            .as_ref()
            .and_then(|data| data.get("remoteCode"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.environment_store.error = Some(match code.as_str() {
            "environmentOption/unknown-host" => {
                crate::t!("notify.error.environment_unknown_host").to_string()
            }
            "environmentOption/not-a-directory" => {
                crate::t!("notify.error.environment_not_directory").to_string()
            }
            "environmentOption/refused" => {
                crate::t!("notify.error.environment_refused").to_string()
            }
            _ => crate::t!("notify.error.environment_unavailable").to_string(),
        });
    }

    /// Reset per-session environment views when the current session
    /// changes. A queued pending apply for the old session is dropped:
    /// it names a host/cwd, and carrying it to a new session would
    /// silently retarget that session's tool calls.
    pub(crate) fn reset_environment_for_session(&mut self, session_id: &str) {
        let _ = session_id;
        self.environment_store = EnvironmentStateStore::default();
    }
}

#[cfg(test)]
#[path = "environment_selection_tests.rs"]
mod tests;
