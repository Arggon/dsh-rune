use serde_json::Value;

#[cfg(test)]
use super::super::session::WorktreeCreation;
use super::super::session::{CreatedWorktree, EnteredWorktree};

#[cfg(test)]
pub(crate) const CREATED_RECORD: &str = "plugin:worktree/created";
#[cfg(test)]
pub(crate) const ENTERED_RECORD: &str = "plugin:worktree/entered";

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

#[cfg(test)]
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
