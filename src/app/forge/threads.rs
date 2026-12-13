//! Remote forge review-thread actions and response fold.
//!
//! Dispatches the session-scoped twins (`forgePanel/track`,
//! `forgePanel/changeRequestReview`, `forgePanel/changeRequestReviewWrite`)
//! first when an active session id is known, falling back once to the
//! review-page twins (`forgePanel/reviewThreads` / `reviewThreadWrite` /
//! `reviewSubmit`) on a typed unavailable answer, and folds each response
//! back into the per-request thread cache (`App::forge_threads`); the
//! `forgePanel/follow` panel-state stream keeps the head-sha fences warm.
//!
//! The head-sha fence comes from the CLI listing seed, the last
//! successful host read, or a follow item — never fabricated. The
//! session-scoped reads require a `forgePanel/track` binding (once per
//! (session,url), [`track_forge_binding`]) and a warm host snapshot, and
//! no unary call warms one, so the first thread request for the active
//! session lazily opens `forgePanel/follow` (flat `{sessionId}`): opening
//! it registers the host's `forge.watch(ref, …, {maxAgeMs})` per bound
//! change request, and each panel item's `changeRequests[].snapshot.headSha`
//! reseeds the matching fence ([`seed_follow_fences`]). A cold or absent
//! host answers a typed failure: the session-scoped call falls back once
//! to its review-page twin (no double error), and if that also fails the
//! entry goes unavailable with the CLI comment path as the fallback.
//! Local sessions without the namespace fail the same way (typed-unsupported
//! / unknown-namespace, never a hang).
//!
//! Stream precedent is the mods band (`claudeCodeMods/watchBand`):
//! items fold as successive `Event::Response`s under the Bridge id,
//! cancellation rides the generic `readAloud/cancel` intercept, a
//! stream error marks the surface unavailable for this session
//! activation (never reopened — one open per activation), and foreign
//! ids pass through untouched to later handlers.

use rune::{TextEdit, Tx};
use serde_json::Value;

use crate::forge::threads::{
    ThreadEntry, parse_panel_state, parse_review_data, parse_submit_outcome, parse_write_outcome,
    reply_write, resolve_write, submit_review_request,
};

use super::super::App;

/// What one in-flight forge thread request was for, so its response
/// folds into the right cache entry and refreshes after mutations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ForgeThreadOp {
    /// Thread list read for `number`; `fresh` replays on the review-page
    /// fallback after a typed unavailable on the session twin.
    /// `fell_back` marks the replay so it never falls back twice.
    List {
        number: u64,
        fresh: bool,
        fell_back: bool,
    },
    /// Thread write (reply/resolve) for `number`; refresh after success.
    /// `write` replays verbatim on the review-page fallback.
    Write {
        number: u64,
        write: Value,
        fell_back: bool,
    },
    /// Review submission for `number`; refresh after success.
    /// `request` replays verbatim on the review-page fallback.
    Submit {
        number: u64,
        request: Value,
        fell_back: bool,
    },
}

enum ForgeScope {
    Session,
    ReviewPage,
}

fn forge_remote_code(error: &crate::runtime::RpcError) -> Option<String> {
    let code = error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .or_else(|| {
            error
                .data
                .as_ref()
                .and_then(|data| data.get("remoteUnsupported"))
        })
        .and_then(Value::as_str);
    if let Some(code) = code {
        return Some(code.to_string());
    }
    // Local gateway errors carry the code as message prefix
    // (`{code}: {message}`); the field classifies the fallback.
    let prefix = error.message.split(": ").next().unwrap_or_default();
    let relayed = error
        .message
        .split_once(": ")
        .map(|(_, rest)| rest.rsplit('/').next().unwrap_or_default())
        .unwrap_or_default();
    for field in [prefix.rsplit('/').next().unwrap_or_default(), relayed] {
        if matches!(
            field,
            "review-failed"
                | "stale"
                | "unavailable"
                | "track"
                | "reviewThreadWrite"
                | "reviewThreads"
                | "changeRequestReview"
                | "changeRequestReviewWrite"
                | "unknown"
        ) {
            return Some(field.to_string());
        }
    }
    None
}

impl App {
    /// Seed thread fences from the freshly loaded pull-request list
    /// (`headRefOid`/`sha` per row), so the threads section can read
    /// without fabricating a head commit.
    pub(crate) fn seed_forge_thread_heads(&mut self) {
        let Some(prs) = self.pull_requests.clone() else {
            return;
        };
        for pr in &prs {
            self.forge_threads.seed_head(pr.number, &pr.head_sha);
        }
    }

    /// Cached thread entry for one request, including its fence.
    pub(crate) fn forge_thread_entry(&self, number: u64) -> Option<&ThreadEntry> {
        self.forge_threads.get(number)
    }

    /// Open the forge follow stream for the active session, unless one
    /// is already open or already errored for this activation.
    /// Refuses locally without a ready runtime, a bridge, or a session
    /// id — a local session never spams opens, and the typed
    /// unsupported/unknown-namespace answer marks it unavailable for
    /// good (one open per session activation, no retry loop).
    pub(crate) fn open_forge_follow(&mut self, tx: &mut Tx) {
        if self.forge_follow_request.is_some() || self.forge_follow_unavailable {
            return;
        }
        if !self.phase.is_ready() {
            return;
        }
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        let request = bridge.forge_panel_follow(&session_id);
        self.forge_follow_request = Some((session_id, request));
        tx.instant();
    }

    /// Cancel the open follow stream and reset its activation state
    /// (session switch/new session, mirroring the mods band). The
    /// cancel rides the generic stream-cancel shim; the pending cancel
    /// id is kept so its own ack folds silently instead of surfacing.
    /// Track bindings are session-scoped, so they reset with it: a later
    /// activation rebinds before its first session-scoped read.
    pub(crate) fn close_forge_follow(&mut self, tx: &mut Tx) {
        if let Some((_, id)) = self.forge_follow_request.take()
            && let Some(bridge) = &self.bridge
        {
            self.forge_follow_cancel_request = Some(bridge.read_aloud_cancel(id));
        }
        self.forge_follow_unavailable = false;
        self.forge_tracked.clear();
        tx.instant();
    }

    /// Bind `(session, url)` on the host once per activation: dispatch
    /// `forgePanel/track` before the first session-scoped read of that
    /// pair, and never redispatch while the binding (or its in-flight
    /// call) is known. Fire-and-forget with no pending slot: a binding
    /// failure leaves the session-scoped read to answer typed, and the
    /// fold's unavailable fallback reaches the review-page twin anyway.
    fn track_forge_binding(&mut self, session_id: &str, url: &str) {
        if session_id.is_empty() || url.is_empty() {
            return;
        }
        let key = (session_id.to_string(), url.to_string());
        if self.forge_tracked.contains(&key) {
            return;
        }
        let Some(bridge) = &self.bridge else { return };
        bridge.forge_panel_track(session_id, url);
        self.forge_tracked.insert(key);
    }

    /// Whether an error on a session-scoped forge call reads as the
    /// typed unavailable class (cold snapshot, absent namespace, gateway
    /// unavailable) that the review-page twin may still answer, versus a
    /// concrete refusal the user must see. Gateway errors carry
    /// `data.remoteCode` (fallback: the `{code}: {message}` prefix).
    fn forge_unavailable(error: &crate::runtime::RpcError) -> bool {
        let Some(code) = forge_remote_code(error) else {
            return false;
        };
        matches!(
            code.rsplit('/').next().unwrap_or_default(),
            "review-failed" | "stale" | "unavailable" | "unknown" | "track"
        ) || code.contains("review-failed")
            || code.contains("stale")
            || error.message.contains("stale")
            || error.message.contains("review-failed")
    }

    /// Dispatch the review-page fallback for an in-flight session-scoped
    /// op after a typed unavailable error (silent, once): no toast and no
    /// unavailable mark — the twin's own answer folds normally. `None`
    /// when the fallback cannot dispatch (no bridge, no URL/fence, or the
    /// op was already the review-page twin).
    fn forge_fallback_dispatch(&mut self, op: &ForgeThreadOp) -> Option<(u64, ForgeThreadOp)> {
        let number = match op {
            ForgeThreadOp::List { number, .. } => *number,
            ForgeThreadOp::Write { number, .. } => *number,
            ForgeThreadOp::Submit { number, .. } => *number,
        };
        let url = self.forge_request_url(number)?;
        let head_sha = self
            .forge_threads
            .get(number)
            .map(|entry| entry.head_sha.clone())
            .filter(|sha| !sha.is_empty())?;
        let bridge = self.bridge.as_ref()?;
        let request = match op {
            ForgeThreadOp::List { fresh, .. } => {
                bridge.forge_review_threads(&url, &head_sha, *fresh)
            }
            ForgeThreadOp::Write { write, .. } => bridge.forge_review_thread_write(&url, write),
            ForgeThreadOp::Submit { request, .. } => bridge.forge_review_submit(&url, request),
        };
        let replay = match op {
            ForgeThreadOp::List { number, fresh, .. } => ForgeThreadOp::List {
                number: *number,
                fresh: *fresh,
                fell_back: true,
            },
            ForgeThreadOp::Write { number, write, .. } => ForgeThreadOp::Write {
                number: *number,
                write: write.clone(),
                fell_back: true,
            },
            ForgeThreadOp::Submit {
                number, request, ..
            } => ForgeThreadOp::Submit {
                number: *number,
                request: request.clone(),
                fell_back: true,
            },
        };
        Some((request, replay))
    }

    /// Reseed thread fences from one follow panel item. Bindings join
    /// CLI listing rows by URL string equality (no normalization: the
    /// host records the binding URL as first recorded and `gh`/`glab`
    /// spell the same page URL, so an exact match is the honest join;
    /// a missed join simply leaves the CLI-seeded fence). Panels for
    /// a non-active session drop.
    fn seed_follow_fences(&mut self, panel: &Value) {
        if self
            .forge_follow_request
            .as_ref()
            .is_none_or(|(bound, _)| *bound != self.session.id)
        {
            return;
        }
        for (url, head_sha) in parse_panel_state(panel) {
            if let Some(pr) = self
                .pull_requests
                .as_ref()
                .and_then(|prs| prs.iter().find(|pr| pr.url == url))
            {
                let number = pr.number;
                self.forge_threads.seed_head(number, &head_sha);
            }
        }
    }

    /// Fold one follow-stream / follow-cancel response. Panel items
    /// seed fences; `{streamEnded: true}` (host half-close) clears the
    /// watch id only, keeping those seeds; any stream error marks the
    /// follow unavailable for this activation (no reopen). Foreign ids
    /// pass through untouched.
    pub(crate) fn fold_forge_follow_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.forge_follow_cancel_request {
            self.forge_follow_cancel_request = None;
            tx.instant();
            return Ok(());
        }
        if self
            .forge_follow_request
            .as_ref()
            .is_none_or(|(_, request)| *request != id)
        {
            return Err(result);
        }
        match result {
            Ok(value) => {
                if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                    self.forge_follow_request = None;
                } else {
                    self.seed_follow_fences(&value);
                }
            }
            Err(_) => {
                self.forge_follow_request = None;
                self.forge_follow_unavailable = true;
            }
        }
        tx.instant();
        Ok(())
    }

    /// URL of one listed request, from the CLI listing.
    fn forge_request_url(&self, number: u64) -> Option<String> {
        self.pull_requests
            .as_ref()?
            .iter()
            .find(|pr| pr.number == number)
            .map(|pr| pr.url.clone())
            .filter(|url| !url.is_empty())
    }

    /// Whether a Remote thread action can dispatch for one request:
    /// runtime ready, a bridge present, a URL and a head-sha fence
    /// known. Anything else leaves the CLI path untouched.
    fn forge_thread_dispatchable(&self, number: u64) -> bool {
        self.phase.is_ready()
            && self.bridge.is_some()
            && self.forge_request_url(number).is_some()
            && self
                .forge_threads
                .get(number)
                .is_some_and(|entry| !entry.head_sha.is_empty())
    }

    /// Load (or reload, with `fresh`) the Remote review threads of one
    /// pull/merge request. Refusals (cold host, absent namespace, one
    /// already in flight) dispatch nothing and leave the CLI fallback
    /// untouched; a typed unavailable state is marked by the fold.
    pub fn load_forge_threads(&mut self, number: u64, fresh: bool, tx: &mut Tx) {
        self.seed_forge_thread_heads();
        // First threads use for this session opens the follow stream so
        // its polls warm the host snapshot ahead of the fence-gated read
        // below (and keep later fences current); the read itself still
        // needs a known fence, so a cold first click stays on the CLI
        // path until a panel item or the listing seeds one.
        self.open_forge_follow(tx);
        if !self.forge_thread_dispatchable(number) {
            return;
        }
        if self
            .forge_threads
            .get(number)
            .is_some_and(|entry| entry.loading)
        {
            return;
        }
        let (Some(url), Some(head_sha)) = (
            self.forge_request_url(number),
            self.forge_threads
                .get(number)
                .map(|entry| entry.head_sha.clone()),
        ) else {
            return;
        };
        // Session-scoped first when an active session id is known: bind
        // the (session,url) pair, then read its twin. A typed unavailable
        // answer falls back once to the review-page twin in the fold.
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.forge_review_threads(&url, &head_sha, fresh);
            self.forge_threads.entry(number).loading = true;
            self.forge_thread_request = Some((
                request,
                ForgeThreadOp::List {
                    number,
                    fresh,
                    fell_back: false,
                },
            ));
        } else {
            self.track_forge_binding(&session_id.clone(), &url);
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.forge_change_request_review(&session_id, &url, &head_sha, fresh);
            self.forge_threads.entry(number).loading = true;
            self.forge_thread_request = Some((
                request,
                ForgeThreadOp::List {
                    number,
                    fresh,
                    fell_back: false,
                },
            ));
        }
        tx.instant();
    }

    /// Dispatch one thread write through the session twin when a session
    /// id is known (after binding), else the review-page twin; the write
    /// value replays verbatim on fallback.
    fn dispatch_forge_write(&mut self, number: u64, url: &str, write: &Value, tx: &mut Tx) {
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.forge_review_thread_write(url, write);
            self.forge_thread_request = Some((
                request,
                ForgeThreadOp::Write {
                    number,
                    write: write.clone(),
                    fell_back: false,
                },
            ));
        } else {
            self.track_forge_binding(&session_id.clone(), url);
            let Some(bridge) = &self.bridge else { return };
            let request = bridge.forge_change_request_review_write(&session_id, url, write);
            self.forge_thread_request = Some((
                request,
                ForgeThreadOp::Write {
                    number,
                    write: write.clone(),
                    fell_back: false,
                },
            ));
        }
        tx.instant();
    }

    /// Reply to one thread through the wire. `pending` joins the
    /// signed-in user's pending review when one exists; otherwise the
    /// reply publishes at once. Refusals dispatch nothing.
    pub fn forge_thread_reply(&mut self, number: u64, thread_id: &str, body: String, tx: &mut Tx) {
        if body.trim().is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let Some((url, head_sha, pending)) = self.forge_write_context(number) else {
            return;
        };
        let write = reply_write(&head_sha, thread_id, &body, pending);
        self.dispatch_forge_write(number, &url, &write, tx);
    }

    /// Resolve or unresolve one thread through the wire.
    pub fn forge_thread_resolve(
        &mut self,
        number: u64,
        thread_id: &str,
        resolved: bool,
        tx: &mut Tx,
    ) {
        let Some((url, head_sha, _)) = self.forge_write_context(number) else {
            return;
        };
        let write = resolve_write(&head_sha, thread_id, resolved);
        self.dispatch_forge_write(number, &url, &write, tx);
    }

    /// Submit one completed review (comment/approve/request-changes
    /// with a summary body, no inline line comments) through the wire.
    /// The caller two-step arms first; this runs only after the second
    /// tap. Refusals dispatch nothing.
    pub fn forge_submit_review(&mut self, number: u64, event: &str, body: String, tx: &mut Tx) {
        if event == "request-changes" && body.trim().is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let Some((url, head_sha, _)) = self.forge_write_context(number) else {
            return;
        };
        let request_value = submit_review_request(&head_sha, event, &body);
        // No session-scoped submit twin exists; the review-page submit
        // stays the single dispatch (track is still bound so later
        // session-scoped reads of this pair can use it).
        let session_id = self.session.id.clone();
        if !session_id.is_empty() {
            self.track_forge_binding(&session_id, &url);
        }
        let Some(bridge) = &self.bridge else { return };
        let id = bridge.forge_review_submit(&url, &request_value);
        self.forge_thread_request = Some((
            id,
            ForgeThreadOp::Submit {
                number,
                request: request_value,
                fell_back: false,
            },
        ));
        tx.instant();
    }

    /// (url, head-sha fence, has-pending-review) for a thread write.
    fn forge_write_context(&self, number: u64) -> Option<(String, String, bool)> {
        if !self.phase.is_ready() || self.bridge.is_none() {
            return None;
        }
        let entry = self.forge_threads.get(number)?;
        if entry.head_sha.is_empty() {
            return None;
        }
        let pending = entry
            .data
            .as_ref()
            .is_some_and(|data| data.pending_review.is_some());
        Some((
            self.forge_request_url(number)?,
            entry.head_sha.clone(),
            pending,
        ))
    }

    /// Fold one forge thread response. Returns `Err(result)` untouched
    /// when the id belongs to another request, mirroring
    /// [`App::fold_sidechat_response`]. A failed list marks the entry
    /// unavailable (typed degradation; the CLI path is unaffected); a
    /// successful write/submit refreshes the thread list.
    pub(crate) fn fold_forge_thread_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        let Some((request, ref op)) = self.forge_thread_request else {
            return Err(result);
        };
        if request != id {
            return Err(result);
        }
        let op = op.clone();
        self.forge_thread_request.take();
        // A typed unavailable on the session-scoped twin falls back once
        // to the review-page twin (silent: no toast, no unavailable mark)
        // — the session twin needs a binding the CLI list may not have
        // warmed, while the review-page twin serves any provider URL.
        let scope = if self.session.id.is_empty() {
            ForgeScope::ReviewPage
        } else {
            ForgeScope::Session
        };
        let already_fell_back = match &op {
            ForgeThreadOp::List { fell_back, .. }
            | ForgeThreadOp::Write { fell_back, .. }
            | ForgeThreadOp::Submit { fell_back, .. } => *fell_back,
        };
        let fallback = match (&op, &result, &scope) {
            (_, Err(error), ForgeScope::Session)
                if !already_fell_back && Self::forge_unavailable(error) =>
            {
                self.forge_fallback_dispatch(&op)
            }
            _ => None,
        };
        if let Some((request, replay)) = fallback {
            self.forge_thread_request = Some((request, replay));
            tx.instant();
            return Ok(());
        }
        match op {
            ForgeThreadOp::List { number, .. } => match result {
                Ok(value) => match parse_review_data(&value) {
                    Some(data) => self.forge_threads.store(number, data),
                    None => self.forge_threads.mark_unavailable(number),
                },
                Err(_) => self.forge_threads.mark_unavailable(number),
            },
            ForgeThreadOp::Write { number, .. } => match result {
                Ok(value) => match parse_write_outcome(&value) {
                    Ok(()) => {
                        self.notify(crate::t!("notify.forge_thread_done"), tx);
                        self.load_forge_threads(number, true, tx);
                    }
                    Err(message) => {
                        self.forge_threads.mark_unavailable(number);
                        self.notify(crate::t!("notify.error.forge_thread", error = message), tx);
                    }
                },
                Err(error) => {
                    self.forge_threads.mark_unavailable(number);
                    self.notify(crate::t!("notify.error.forge_thread", error = error), tx);
                }
            },
            ForgeThreadOp::Submit { number, .. } => match result {
                Ok(value) => match parse_submit_outcome(&value) {
                    Ok(_) => {
                        self.pr_review_body = TextEdit::new("");
                        self.notify(crate::t!("notify.pr_review_submitted"), tx);
                        self.load_forge_threads(number, true, tx);
                        self.load_pull_requests();
                    }
                    Err(message) => {
                        self.forge_threads.mark_unavailable(number);
                        self.notify(crate::t!("notify.error.forge_thread", error = message), tx);
                    }
                },
                Err(error) => {
                    self.forge_threads.mark_unavailable(number);
                    self.notify(crate::t!("notify.error.forge_thread", error = error), tx);
                }
            },
        }
        tx.instant();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
