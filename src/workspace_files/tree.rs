use super::*;

/// Walk `root` breadth-first, respecting `.gitignore`, `.ignore`, global git
/// excludes, and skipping hidden entries. The names in [`PRUNED_DIR_NAMES`] are
/// never descended into, and symlinks are reported neither as entries nor
/// followed. Directories sort before files at the same level, and each level
/// sorts case-insensitively by name.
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
    entries.sort_by_cached_key(|entry| {
        (
            entry.depth,
            !entry.dir,
            entry.name.to_lowercase(),
            entry.name.clone(),
            entry.relative.clone(),
        )
    });
    entries.truncate(max);
    entries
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
