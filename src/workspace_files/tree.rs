use std::collections::BTreeSet;

use super::*;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleEntry<'a> {
    pub entry: &'a FileEntry,
    pub expanded: bool,
}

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
