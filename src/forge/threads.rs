//! Remote forge review threads: pure parsers and wire-value builders for
//! the review-page twins of the `forgePanel` namespace
//! (`reviewThreads` / `reviewThreadWrite` / `reviewSubmit`), landing on
//! Rune-owned thread rows.
//!
//! Wire shapes are pinned from the host types
//! (`packages/experimental/forge/src/types.ts`: `ForgeAnchor` :326,
//! `ForgeReviewComment` :349, `ForgeReviewThread` :373,
//! `ForgePendingReview` :406, `ForgeReviewData` :414,
//! `ForgeReviewEvent` :438, `ForgeReviewWrite` :445,
//! `ForgeReviewWriteResult` :462, `ForgeReviewRequest` :308,
//! `ForgeReviewResult` :476) and the generated remote-client table
//! (`forgePanel/reviewThreads` etc., all unary;
//! `forgePanel/follow`: `{sessionId}` -> stream of `ForgePanelState`).
//! The session-scoped
//! twins need a `forge-session` track binding plus a polled snapshot,
//! neither of which the CLI pull-request list maintains, so Rune calls
//! the review-page twins, which serve any provider-known URL.
//!
//! The head commit is never fabricated: thread reads and writes carry
//! the `headSha` a successful list response reported for the request
//! (the CLI listing's `headRefOid`/`sha`), cached per pull/merge
//! request by the app fold. Without a warm host snapshot the host
//! answers a typed stale/review failure and the caller degrades to the
//! CLI comment path, which stays the fallback.
//!
//! The `forgePanel/follow` stream warms that snapshot: opening it
//! registers the host's `forge.watch(ref, …, {maxAgeMs})` per bound
//! change request (client-ui-forge `index.ts:408`), so polls refresh
//! `latest` snapshots. Panel items carry each binding's latest
//! snapshot at `changeRequests[].snapshot.headSha` (client-ui-forge
//! `types.ts:280-290` `ForgePanelChangeRequest` extends
//! `SessionChangeRequest{url, ref, update}` from forge-session
//! `types.ts:142-152`; `snapshot` is the forge
//! `ChangeRequestSnapshot` whose `headSha` sits at forge
//! `types.ts:109-125`), which [`parse_panel_state`] reads back as
//! fence seeds keyed by binding URL.

use serde_json::{Value, json};

/// One anchor position of a thread: lines on one side of one commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewAnchor {
    /// Commit the lines number.
    pub commit: String,
    /// First line, inclusive.
    pub start_line: u64,
    /// Last line, inclusive.
    pub end_line: u64,
}

impl ReviewAnchor {
    /// Range label such as `R12` or `L3–5`, mirroring the Web client's
    /// `anchorRange` (`review-threads.ts`).
    pub fn range_label(&self, side: &str) -> String {
        if self.end_line == self.start_line {
            format!("{side}{}", self.start_line)
        } else {
            format!("{side}{}–{}", self.start_line, self.end_line)
        }
    }
}

/// One comment of a review thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewComment {
    /// Host identity of the comment.
    pub id: String,
    /// Author login, or `None` when the account no longer exists.
    pub author_login: Option<String>,
    /// Whether the author is an app or bot.
    pub author_bot: bool,
    /// Markdown source as the author wrote it.
    pub body: String,
    /// ISO 8601 creation time as the host reported it.
    pub created_at: String,
    /// Whether the comment belongs to the signed-in user's unsubmitted review.
    pub pending: bool,
    /// Web page of the comment, when the host reports one.
    pub url: Option<String>,
    /// Whether the signed-in user can edit this comment.
    pub viewer_can_edit: bool,
    /// Whether the signed-in user can delete this comment.
    pub viewer_can_delete: bool,
}

/// One review thread on a file of a change request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewThread {
    /// Host identity of the thread.
    pub id: String,
    /// Repository-relative path the thread is on.
    pub path: String,
    /// Old (`L`) or new (`R`) side of the diff.
    pub side: String,
    /// `line` or `file`.
    pub subject: String,
    /// Lines on the head commit of the read; `None` when outdated or a file thread.
    pub current: Option<ReviewAnchor>,
    /// Lines as written, on the commit the thread was written on.
    pub original: Option<ReviewAnchor>,
    /// Diff hunk recorded when the thread was written.
    pub diff_hunk: Option<String>,
    /// Whether the thread is marked resolved.
    pub resolved: bool,
    /// Whether the signed-in user can reply through the wire.
    pub viewer_can_reply: bool,
    /// Whether the signed-in user can resolve or unresolve the thread.
    pub viewer_can_resolve: bool,
    /// Comments oldest first; the first starts the thread.
    pub comments: Vec<ReviewComment>,
}

impl ReviewThread {
    /// Display anchor: the current position when the host still places
    /// the thread on the head, else the original lines, else empty for
    /// a file thread or a thread without a recorded position.
    pub fn anchor_label(&self) -> String {
        self.current
            .as_ref()
            .or(self.original.as_ref())
            .map(|anchor| anchor.range_label(&self.side))
            .unwrap_or_default()
    }
}

/// The signed-in user's unsubmitted review, when one exists.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PendingReview {
    /// Host identity of the review.
    pub id: String,
    /// Comments the review holds.
    pub comments: u64,
}

/// Review threads of one change request read at one head commit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewData {
    /// Head commit the threads were read at.
    pub head_sha: String,
    /// Login of the signed-in user, when the host names one.
    pub viewer: Option<String>,
    /// Threads in host order.
    pub threads: Vec<ReviewThread>,
    /// Whether the host holds more threads than `threads`.
    pub truncated: bool,
    /// The pending review, when one exists.
    pub pending_review: Option<PendingReview>,
    /// Whether the signed-in user can review through the wire.
    pub viewer_can_review: bool,
    /// Decisions the host lets the signed-in user record.
    pub review_events: Vec<String>,
}

fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn opt_text(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn parse_anchor(value: Option<&Value>) -> Option<ReviewAnchor> {
    let value = value?.as_object()?;
    Some(ReviewAnchor {
        commit: text_of(&Value::Object(value.clone()), "commit"),
        start_line: value
            .get("startLine")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        end_line: value
            .get("endLine")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
    })
}

fn parse_comment(row: &Value) -> ReviewComment {
    let author = row.get("author");
    ReviewComment {
        id: text_of(row, "id"),
        author_login: author.and_then(|author| opt_text(author, "login")),
        author_bot: author.is_some_and(|author| flag(author, "bot")),
        body: text_of(row, "body"),
        created_at: text_of(row, "createdAt"),
        pending: flag(row, "pending"),
        url: opt_text(row, "url"),
        viewer_can_edit: flag(row, "viewerCanEdit"),
        viewer_can_delete: flag(row, "viewerCanDelete"),
    }
}

fn parse_thread(row: &Value) -> ReviewThread {
    ReviewThread {
        id: text_of(row, "id"),
        path: text_of(row, "path"),
        side: row
            .get("side")
            .and_then(Value::as_str)
            .filter(|side| *side == "L" || *side == "R")
            .unwrap_or("R")
            .to_string(),
        subject: row
            .get("subject")
            .and_then(Value::as_str)
            .filter(|subject| *subject == "line" || *subject == "file")
            .unwrap_or("line")
            .to_string(),
        current: parse_anchor(row.get("current")),
        original: parse_anchor(row.get("original")),
        diff_hunk: opt_text(row, "diffHunk"),
        resolved: flag(row, "resolved"),
        viewer_can_reply: flag(row, "viewerCanReply"),
        viewer_can_resolve: flag(row, "viewerCanResolve"),
        comments: row
            .get("comments")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().map(parse_comment).collect())
            .unwrap_or_default(),
    }
}

/// Parse one `ForgeReviewData` value. A non-object value yields `None`;
/// missing fields inside an object tolerate to empty/false defaults,
/// matching the CLI row parsers.
pub fn parse_review_data(value: &Value) -> Option<ReviewData> {
    value.as_object()?;
    Some(ReviewData {
        head_sha: text_of(value, "headSha"),
        viewer: opt_text(value, "viewer"),
        threads: value
            .get("threads")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().map(parse_thread).collect())
            .unwrap_or_default(),
        truncated: flag(value, "truncated"),
        pending_review: value.get("pendingReview").and_then(|pending| {
            pending.as_object().map(|_| PendingReview {
                id: text_of(pending, "id"),
                comments: pending
                    .get("comments")
                    .and_then(Value::as_u64)
                    .unwrap_or_default(),
            })
        }),
        viewer_can_review: flag(value, "viewerCanReview"),
        review_events: value
            .get("reviewEvents")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// Outcome of a `ForgeReviewWriteResult`: `Ok(())` when the host took
/// the write, else the host's refusal message (the wire `code` —
/// unsupported/stale/failed/unknown — travels in `message` for the
/// toast; an absent or malformed result reads as a generic refusal,
/// never as success).
pub fn parse_write_outcome(value: &Value) -> Result<(), String> {
    match flag(value, "ok") {
        true => Ok(()),
        false => Err(non_empty_or(
            opt_text(value, "message"),
            "review write refused",
        )),
    }
}

/// Outcome of a `ForgeReviewResult`: `Ok(url)` when the host accepted
/// the submission (the URL may be empty when the provider reports
/// none), else the host's refusal message.
pub fn parse_submit_outcome(value: &Value) -> Result<String, String> {
    match flag(value, "ok") {
        true => Ok(text_of(value, "url")),
        false => Err(non_empty_or(
            opt_text(value, "message"),
            "review submission refused",
        )),
    }
}

fn non_empty_or(value: Option<String>, fallback: &str) -> String {
    value
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// `ForgeReviewWrite` reply value (wire kind `reply`): published at
/// once, or added to the pending review when `pending` is set.
pub fn reply_write(head_sha: &str, thread_id: &str, body: &str, pending: bool) -> Value {
    json!({
        "headSha": head_sha,
        "kind": "reply",
        "thread": thread_id,
        "body": body,
        "pending": pending,
    })
}

/// `ForgeReviewWrite` resolve value (wire kind `resolve`).
pub fn resolve_write(head_sha: &str, thread_id: &str, resolved: bool) -> Value {
    json!({
        "headSha": head_sha,
        "kind": "resolve",
        "thread": thread_id,
        "resolved": resolved,
    })
}

/// `ForgeReviewRequest` completed-review value (wire kind `review`)
/// with no inline line comments: the summary body plus the decision.
pub fn submit_review_request(head_sha: &str, event: &str, body: &str) -> Value {
    json!({
        "headSha": head_sha,
        "kind": "review",
        "event": event,
        "body": body,
        "comments": [],
    })
}

/// Head-sha fences read from one `ForgePanelState` follow item: for
/// each binding with a snapshot, `(url, headSha)`. The URL is the
/// binding's first-recorded web URL (`SessionChangeRequest.url`);
/// `snapshot` is null before the first successful poll, and a
/// binding without a snapshot or with an empty/missing `headSha`
/// yields no fence (never fabricated). Order follows the panel's
/// `changeRequests` array.
pub fn parse_panel_state(value: &Value) -> Vec<(String, String)> {
    let Some(bindings) = value.get("changeRequests").and_then(Value::as_array) else {
        return Vec::new();
    };
    bindings
        .iter()
        .filter_map(|binding| {
            let url = opt_text(binding, "url")?;
            let head_sha = opt_text(binding.get("snapshot")?, "headSha")?;
            Some((url, head_sha))
        })
        .collect()
}

/// Per-request thread cache: the head-sha fence plus the last
/// successful `ForgeReviewData` read for one pull/merge request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadEntry {
    /// Head commit fence, seeded from the CLI listing and replaced by
    /// each successful host read; empty until either is known.
    pub head_sha: String,
    /// Last successful host read, when one landed.
    pub data: Option<ReviewData>,
    /// Whether a thread read is in flight for this request.
    pub loading: bool,
    /// Whether the Remote surface is confirmed absent for this request
    /// (namespace unavailable or a cold host snapshot), so the UI
    /// keeps the CLI comment path without retrying blindly.
    pub unavailable: bool,
}

/// Threads cached per pull/merge request number. Keyed by number
/// alone: the listing is one forge kind per tab, so a GitHub PR
/// number and a GitLab MR number never collide in one cache.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThreadStore {
    entries: std::collections::BTreeMap<u64, ThreadEntry>,
}

impl ThreadStore {
    /// Entry for one request number, creating an empty one on first use.
    pub fn entry(&mut self, number: u64) -> &mut ThreadEntry {
        self.entries.entry(number).or_default()
    }

    /// Cached entry for one request number, when any.
    pub fn get(&self, number: u64) -> Option<&ThreadEntry> {
        self.entries.get(&number)
    }

    /// Seed the head-sha fence from the CLI listing (empty never
    /// overwrites a known fence, and an unchanged fence keeps the
    /// cached threads; a changed fence drops stale threads).
    pub fn seed_head(&mut self, number: u64, head_sha: &str) {
        if head_sha.is_empty() {
            return;
        }
        let entry = self.entry(number);
        if entry.head_sha != head_sha {
            entry.head_sha = head_sha.to_string();
            entry.data = None;
        }
    }

    /// Record a successful host read: fence and threads together.
    pub fn store(&mut self, number: u64, data: ReviewData) {
        let entry = self.entry(number);
        entry.head_sha = data.head_sha.clone();
        entry.data = Some(data);
        entry.loading = false;
        entry.unavailable = false;
    }

    /// Mark a read/write failure: the host surface is unavailable for
    /// this request (no namespace, cold snapshot, or refusal), so the
    /// UI falls back to the CLI path until the next explicit refresh.
    pub fn mark_unavailable(&mut self, number: u64) {
        let entry = self.entry(number);
        entry.loading = false;
        entry.unavailable = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_a_line_thread_with_comments_and_anchors() {
        let value = json!({
            "headSha": "abc123",
            "viewer": "octo",
            "truncated": false,
            "pendingReview": null,
            "viewerCanReview": true,
            "reviewEvents": ["comment", "approve", "request-changes"],
            "threads": [{
                "id": "thread-1",
                "path": "src/a.ts",
                "side": "R",
                "subject": "line",
                "current": { "commit": "abc123", "startLine": 3, "endLine": 5 },
                "original": { "commit": "abc123", "startLine": 3, "endLine": 5 },
                "diffHunk": "@@ -1 +1 @@\n-old\n+new",
                "resolved": false,
                "viewerCanReply": true,
                "viewerCanResolve": true,
                "comments": [
                    { "id": "c1", "author": { "login": "octo", "avatarUrl": null, "bot": false },
                      "body": "please fix", "createdAt": "2026-01-01T00:00:00Z",
                      "pending": false, "url": "https://example.com/c1",
                      "viewerCanEdit": true, "viewerCanDelete": true },
                    { "id": "c2", "author": null, "body": "done", "createdAt": "2026-01-02T00:00:00Z",
                      "pending": true, "url": null, "viewerCanEdit": false, "viewerCanDelete": false },
                ],
            }],
        });
        let data = parse_review_data(&value).expect("object parses");
        assert_eq!(data.head_sha, "abc123");
        assert_eq!(data.viewer.as_deref(), Some("octo"));
        assert!(data.viewer_can_review);
        assert_eq!(
            data.review_events,
            vec!["comment", "approve", "request-changes"]
        );
        assert_eq!(data.pending_review, None);
        let thread = &data.threads[0];
        assert_eq!(thread.id, "thread-1");
        assert_eq!(thread.path, "src/a.ts");
        assert_eq!(thread.anchor_label(), "R3–5");
        assert!(!thread.resolved);
        assert_eq!(thread.comments.len(), 2);
        assert_eq!(thread.comments[0].author_login.as_deref(), Some("octo"));
        assert_eq!(thread.comments[1].author_login, None);
        assert!(thread.comments[1].pending);
        assert_eq!(
            thread.comments[0].url.as_deref(),
            Some("https://example.com/c1")
        );
    }

    #[test]
    fn parses_file_and_resolved_threads_and_pending_review() {
        let value = json!({
            "headSha": "def456",
            "viewer": null,
            "truncated": true,
            "pendingReview": { "id": "rev-9", "comments": 2 },
            "viewerCanReview": false,
            "reviewEvents": [],
            "threads": [
                { "id": "t-file", "path": "README.md", "side": "R", "subject": "file",
                  "current": null, "original": null, "diffHunk": null,
                  "resolved": true, "viewerCanReply": false, "viewerCanResolve": false,
                  "comments": [] },
                { "id": "t-old", "path": "src/b.ts", "side": "L", "subject": "line",
                  "current": null,
                  "original": { "commit": "aaa111", "startLine": 7, "endLine": 7 },
                  "diffHunk": null, "resolved": true,
                  "viewerCanReply": true, "viewerCanResolve": true, "comments": [] },
            ],
        });
        let data = parse_review_data(&value).expect("object parses");
        assert!(data.truncated);
        assert_eq!(
            data.pending_review,
            Some(PendingReview {
                id: "rev-9".into(),
                comments: 2,
            })
        );
        assert!(!data.viewer_can_review);
        assert_eq!(data.threads[0].anchor_label(), "");
        assert_eq!(data.threads[0].subject, "file");
        assert!(data.threads[0].resolved);
        assert_eq!(data.threads[1].anchor_label(), "L7");
    }

    #[test]
    fn tolerates_missing_fields_and_rejects_non_objects() {
        let sparse = parse_review_data(&json!({ "threads": [{ "id": "t1" }] }))
            .expect("sparse object parses");
        assert_eq!(sparse.head_sha, "");
        assert_eq!(sparse.viewer, None);
        assert_eq!(sparse.threads.len(), 1);
        assert_eq!(sparse.threads[0].side, "R");
        assert_eq!(sparse.threads[0].subject, "line");
        assert!(sparse.threads[0].comments.is_empty());
        assert!(!sparse.threads[0].viewer_can_reply);
        assert_eq!(parse_review_data(&json!([])), None);
        assert_eq!(parse_review_data(&json!("nope")), None);
        assert_eq!(parse_review_data(&Value::Null), None);
        // Unknown side/subject spellings fall back instead of panicking.
        let odd = parse_review_data(&json!({
            "threads": [{ "side": "?", "subject": "?" }],
        }))
        .expect("odd enums tolerated");
        assert_eq!(odd.threads[0].side, "R");
        assert_eq!(odd.threads[0].subject, "line");
    }

    #[test]
    fn thread_store_seeds_fences_and_caches_per_request() {
        let mut store = ThreadStore::default();
        // Empty seed never creates a fence.
        store.seed_head(7, "");
        assert_eq!(store.get(7), None);
        store.seed_head(7, "aaa");
        assert_eq!(store.get(7).expect("seeded").head_sha, "aaa");
        assert_eq!(store.get(7).expect("seeded").data, None);
        // Host read replaces fence and threads.
        let data = ReviewData {
            head_sha: "bbb".into(),
            threads: vec![ReviewThread {
                id: "t1".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        store.store(7, data.clone());
        let entry = store.get(7).expect("stored");
        assert_eq!(entry.head_sha, "bbb");
        assert_eq!(entry.data, Some(data));
        // Same fence keeps cached threads; a new fence drops them.
        store.seed_head(7, "bbb");
        assert!(store.get(7).expect("kept").data.is_some());
        store.seed_head(7, "ccc");
        let entry = store.get(7).expect("reseeded");
        assert_eq!(entry.head_sha, "ccc");
        assert_eq!(entry.data, None);
        // Entries are independent per request number.
        store.seed_head(8, "ddd");
        assert_eq!(store.get(8).expect("other").head_sha, "ddd");
        store.mark_unavailable(8);
        let entry = store.get(8).expect("marked");
        assert!(entry.unavailable);
        assert!(!entry.loading);
        assert!(!store.get(7).expect("untouched").unavailable);
    }

    #[test]
    fn write_and_submit_outcomes_parse_ok_and_refusals() {
        assert_eq!(parse_write_outcome(&json!({ "ok": true })), Ok(()));
        assert_eq!(
            parse_write_outcome(&json!({ "ok": false, "code": "stale", "message": "head moved" })),
            Err("head moved".to_string())
        );
        assert_eq!(
            parse_write_outcome(&json!({ "ok": false })),
            Err("review write refused".to_string())
        );
        assert_eq!(
            parse_submit_outcome(&json!({ "ok": true, "url": "https://example.com/r/1" })),
            Ok("https://example.com/r/1".to_string())
        );
        assert_eq!(
            parse_submit_outcome(&json!({ "ok": true })),
            Ok(String::new())
        );
        assert_eq!(
            parse_submit_outcome(&json!({ "ok": false, "message": "denied" })),
            Err("denied".to_string())
        );
        assert_eq!(
            parse_submit_outcome(&json!({})),
            Err("review submission refused".to_string())
        );
    }

    #[test]
    fn wire_builders_pin_exact_shapes() {
        assert_eq!(
            reply_write("abc123", "thread-1", "thanks", true),
            json!({ "headSha": "abc123", "kind": "reply", "thread": "thread-1", "body": "thanks", "pending": true })
        );
        assert_eq!(
            reply_write("abc123", "thread-1", "thanks", false)["pending"],
            json!(false)
        );
        assert_eq!(
            resolve_write("abc123", "thread-1", true),
            json!({ "headSha": "abc123", "kind": "resolve", "thread": "thread-1", "resolved": true })
        );
        assert_eq!(
            submit_review_request("abc123", "approve", ""),
            json!({ "headSha": "abc123", "kind": "review", "event": "approve", "body": "", "comments": [] })
        );
        assert_eq!(
            submit_review_request("abc123", "request-changes", "needs work")["event"],
            json!("request-changes")
        );
    }

    #[test]
    fn panel_state_yields_snapshot_fences_per_binding() {
        // Pinned nesting: changeRequests[].{url, snapshot.headSha} —
        // ForgePanelChangeRequest (client-ui-forge types.ts:280-290)
        // extends SessionChangeRequest{url} (forge-session types.ts:142)
        // and carries ChangeRequestSnapshot|null (forge types.ts:109).
        let value = json!({
            "changeRequests": [
                { "url": "https://github.com/o/r/pull/7", "snapshot": { "headSha": "def456" } },
                { "url": "https://github.com/o/r/pull/8", "snapshot": { "headSha": "aaa111" } },
            ],
        });
        assert_eq!(
            parse_panel_state(&value),
            vec![
                (
                    "https://github.com/o/r/pull/7".to_string(),
                    "def456".to_string()
                ),
                (
                    "https://github.com/o/r/pull/8".to_string(),
                    "aaa111".to_string()
                ),
            ]
        );
    }

    #[test]
    fn panel_state_skips_bindings_without_a_snapshot_head() {
        // Null snapshot (before the first successful poll), a missing
        // headSha, and an empty headSha never fabricate a fence.
        let value = json!({
            "changeRequests": [
                { "url": "https://github.com/o/r/pull/7", "snapshot": null },
                { "url": "https://github.com/o/r/pull/8", "snapshot": { "title": "no sha" } },
                { "url": "https://github.com/o/r/pull/9", "snapshot": { "headSha": "" } },
                { "snapshot": { "headSha": "orphan" } },
                { "url": "https://github.com/o/r/pull/10", "snapshot": { "headSha": "kept" } },
            ],
        });
        assert_eq!(
            parse_panel_state(&value),
            vec![(
                "https://github.com/o/r/pull/10".to_string(),
                "kept".to_string()
            )]
        );
        // Missing or non-array changeRequests yields no fences.
        assert!(parse_panel_state(&json!({})).is_empty());
        assert!(parse_panel_state(&json!({ "changeRequests": null })).is_empty());
        assert!(parse_panel_state(&json!([])).is_empty());
    }
}
