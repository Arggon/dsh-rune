use serde_json::Value;
use similar::{ChangeTag, TextDiff};

pub use crate::forge::{ForgeKind, ForgeReadiness};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub old: Option<String>,
    pub new: String,
    pub state: crate::hunk::HunkState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewFile {
    pub path: String,
    pub hunks: Vec<Hunk>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    pub files: Vec<ReviewFile>,
}

impl Review {
    pub fn add_meta(&mut self, meta: &Value) -> bool {
        self.add_meta_paths(meta).0
    }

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

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn hunk_count(&self) -> usize {
        self.files.iter().map(|file| file.hunks.len()).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: LineKind,
    pub text: String,
}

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
    Some((
        path,
        Hunk {
            old,
            new,
            state: crate::hunk::HunkState::Pending,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        let mut review = Review::default();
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
                    state: crate::hunk::HunkState::Pending,
                    old: None,
                    new: "one\n".to_owned(),
                },
                Hunk {
                    state: crate::hunk::HunkState::Pending,
                    old: Some("one\n".to_owned()),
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
        let mut review = Review::default();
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
        let mut review = Review::default();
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
            state: crate::hunk::HunkState::Pending,
            old: None,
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
            state: crate::hunk::HunkState::Pending,
            old: Some("alpha\nbeta\n".to_owned()),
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
            state: crate::hunk::HunkState::Pending,
            old: Some("one\ntwo\nthree\n".to_owned()),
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
            state: crate::hunk::HunkState::Pending,
            old: None,
            new: "only\n".to_owned(),
        };
        assert_eq!(
            hunk_lines(&with_newline),
            vec![line(LineKind::Added, "only")]
        );

        let without_newline = Hunk {
            state: crate::hunk::HunkState::Pending,
            old: None,
            new: "only".to_owned(),
        };
        assert_eq!(
            hunk_lines(&without_newline),
            vec![line(LineKind::Added, "only")]
        );

        let empty = Hunk {
            state: crate::hunk::HunkState::Pending,
            old: None,
            new: String::new(),
        };
        assert!(hunk_lines(&empty).is_empty());
        let empty_old_deletion = Hunk {
            state: crate::hunk::HunkState::Pending,
            old: Some(String::new()),
            new: String::new(),
        };
        assert!(hunk_lines(&empty_old_deletion).is_empty());

        let carriage_return = Hunk {
            state: crate::hunk::HunkState::Pending,
            old: None,
            new: "crlf\r\n".to_owned(),
        };
        assert_eq!(
            hunk_lines(&carriage_return),
            vec![line(LineKind::Added, "crlf\r")]
        );
    }

    #[test]
    fn hunks_concatenate_lines_in_order() {
        let file = ReviewFile {
            path: "src/a.rs".to_owned(),
            hunks: vec![
                Hunk {
                    state: crate::hunk::HunkState::Pending,
                    old: None,
                    new: "first\n".to_owned(),
                },
                Hunk {
                    state: crate::hunk::HunkState::Pending,
                    old: Some("x\n".to_owned()),
                    new: "y\n".to_owned(),
                },
            ],
        };
        let lines: Vec<DiffLine> = file.hunks.iter().flat_map(hunk_lines).collect();
        assert_eq!(
            lines,
            vec![
                line(LineKind::Added, "first"),
                line(LineKind::Removed, "x"),
                line(LineKind::Added, "y"),
            ]
        );
    }

    #[test]
    fn counts_track_review_state() {
        let mut review = Review::default();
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
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequest {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub head_ref: String,
    pub draft: bool,
    pub review: Option<String>,
    pub url: String,
    pub head_sha: String,
}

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
                        draft: row.get("isDraft").and_then(Value::as_bool).unwrap_or(false),
                        review: row
                            .get("reviewDecision")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        url: row
                            .get("url")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        head_sha: row
                            .get("headRefOid")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullLineKind {
    Header,
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullDiffLine {
    pub text: String,
    pub kind: PullLineKind,
    pub path: Option<String>,
    pub line: Option<u64>,
}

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

fn hunk_start(header: &str) -> Option<u64> {
    let plus = header
        .split_whitespace()
        .find(|part| part.starts_with('+'))?;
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
        let added = lines
            .iter()
            .find(|line| line.kind == PullLineKind::Added)
            .unwrap();
        assert_eq!(added.text, "new");
        assert_eq!(added.line, Some(11));
        assert_eq!(added.path.as_deref(), Some("src/a.ts"));
        let removed = lines
            .iter()
            .find(|line| line.kind == PullLineKind::Removed)
            .unwrap();
        assert_eq!(removed.line, None);
    }
}
