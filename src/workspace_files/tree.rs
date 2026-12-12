use std::collections::BTreeSet;

use super::*;

/// Walk `root`, respecting `.gitignore`, `.ignore`, global git excludes, and
/// skipping hidden entries. The names in [`PRUNED_DIR_NAMES`] are never
/// descended into, and symlinks are reported neither as entries nor followed.
/// Rows are in depth-first pre-order: a directory's children render directly
/// beneath it, indented by depth. Directories sort before files only among
/// siblings under the same parent, and each level sorts case-insensitively
/// by name.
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
pub fn scan(root: &Path, max: usize) -> Vec<FileEntry> {
    if max == 0 || !root.is_dir() {
        return Vec::new();
    }
    let walk_root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let collection_limit = max
        .saturating_mul(SCAN_OVERSAMPLE)
        .clamp(1, SCAN_COLLECTION_CEILING);
    let mut entries: Vec<FileEntry> = Vec::new();
    let walker = WalkBuilder::new(&walk_root)
        .hidden(true)
        .ignore(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(skip_entry)
        .build();
    for result in walker {
        let Ok(entry) = result else {
            continue;
        };
        if entry.depth() == 0 {
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let dir = file_type.is_dir();
        let Ok(relative) = entry.path().strip_prefix(&walk_root) else {
            continue;
        };
        let Some(relative) = slash_path(relative) else {
            continue;
        };
        let bytes = if dir {
            0
        } else {
            entry.metadata().map(|metadata| metadata.len()).unwrap_or(0)
        };
        entries.push(FileEntry {
            name: entry.file_name().to_string_lossy().into_owned(),
            relative,
            dir,
            depth: entry.depth() - 1,
            bytes,
        });
        if entries.len() >= collection_limit {
            break;
        }
    }
    entries.sort_by(display_order);
    entries.truncate(max);
    entries
}

/// One row the inspector tree shows for an expanded folder set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleEntry<'a> {
    /// The underlying tree row.
    pub entry: &'a FileEntry,
    /// Whether this row is a folder in the expanded set.
    pub expanded: bool,
}

/// Flatten scanned entries to the rows visible for an expanded folder set.
///
/// Entries arrive in depth-first pre-order from scan. A row is visible
/// when every ancestor folder is in the expanded set, so the empty set
/// shows only root-level rows. Visible order is the input order.
///
/// # Arguments
///
/// * entries - scanned rows in display order.
/// * expanded - relative paths of expanded folders.
///
/// # Returns
///
/// Visible rows with their expansion state, in display order.
pub fn visible_entries<'a>(
    entries: &'a [FileEntry],
    expanded: &BTreeSet<String>,
) -> Vec<VisibleEntry<'a>> {
    entries
        .iter()
        .filter(|entry| ancestors_expanded(&entry.relative, expanded))
        .map(|entry| VisibleEntry {
            entry,
            expanded: entry.dir && expanded.contains(&entry.relative),
        })
        .collect()
}

/// Whether every ancestor folder of relative is expanded.
fn ancestors_expanded(relative: &str, expanded: &BTreeSet<String>) -> bool {
    let mut prefix = String::new();
    let parts: Vec<&str> = relative.split('/').collect();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(part);
        if !expanded.contains(&prefix) {
            return false;
        }
    }
    true
}

/// Depth-first pre-order comparison of two tree rows.
///
/// Path segments are compared from the root down. At the first segment that
/// differs, the segment naming a directory wins over a sibling file, then
/// names compare case-insensitively (exact name breaks ties). A segment is a
/// directory when it is not the row's last segment or the row itself is a
/// directory, so a file inside a folder sorts with that folder's sibling
/// group. When every shared segment matches, the shorter path is the ancestor
/// directory and comes first, which places a folder's children directly
/// beneath it and pushes following siblings below the whole subtree.
fn display_order(a: &FileEntry, b: &FileEntry) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let a_parts: Vec<&str> = a.relative.split('/').collect();
    let b_parts: Vec<&str> = b.relative.split('/').collect();
    for index in 0..a_parts.len().min(b_parts.len()) {
        let (a_part, b_part) = (a_parts[index], b_parts[index]);
        let by_name = a_part
            .to_lowercase()
            .cmp(&b_part.to_lowercase())
            .then_with(|| a_part.cmp(b_part));
        if by_name != Ordering::Equal {
            let a_dir = index + 1 < a_parts.len() || a.dir;
            let b_dir = index + 1 < b_parts.len() || b.dir;
            return match (a_dir, b_dir) {
                (true, false) => Ordering::Less,
                (false, true) => Ordering::Greater,
                _ => by_name,
            };
        }
    }
    a_parts
        .len()
        .cmp(&b_parts.len())
        .then_with(|| b.dir.cmp(&a.dir))
        .then_with(|| a.relative.cmp(&b.relative))
}

/// Ignore-crate entry filter: prune configured directory names and symlinks.
pub(super) fn skip_entry(entry: &DirEntry) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if entry.path_is_symlink() {
        return false;
    }
    let Some(file_type) = entry.file_type() else {
        return true;
    };
    if !file_type.is_dir() {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    !PRUNED_DIR_NAMES
        .iter()
        .any(|pruned| name.eq_ignore_ascii_case(pruned))
}

/// Join path components with `/`, rejecting anything that is not relative.
pub(super) fn slash_path(path: &Path) -> Option<String> {
    let mut segments: Vec<std::borrow::Cow<'_, str>> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(segment) => segments.push(segment.to_string_lossy()),
            _ => return None,
        }
    }
    if segments.is_empty() {
        return None;
    }
    Some(segments.join("/"))
}
