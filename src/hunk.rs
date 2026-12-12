//! Guarded hunk apply/revert over recorded tool diffs.
//!
//! A hunk records the text a write/edit tool replaced (`old`) and the text it
//! put in its place (`new`); tools usually already applied the change, so
//! revert is the meaningful operation and apply redoes a reverted hunk. Both
//! directions splice only when the needle occurs exactly once in the current
//! file content: zero or multiple occurrences refuse without writing. Batch
//! revert walks hunks in reverse order (undo newest first); batch apply walks
//! forward. Writes go through the workspace atomic write; reads refuse binary
//! and oversized files.

use std::fmt;
use std::path::{Component, Path};

use crate::review::{Hunk, ReviewFile};

/// Largest file a hunk operation will read.
const MAX_HUNK_BYTES: u64 = 8 * 1024 * 1024;

/// Local pane state of one hunk after user apply/revert actions.
///
/// This is client-local bookkeeping only: apply/revert are filesystem effects
/// (like terminal edits), so no session event records them and the recorded
/// review collection is stale after an operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HunkState {
    /// No user apply/revert has run on this hunk.
    #[default]
    Pending,
    /// The user re-applied this hunk after reverting it.
    Applied,
    /// The user reverted this hunk.
    Reverted,
}

impl HunkState {
    /// Short label for the diff pane badge; empty while pending.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "",
            Self::Applied => crate::t!("hunk.state_applied"),
            Self::Reverted => crate::t!("hunk.state_reverted"),
        }
    }
}

/// Which direction a hunk operation moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunkOp {
    /// Replace the recorded old text with the new text.
    Apply,
    /// Replace the recorded new text with the old text.
    Revert,
}

impl HunkOp {
    /// Verb label for buttons and confirmation copy.
    pub fn label(self) -> &'static str {
        match self {
            Self::Apply => crate::t!("hunk.op_apply"),
            Self::Revert => crate::t!("hunk.op_revert"),
        }
    }

    /// Resulting hunk state after a successful operation.
    pub fn resulting_state(self) -> HunkState {
        match self {
            Self::Apply => HunkState::Applied,
            Self::Revert => HunkState::Reverted,
        }
    }
}

/// Why a hunk operation refused. Every refusal is shown in the UI; no refusal
/// writes anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The needle is empty (for example reverting a pure deletion).
    EmptyNeedle,
    /// Needle and replacement are identical.
    NoChange,
    /// The needle does not occur in the current content.
    NotFound,
    /// The needle occurs more than once; the splice point is ambiguous.
    Ambiguous(usize),
    /// The file is not valid UTF-8 text (or carries NUL bytes).
    Binary,
    /// The file exceeds the hunk operation size cap.
    TooLarge,
    /// The recorded path escapes the workspace.
    PathEscape,
    /// Reading or writing the file failed.
    Io(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNeedle => write!(f, "{}", crate::t!("hunk.refusal_empty_needle")),
            Self::NoChange => write!(f, "{}", crate::t!("hunk.refusal_no_change")),
            Self::NotFound => write!(f, "{}", crate::t!("hunk.refusal_not_found")),
            Self::Ambiguous(count) => {
                write!(f, "{}", crate::t!("hunk.refusal_ambiguous", count = count))
            }
            Self::Binary => write!(f, "{}", crate::t!("hunk.refusal_binary")),
            Self::TooLarge => write!(f, "{}", crate::t!("hunk.refusal_too_large")),
            Self::PathEscape => write!(f, "{}", crate::t!("hunk.refusal_path_escape")),
            Self::Io(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for Refusal {}

/// Replace the single occurrence of `find` in `content` with `replace`.
pub fn splice_once(content: &str, find: &str, replace: &str) -> Result<String, Refusal> {
    if find.is_empty() {
        return Err(Refusal::EmptyNeedle);
    }
    if find == replace {
        return Err(Refusal::NoChange);
    }
    let count = content.match_indices(find).count();
    if count == 0 {
        return Err(Refusal::NotFound);
    }
    if count > 1 {
        return Err(Refusal::Ambiguous(count));
    }
    let index = content.find(find).expect("one occurrence counted above");
    let mut out = String::with_capacity(content.len() + replace.len() - find.len());
    out.push_str(&content[..index]);
    out.push_str(replace);
    out.push_str(&content[index + find.len()..]);
    Ok(out)
}

/// Apply one hunk: replace its old text with its new text, once.
pub fn apply_hunk(content: &str, hunk: &Hunk) -> Result<String, Refusal> {
    let old = hunk
        .old
        .as_deref()
        .filter(|old| !old.is_empty())
        .ok_or(Refusal::EmptyNeedle)?;
    splice_once(content, old, &hunk.new)
}

/// Revert one hunk: replace its new text with its old text, once.
///
/// A create hunk records `old: None`; reverting it deletes the recorded new
/// text only when the file still holds exactly that text (optionally followed
/// by the trailing newline the line join stripped).
pub fn revert_hunk(content: &str, hunk: &Hunk) -> Result<String, Refusal> {
    if hunk.new.is_empty() {
        return Err(Refusal::EmptyNeedle);
    }
    if hunk.old.is_none() {
        if content == hunk.new || content.strip_suffix('\n') == Some(hunk.new.as_str()) {
            return Ok(String::new());
        }
        return splice_once(content, &hunk.new, "");
    }
    splice_once(content, &hunk.new, hunk.old.as_deref().unwrap_or(""))
}

/// Revert every not-yet-reverted hunk of one file, newest first.
pub fn revert_file(content: &str, file: &ReviewFile) -> Result<String, Refusal> {
    let mut current = content.to_string();
    for hunk in file.hunks.iter().rev() {
        if hunk.state == HunkState::Reverted {
            continue;
        }
        current = revert_hunk(&current, hunk)?;
    }
    Ok(current)
}

/// Apply every reverted hunk of one file, oldest first.
pub fn apply_file(content: &str, file: &ReviewFile) -> Result<String, Refusal> {
    let mut current = content.to_string();
    for hunk in &file.hunks {
        if hunk.state != HunkState::Reverted {
            continue;
        }
        current = apply_hunk(&current, hunk)?;
    }
    Ok(current)
}

/// Resolve a recorded hunk path to a workspace-relative path.
///
/// Relative paths pass through after the traversal check; absolute paths must
/// sit inside the canonical workspace root (tool payloads stamp canonical
/// absolute paths). Anything else refuses.
pub fn relative_inside(root: &Path, path: &str) -> Result<String, Refusal> {
    if path.is_empty() {
        return Err(Refusal::PathEscape);
    }
    let requested = Path::new(path);
    if !requested.is_absolute() {
        return validate_relative(path, requested);
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|_| Refusal::Io(crate::t!("hunk.io_workspace_unavailable").to_string()))?;
    if let Ok(relative) = requested.strip_prefix(&canonical_root) {
        return relative_text(relative);
    }
    let canonical = requested
        .canonicalize()
        .map_err(|_| Refusal::Io(crate::t!("hunk.io_cannot_read_file").to_string()))?;
    let relative = canonical
        .strip_prefix(&canonical_root)
        .map_err(|_| Refusal::PathEscape)?;
    relative_text(relative)
}

fn validate_relative(path: &str, requested: &Path) -> Result<String, Refusal> {
    if requested.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(Refusal::PathEscape);
    }
    Ok(path.to_string())
}

fn relative_text(relative: &Path) -> Result<String, Refusal> {
    let text = relative.to_string_lossy().into_owned();
    if text.is_empty() {
        Err(Refusal::PathEscape)
    } else {
        Ok(text)
    }
}

/// Read one workspace file as UTF-8 text, refusing binary or oversized files.
pub fn read_text(root: &Path, path: &str) -> Result<String, Refusal> {
    let relative = relative_inside(root, path)?;
    let target =
        crate::workspace_files::join_inside(root, &relative).map_err(|_| Refusal::PathEscape)?;
    let metadata = std::fs::metadata(&target)
        .map_err(|_| Refusal::Io(crate::t!("hunk.io_cannot_read", path = relative)))?;
    if !metadata.is_file() {
        return Err(Refusal::Io(crate::t!(
            "hunk.io_not_a_file",
            path = relative
        )));
    }
    if metadata.len() > MAX_HUNK_BYTES {
        return Err(Refusal::TooLarge);
    }
    let bytes = std::fs::read(&target)
        .map_err(|_| Refusal::Io(crate::t!("hunk.io_cannot_read", path = relative)))?;
    if bytes.contains(&0) {
        return Err(Refusal::Binary);
    }
    String::from_utf8(bytes).map_err(|_| Refusal::Binary)
}

/// Write spliced content through the atomic workspace write.
pub fn write_text(root: &Path, path: &str, contents: &str) -> Result<(), Refusal> {
    let relative = relative_inside(root, path)?;
    crate::workspace_files::write_file(root, &relative, contents).map_err(Refusal::Io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hunk::HunkState as State;

    fn hunk(old: Option<&str>, new: &str) -> Hunk {
        Hunk {
            old: old.map(str::to_string),
            new: new.to_string(),
            state: State::Pending,
        }
    }

    #[test]
    fn apply_then_revert_round_trips() {
        let file = "line1\nline2\nline3\n";
        let h = hunk(Some("line2"), "CHANGED");
        let applied = apply_hunk(file, &h).expect("apply");
        assert_eq!(applied, "line1\nCHANGED\nline3\n");
        let reverted = revert_hunk(&applied, &h).expect("revert");
        assert_eq!(reverted, file);
    }

    #[test]
    fn contextual_hunk_replaces_the_joined_region_once() {
        let content = "a\nb\nc\nd\ne\n";
        let h = hunk(Some("b\nc\nd"), "b\nC\nd");
        assert_eq!(apply_hunk(content, &h).expect("apply"), "a\nb\nC\nd\ne\n");
    }

    #[test]
    fn mismatch_and_ambiguity_refuse_without_splicing() {
        let h = hunk(Some("gone"), "new");
        assert_eq!(apply_hunk("present\n", &h), Err(Refusal::NotFound));
        let dup = hunk(Some("x"), "y");
        assert_eq!(apply_hunk("x x\n", &dup), Err(Refusal::Ambiguous(2)));
        let rev = hunk(Some("a"), "gone");
        assert_eq!(revert_hunk("present\n", &rev), Err(Refusal::NotFound));
    }

    #[test]
    fn empty_and_no_change_sides_refuse() {
        assert_eq!(
            apply_hunk("body\n", &hunk(None, "body")),
            Err(Refusal::EmptyNeedle)
        );
        assert_eq!(
            apply_hunk("body\n", &hunk(Some(""), "body")),
            Err(Refusal::EmptyNeedle)
        );
        assert_eq!(
            revert_hunk("body\n", &hunk(Some("body"), "")),
            Err(Refusal::EmptyNeedle)
        );
        assert_eq!(
            apply_hunk("same\n", &hunk(Some("same"), "same")),
            Err(Refusal::NoChange)
        );
        assert_eq!(splice_once("abc", "", "x"), Err(Refusal::EmptyNeedle));
    }

    #[test]
    fn create_hunk_revert_requires_exact_content() {
        let create = hunk(None, "brand new");
        assert_eq!(revert_hunk("brand new\n", &create).expect("revert"), "");
        assert_eq!(revert_hunk("brand new", &create).expect("revert"), "");
        let embedded = revert_hunk("prefix brand new suffix", &create).expect("splice out");
        assert_eq!(embedded, "prefix  suffix");
    }

    #[test]
    fn batch_revert_runs_newest_first_and_apply_oldest_first() {
        // Sequential edits: hunk2 builds on hunk1's result, so only reverse
        // order reverts cleanly.
        let first = hunk(Some("alpha"), "beta");
        let second = hunk(Some("beta\ngamma"), "BETA\ngamma");
        let mut file = ReviewFile {
            path: "f.txt".into(),
            hunks: vec![first.clone(), second.clone()],
        };
        let current = "BETA\ngamma\n";
        // Forward revert would fail on the first hunk (beta alone is ambiguous context);
        // batch revert succeeds newest-first.
        let reverted = revert_file(current, &file).expect("batch revert");
        assert_eq!(reverted, "alpha\ngamma\n");
        file.hunks
            .iter_mut()
            .for_each(|h| h.state = State::Reverted);
        let applied = apply_file(&reverted, &file).expect("batch apply");
        assert_eq!(applied, current);
    }

    #[test]
    fn batch_refusal_writes_nothing() {
        let file = ReviewFile {
            path: "f.txt".into(),
            hunks: vec![hunk(Some("one"), "1"), hunk(Some("two"), "2")],
        };
        // Second hunk's new text is absent, so the whole batch refuses.
        assert_eq!(revert_file("1\npresent\n", &file), Err(Refusal::NotFound));
    }

    #[test]
    fn binary_and_escaping_paths_refuse() {
        let dir = std::env::temp_dir().join(format!("dsh-hunk-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("bin.dat"), [0xff, 0x00, 0x41]).expect("write binary");
        std::fs::write(dir.join("ok.txt"), "hello\n").expect("write text");
        assert_eq!(read_text(&dir, "bin.dat"), Err(Refusal::Binary));
        assert_eq!(read_text(&dir, "../outside.txt"), Err(Refusal::PathEscape));
        assert_eq!(read_text(&dir, "ok.txt").expect("read"), "hello\n");
        write_text(&dir, "ok.txt", "bye\n").expect("write");
        assert_eq!(
            std::fs::read_to_string(dir.join("ok.txt")).expect("reread"),
            "bye\n"
        );
        assert!(write_text(&dir, "../outside.txt", "x").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
