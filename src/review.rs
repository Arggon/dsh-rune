//! Code-review data: write/edit tool diffs aggregated per file.
//!
//! The filesystem tools attach the changes they applied as an opaque `tool/result`
//! `meta` payload shaped
//! `{ "diffs": [{ "path": String, "oldText": String | null, "newText": String }], "operation"?: String }`.
//! [`Review`] narrows that payload into per-file [`Hunk`]s, keeping every applied change
//! in insertion order so the reviewer sees the edit history, and [`hunk_lines`] renders
//! one hunk as a unified line diff for the file pane.

use serde_json::Value;
use similar::{ChangeTag, TextDiff};

pub use crate::forge::{ForgeKind, ForgeReadiness};

/// One applied change: the text before it (`None` for a pure insertion) and after it
/// (empty for a pure deletion).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    /// `oldText` from the tool payload; `None` when the tool recorded no prior text.
    pub old: Option<String>,
    /// `newText` from the tool payload; may be empty.
    pub new: String,
    /// Local apply/revert state recorded by the review pane.
    pub state: crate::hunk::HunkState,
}

/// The hunks recorded against one path, in the order the tools applied them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewFile {
    /// Path exactly as stamped by the tool payload.
    pub path: String,
    /// Applied changes in insertion order; repeated edits to one path accumulate here.
    pub hunks: Vec<Hunk>,
}

/// Review state for the current session: every valid file hunk received so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    /// Reviewed files in first-appearance order.
    pub files: Vec<ReviewFile>,
}

impl Review {
    /// An empty review with no files.
    // The session starts from `Review::default()`, and the pane controls that reset a
    // review land in a separate change.
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a tool-result `meta` value and merge its file hunks into this review.
    ///
    /// Accepts the filesystem tools' `{"diffs": [...]}` payload and ignores anything
    /// malformed instead of failing the whole payload: non-object values, a missing or
    /// non-array `diffs`, and entries whose `path` is missing, non-string, or empty, whose
    /// `oldText` is neither `null` nor a string, or whose `newText` is not a string.
    /// Hunks for an already-seen path append to that file's list.
    ///
    /// Returns whether at least one hunk was added.
    pub fn add_meta(&mut self, meta: &Value) -> bool {
        self.add_meta_paths(meta).0
    }

    /// Like [`Review::add_meta`], also returning the paths that gained a hunk.
    ///
    /// Paths keep payload order and appear once per call.
    pub fn add_meta_paths(&mut self, meta: &Value) -> (bool, Vec<String>) {
        let Some(diffs) = meta.get("diffs").and_then(Value::as_array) else {
            return (false, Vec::new());
        };
        let mut added = false;
        let mut paths: Vec<String> = Vec::new();
        for entry in diffs {
            let Some((path, hunk)) = parse_diff(entry) else {
                continue;
            };
            match self.files.iter_mut().find(|file| file.path == path) {
                Some(file) => file.hunks.push(hunk),
                None => self.files.push(ReviewFile {
                    path: path.to_owned(),
                    hunks: vec![hunk],
                }),
            }
            added = true;
            if !paths.iter().any(|seen| seen == path) {
                paths.push(path.to_owned());
            }
        }
        (added, paths)
    }

    /// Whether no file has been reviewed yet.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Number of reviewed files.
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Total number of hunks across every reviewed file.
    pub fn hunk_count(&self) -> usize {
        self.files.iter().map(|file| file.hunks.len()).sum()
    }

    /// Drop every reviewed file and hunk.
    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.files.clear();
    }
}

/// The role of one line in a unified diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// Unchanged on both sides.
    Context,
    /// Present only in the new text.
    Added,
    /// Present only in the old text.
    Removed,
}

/// One line of a unified diff, without its trailing newline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    /// Whether the line is unchanged, added, or removed.
    pub kind: LineKind,
    /// Line content with the `\n` terminator removed.
    pub text: String,
}

/// Line diff between a hunk's old and new text, grouped as removed lines then added
/// lines for each changed region.
///
/// `old` `None` is treated as empty. Lines are split on `\n`; a trailing newline is a
/// terminator and never produces a phantom empty line, while a trailing `\r` stays part
/// of the line.
pub fn hunk_lines(hunk: &Hunk) -> Vec<DiffLine> {
    let old = hunk.old.as_deref().unwrap_or("");
    let diff = TextDiff::from_lines(old, &hunk.new);
    diff.iter_all_changes()
        .map(|change| DiffLine {
            kind: match change.tag() {
                ChangeTag::Equal => LineKind::Context,
                ChangeTag::Insert => LineKind::Added,
                ChangeTag::Delete => LineKind::Removed,
            },
            text: change
                .value()
                .strip_suffix('\n')
                .unwrap_or(change.value())
                .to_owned(),
        })
        .collect()
}

/// Concatenate [`hunk_lines`] for every hunk of a file, preserving hunk order.
///
/// There are no hunk headers; the review pane inserts its own spacing between hunks.
#[allow(dead_code)]
pub fn file_lines(file: &ReviewFile) -> Vec<DiffLine> {
    file.hunks.iter().flat_map(hunk_lines).collect()
}

/// Narrow one opaque diff entry to its path and hunk, or `None` when malformed.
fn parse_diff(entry: &Value) -> Option<(&str, Hunk)> {
    let path = entry.get("path")?.as_str()?;
    if path.is_empty() {
        return None;
    }
    let old = match entry.get("oldText")? {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        _ => return None,
    };
    let new = entry.get("newText")?.as_str()?.to_owned();
    Some((path, Hunk { old, new, state: crate::hunk::HunkState::Pending }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A meta payload with the given diff entries.
    fn meta(diffs: Value) -> Value {
        json!({ "diffs": diffs })
    }

    fn line(kind: LineKind, text: &str) -> DiffLine {
        DiffLine {
            kind,
            text: text.to_owned(),
        }
    }

    #[test]
    fn add_meta_collects_files_and_merges_repeated_paths() {
        let mut review = Review::new();
        assert!(review.is_empty());
        let added = review.add_meta(&meta(json!([
            { "path": "src/a.rs", "oldText": null, "newText": "one\n" },
            { "path": "src/b.rs", "oldText": "old\n", "newText": "new\n" },
            { "path": "src/a.rs", "oldText": "one\n", "newText": "two\n" },
        ])));
        assert!(added);
        assert_eq!(review.file_count(), 2);
        assert_eq!(review.hunk_count(), 3);
        assert_eq!(review.files[0].path, "src/a.rs");
        assert_eq!(review.files[1].path, "src/b.rs");
        assert_eq!(
            review.files[0].hunks,
            vec![
                Hunk {

                    state: crate::hunk::HunkState::Pending,old: None,
                    new: "one\n".to_owned(),
                },
                Hunk {

                    state: crate::hunk::HunkState::Pending,old: Some("one\n".to_owned()),
                    new: "two\n".to_owned(),
                },
            ]
        );

        assert!(review.add_meta(&meta(json!([
            { "path": "src/a.rs", "oldText": "two\n", "newText": "three\n" },
            { "path": "src/c.rs", "oldText": null, "newText": "created\n" },
        ]))));
        assert_eq!(review.file_count(), 3);
        assert_eq!(review.hunk_count(), 5);
        assert_eq!(review.files[0].hunks.len(), 3);
        assert_eq!(review.files[2].path, "src/c.rs");
    }

    #[test]
    fn add_meta_ignores_malformed_payloads_and_entries() {
        let mut review = Review::new();
        assert!(!review.add_meta(&json!(null)));
        assert!(!review.add_meta(&json!({})));
        assert!(!review.add_meta(&json!({ "diffs": "nope" })));
        assert!(!review.add_meta(&meta(json!([]))));
        assert!(review.is_empty());

        let added = review.add_meta(&meta(json!([
            null,
            "string",
            { "path": "", "oldText": null, "newText": "x\n" },
            { "path": 7, "oldText": null, "newText": "x\n" },
            { "oldText": null, "newText": "x\n" },
            { "path": "a.rs", "newText": "x\n" },
            { "path": "a.rs", "oldText": 1, "newText": "x\n" },
            { "path": "a.rs", "oldText": null, "newText": null },
            { "path": "a.rs", "oldText": null },
            { "path": "ok.rs", "oldText": null, "newText": "fine\n" },
        ])));
        assert!(added);
        assert_eq!(review.file_count(), 1);
        assert_eq!(review.files[0].path, "ok.rs");
        assert_eq!(review.hunk_count(), 1);
    }

    #[test]
    fn identical_hunks_are_kept_as_context() {
        let mut review = Review::new();
        assert!(review.add_meta(&meta(json!([
            { "path": "same.rs", "oldText": "a\nb\n", "newText": "a\nb\n" },
        ]))));
        assert_eq!(review.hunk_count(), 1);
        assert_eq!(
            hunk_lines(&review.files[0].hunks[0]),
            vec![line(LineKind::Context, "a"), line(LineKind::Context, "b")]
        );
    }

    #[test]
    fn hunk_lines_renders_insertion_deletion_and_replacement() {
        let insertion = Hunk {

            state: crate::hunk::HunkState::Pending,old: None,
            new: "alpha\nbeta\n".to_owned(),
        };
        assert_eq!(
            hunk_lines(&insertion),
            vec![
                line(LineKind::Added, "alpha"),
                line(LineKind::Added, "beta"),
            ]
        );

        let deletion = Hunk {

            state: crate::hunk::HunkState::Pending,old: Some("alpha\nbeta\n".to_owned()),
            new: String::new(),
        };
        assert_eq!(
            hunk_lines(&deletion),
            vec![
                line(LineKind::Removed, "alpha"),
                line(LineKind::Removed, "beta"),
            ]
        );

        let replacement = Hunk {

            state: crate::hunk::HunkState::Pending,old: Some("one\ntwo\nthree\n".to_owned()),
            new: "one\n2\nthree\n".to_owned(),
        };
        assert_eq!(
            hunk_lines(&replacement),
            vec![
                line(LineKind::Context, "one"),
                line(LineKind::Removed, "two"),
                line(LineKind::Added, "2"),
                line(LineKind::Context, "three"),
            ]
        );
    }

    #[test]
    fn hunk_lines_has_no_phantom_line_for_trailing_newline() {
        let with_newline = Hunk {

            state: crate::hunk::HunkState::Pending,old: None,
            new: "only\n".to_owned(),
        };
        assert_eq!(hunk_lines(&with_newline), vec![line(LineKind::Added, "only")]);

        let without_newline = Hunk {

            state: crate::hunk::HunkState::Pending,old: None,
            new: "only".to_owned(),
        };
        assert_eq!(
            hunk_lines(&without_newline),
            vec![line(LineKind::Added, "only")]
        );

        let empty = Hunk {

            state: crate::hunk::HunkState::Pending,old: None,
            new: String::new(),
        };
        assert!(hunk_lines(&empty).is_empty());
        let empty_old_deletion = Hunk {

            state: crate::hunk::HunkState::Pending,old: Some(String::new()),
            new: String::new(),
        };
        assert!(hunk_lines(&empty_old_deletion).is_empty());

        let carriage_return = Hunk {

            state: crate::hunk::HunkState::Pending,old: None,
            new: "crlf\r\n".to_owned(),
        };
        assert_eq!(
            hunk_lines(&carriage_return),
            vec![line(LineKind::Added, "crlf\r")]
        );
    }

    #[test]
    fn file_lines_concatenates_hunks_in_order() {
        let file = ReviewFile {
            path: "src/a.rs".to_owned(),
            hunks: vec![
                Hunk {

                    state: crate::hunk::HunkState::Pending,old: None,
                    new: "first\n".to_owned(),
                },
                Hunk {

                    state: crate::hunk::HunkState::Pending,old: Some("x\n".to_owned()),
                    new: "y\n".to_owned(),
                },
            ],
        };
        assert_eq!(
            file_lines(&file),
            vec![
                line(LineKind::Added, "first"),
                line(LineKind::Removed, "x"),
                line(LineKind::Added, "y"),
            ]
        );
    }

    #[test]
    fn clear_and_counts_track_review_state() {
        let mut review = Review::new();
        assert!(review.is_empty());
        assert_eq!(review.file_count(), 0);
        assert_eq!(review.hunk_count(), 0);
        review.add_meta(&meta(json!([
            { "path": "a.rs", "oldText": null, "newText": "a\n" },
            { "path": "a.rs", "oldText": "a\n", "newText": "b\n" },
            { "path": "b.rs", "oldText": "b\n", "newText": "c\n" },
        ])));
        assert!(!review.is_empty());
        assert_eq!(review.file_count(), 2);
        assert_eq!(review.hunk_count(), 3);
        review.clear();
        assert!(review.is_empty());
        assert_eq!(review.file_count(), 0);
        assert_eq!(review.hunk_count(), 0);
    }
}

/// One GitHub pull request from `gh pr list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequest {
    /// Repository-local number.
    pub number: u64,
    /// Title.
    pub title: String,
    /// Author login.
    pub author: String,
    /// Source branch.
    pub head_ref: String,
    /// Whether the PR is a draft.
    pub draft: bool,
    /// Review decision, when one is set.
    pub review: Option<String>,
    /// Browser URL.
    pub url: String,
}

/// Parse `gh pr list --json` output.
pub fn parse_pull_requests(value: &Value) -> Vec<PullRequest> {
    value
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|row| {
                    Some(PullRequest {
                        number: row.get("number").and_then(Value::as_u64)?,
                        title: row
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        author: row
                            .get("author")
                            .and_then(|author| author.get("login"))
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        head_ref: row
                            .get("headRefName")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        draft: row
                            .get("isDraft")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        review: row
                            .get("reviewDecision")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        url: row
                            .get("url")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How one unified-diff line changes a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullLineKind {
    /// File or hunk metadata.
    Header,
    /// Unchanged context.
    Context,
    /// Added line.
    Added,
    /// Removed line.
    Removed,
}

/// One rendered line of a pull-request diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullDiffLine {
    /// Line text without the leading marker.
    pub text: String,
    /// Change kind.
    pub kind: PullLineKind,
    /// New-file path the line belongs to, when known.
    pub path: Option<String>,
    /// New-file line number for context and added lines.
    pub line: Option<u64>,
}

/// Split a unified diff into lines with file and new-line coordinates.
pub fn pull_diff_lines(diff: &str) -> Vec<PullDiffLine> {
    let mut lines = Vec::new();
    let mut path: Option<String> = None;
    let mut next_line: Option<u64> = None;
    for raw in diff.lines() {
        if let Some(target) = raw.strip_prefix("+++ ") {
            path = target
                .strip_prefix("b/")
                .or_else(|| (target == "/dev/null").then_some("../dev/null"))
                .map(str::to_string)
                .filter(|path| path != "../dev/null");
            next_line = None;
            lines.push(PullDiffLine {
                text: raw.to_string(),
                kind: PullLineKind::Header,
                path: path.clone(),
                line: None,
            });
            continue;
        }
        if raw.starts_with("@@") {
            next_line = hunk_start(raw);
            lines.push(PullDiffLine {
                text: raw.to_string(),
                kind: PullLineKind::Header,
                path: path.clone(),
                line: None,
            });
            continue;
        }
        if raw.starts_with("---")
            || raw.starts_with("diff ")
            || raw.starts_with("index ")
            || raw.starts_with("new file")
            || raw.starts_with("deleted file")
        {
            lines.push(PullDiffLine {
                text: raw.to_string(),
                kind: PullLineKind::Header,
                path: path.clone(),
                line: None,
            });
            continue;
        }
        if let Some(text) = raw.strip_prefix('+') {
            let numbered = next_line;
            if let Some(line) = next_line.as_mut() {
                *line += 1;
            }
            lines.push(PullDiffLine {
                text: text.to_string(),
                kind: PullLineKind::Added,
                path: path.clone(),
                line: numbered,
            });
            continue;
        }
        if let Some(text) = raw.strip_prefix('-') {
            lines.push(PullDiffLine {
                text: text.to_string(),
                kind: PullLineKind::Removed,
                path: path.clone(),
                line: None,
            });
            continue;
        }
        let numbered = next_line;
        if let Some(line) = next_line.as_mut() {
            *line += 1;
        }
        lines.push(PullDiffLine {
            text: raw.strip_prefix(' ').unwrap_or(raw).to_string(),
            kind: PullLineKind::Context,
            path: path.clone(),
            line: numbered,
        });
    }
    lines
}

/// Parse the new-file start line from an `@@ -a,b +c,d @@` header.
fn hunk_start(header: &str) -> Option<u64> {
    let plus = header.split_whitespace().find(|part| part.starts_with('+'))?;
    let start = plus.trim_start_matches('+').split(',').next()?;
    start.parse().ok()
}

#[cfg(test)]
mod diff_tests {
    use super::*;

    #[test]
    fn tracks_added_line_numbers() {
        let diff = "diff --git a/src/a.ts b/src/a.ts\n--- a/src/a.ts\n+++ b/src/a.ts\n@@ -10,3 +10,3 @@\n context\n-old\n+new\n";
        let lines = pull_diff_lines(diff);
        let added = lines.iter().find(|line| line.kind == PullLineKind::Added).unwrap();
        assert_eq!(added.text, "new");
        assert_eq!(added.line, Some(11));
        assert_eq!(added.path.as_deref(), Some("src/a.ts"));
        let removed = lines.iter().find(|line| line.kind == PullLineKind::Removed).unwrap();
        assert_eq!(removed.line, None);
    }
}
