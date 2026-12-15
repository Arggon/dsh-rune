use rune::{TextEdit, Tx};
use serde_json::Value;

use crate::forge::threads::{
    ThreadEntry, parse_panel_state, parse_review_data, parse_submit_outcome, parse_write_outcome,
    reply_write, resolve_write, submit_review_request,
};

use super::super::App;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ForgeThreadOp {
    List {
        number: u64,
        fresh: bool,
        fell_back: bool,
    },
    Write {
        number: u64,
        write: Value,
        fell_back: bool,
    },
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
    pub(crate) fn seed_forge_thread_heads(&mut self) {
        let Some(prs) = self.pull_requests.clone() else {
            return;
        };
        for pr in &prs {
            self.forge_threads.seed_head(pr.number, &pr.head_sha);
        }
    }

    pub(crate) fn forge_thread_entry(&self, number: u64) -> Option<&ThreadEntry> {
        self.forge_threads.get(number)
    }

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

    fn forge_request_url(&self, number: u64) -> Option<String> {
        self.pull_requests
            .as_ref()?
            .iter()
            .find(|pr| pr.number == number)
            .map(|pr| pr.url.clone())
            .filter(|url| !url.is_empty())
    }

    fn forge_thread_dispatchable(&self, number: u64) -> bool {
        self.phase.is_ready()
            && self.bridge.is_some()
            && self.forge_request_url(number).is_some()
            && self
                .forge_threads
                .get(number)
                .is_some_and(|entry| !entry.head_sha.is_empty())
    }

    pub fn load_forge_threads(&mut self, number: u64, fresh: bool, tx: &mut Tx) {
        self.seed_forge_thread_heads();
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

    pub fn forge_submit_review(&mut self, number: u64, event: &str, body: String, tx: &mut Tx) {
        if event == "request-changes" && body.trim().is_empty() {
            self.notify(crate::t!("notify.enter_review_comment"), tx);
            return;
        }
        let Some((url, head_sha, _)) = self.forge_write_context(number) else {
            return;
        };
        let request_value = submit_review_request(&head_sha, event, &body);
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
