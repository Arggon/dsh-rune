//! Fold of the Host worktree service's `plugin:worktree/*` records.
//!
//! Mirror of the Host projection (`packages/experimental/worktree`
//! `projection.ts:79-96`): `created` records append in log order
//! (duplicates included) with `owned` decided by the fork boundary,
//! `entered` records replace by path (filter + push, so the later
//! entry moves to the tail), and any payload failing the strict
//! schemas (`min(1)` strings, no unknown keys) is skipped whole.

use serde_json::Value;

use super::super::session::{CreatedWorktree, EnteredWorktree, WorktreeCreation};

/// Record type of a checkout the worktree service created.
#[allow(dead_code)]
pub(crate) const CREATED_RECORD: &str = "plugin:worktree/created";
/// Record type of an existing checkout the session entered.
#[allow(dead_code)]
pub(crate) const ENTERED_RECORD: &str = "plugin:worktree/entered";

/// Validate one `plugin:worktree/created` payload; mirrors the strict
/// schema (`path`, `branch`, `baseCommit`, `repositoryRoot`, all
/// non-empty strings, no other keys).
pub(crate) fn parse_worktree_created(value: &Value) -> Option<CreatedWorktree> {
    let object = value.as_object()?;
    if object.len() != 4 {
        return None;
    }
    let field = |key: &str| object.get(key)?.as_str().filter(|text| !text.is_empty());
    Some(CreatedWorktree {
        path: field("path")?.to_string(),
        branch: field("branch")?.to_string(),
        base_commit: field("baseCommit")?.to_string(),
        repository_root: field("repositoryRoot")?.to_string(),
    })
}

/// Validate one `plugin:worktree/entered` payload; mirrors the strict
/// schema (`path` and `repositoryRoot` non-empty strings, `branch`
/// optional but non-empty when present, no other keys).
pub(crate) fn parse_worktree_entered(value: &Value) -> Option<EnteredWorktree> {
    let object = value.as_object()?;
    if !object
        .keys()
        .all(|key| matches!(key.as_str(), "path" | "branch" | "repositoryRoot"))
    {
        return None;
    }
    let required = |key: &str| object.get(key)?.as_str().filter(|text| !text.is_empty());
    let branch = match object.get("branch") {
        Some(value) => Some(value.as_str().filter(|text| !text.is_empty())?),
        None => None,
    };
    Some(EnteredWorktree {
        path: required("path")?.to_string(),
        branch: branch.map(str::to_string),
        repository_root: required("repositoryRoot")?.to_string(),
    })
}

/// Fold `(seq, record type, payload)` triples into the created and
/// entered lists for a session whose fork boundary is
/// `inherited_cut`: creations append in order with
/// `owned = seq >= inherited_cut`; entries replace by path.
/// Unknown record types and invalid payloads are skipped.
///
/// The live fold in `apply_event` is incremental (one record at a
/// time); this batch form is the testable statement of the same
/// rules, mirroring `sidechat_children`.
#[allow(dead_code)]
pub fn fold_worktree_records(
    records: &[(u64, &str, &Value)],
    inherited_cut: u64,
) -> (Vec<WorktreeCreation>, Vec<EnteredWorktree>) {
    let mut created: Vec<WorktreeCreation> = Vec::new();
    let mut entered: Vec<EnteredWorktree> = Vec::new();
    for &(seq, kind, data) in records {
        match kind {
            CREATED_RECORD => {
                if let Some(worktree) = parse_worktree_created(data) {
                    created.push(WorktreeCreation {
                        worktree,
                        owned: seq >= inherited_cut,
                        seq,
                    });
                }
            }
            ENTERED_RECORD => {
                if let Some(entry) = parse_worktree_entered(data) {
                    entered.retain(|existing| existing.path != entry.path);
                    entered.push(entry);
                }
            }
            _ => {}
        }
    }
    (created, entered)
}
