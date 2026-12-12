//! Read-aloud app wiring: toggle, plan fold, segment dispatch, frame
//! folds, stop, and the poll-side playback drain.
//!
//! Mirrors the DSH Web Reader (`client/reader.ts`): one reading at a time;
//! segments requested one by one, each only when buffered audio falls to
//! the plan's `dispatchBelowMs`; a passing failure keeps the plan so the
//! next Listen resumes at the failed segment. Transport lives in the
//! remote backend (`Plan::Stream`); frames arrive as successive
//! `Event::Response`s under the synthesize request id and are decoded here
//! on the poll path, never blocking the UI on the network. Playback state
//! and pacing live in `crate::voice::read_aloud`.

use rune::Tx;
use serde_json::Value;

use super::App;
use crate::voice::read_aloud::{ReadingNotice, should_dispatch_segment};

impl App {
    /// Whether `message_id` is the message currently being read.
    pub(crate) fn reading_message(&self, message_id: &str) -> bool {
        self.read_aloud
            .reading
            .as_ref()
            .is_some_and(|(_, current)| current == message_id)
    }

    /// Start or stop reading one assistant message, mirroring the Web
    /// `Reader.toggle`: a second click on the reading message stops it;
    /// any other click stops the current run first, resumes a kept plan
    /// when the same message was interrupted by a passing failure, and
    /// otherwise asks the host for a fresh plan.
    pub(crate) fn toggle_read_aloud(&mut self, session_id: &str, message_id: &str, tx: &mut Tx) {
        let was_reading = self.reading_message(message_id);
        // Stop preserves a kept plan for resume; only a fresh toggle of a
        // different message (or an explicit stop elsewhere) drops it.
        // `stop_read_aloud` clears `kept`, so capture it first and restore
        // when this toggle is the same message being resumed.
        let kept_before = self.read_aloud.kept.clone();
        self.stop_read_aloud(tx);
        if was_reading {
            return;
        }
        if self.read_aloud.kept.is_none() {
            self.read_aloud.kept = kept_before;
        }
        if message_id.is_empty() {
            self.notify(crate::t!("notify.read_aloud.failed"), tx);
            return;
        }
        self.read_aloud.reading = Some((session_id.to_string(), message_id.to_string()));
        self.read_aloud.audible = false;
        self.read_aloud.closing = false;
        let kept = self
            .read_aloud
            .kept
            .take()
            .filter(|(kept_session, kept_message, _, _)| {
                kept_session == session_id && kept_message == message_id
            });
        if let Some((_, _, plan, next)) = kept {
            self.read_aloud.plan = Some(plan);
            self.read_aloud.next_segment = next;
            self.read_aloud.received_segment = Some(next);
            if let Err(error) = self.read_aloud.open_output() {
                self.finish_reading(Some(ReadingNotice::Failed), tx, error);
                return;
            }
            self.maybe_dispatch_segment(tx);
            tx.instant();
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.finish_reading(Some(ReadingNotice::Failed), tx, "no bridge".to_string());
            return;
        };
        self.read_aloud_plan_request = Some(bridge.read_aloud_plan(session_id, message_id));
        tx.instant();
    }

    /// Stop the reading in progress and forget a kept plan, mirroring the
    /// Web `stop`/`dispose`. The stream cancel is best-effort: the host
    /// stops synthesizing, and any frame already in flight is dropped by
    /// the id checks in `fold_read_aloud_response`.
    pub(crate) fn stop_read_aloud(&mut self, tx: &mut Tx) {
        if let Some(id) = self.read_aloud_segment_request.take()
            && let Some(bridge) = &self.bridge
        {
            self.read_aloud_cancel_request = Some(bridge.read_aloud_cancel(id));
        }
        self.read_aloud_plan_request = None;
        self.read_aloud.close();
        self.read_aloud.reading = None;
        self.read_aloud.plan = None;
        self.read_aloud.next_segment = 0;
        self.read_aloud.received_segment = None;
        self.read_aloud.kept = None;
        tx.instant();
    }

    /// Dispatch the next segment when pacing allows. Segment 0 always
    /// dispatches; later segments wait until buffered audio falls to the
    /// plan threshold (the host contract). The poll drain re-checks this
    /// every tick while a run is active.
    fn maybe_dispatch_segment(&mut self, tx: &mut Tx) {
        let index = self.read_aloud.next_segment;
        let (plan, reading) = match (&self.read_aloud.plan, &self.read_aloud.reading) {
            (Some(plan), Some(reading)) => (plan.clone(), reading.clone()),
            _ => return,
        };
        if index >= plan.segments.len() {
            return;
        }
        if self.read_aloud_segment_request.is_some() {
            return;
        }
        if !should_dispatch_segment(index, self.read_aloud.buffered_ms(), plan.dispatch_below_ms) {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        let segment = plan.segments[index];
        let id = bridge.read_aloud_synthesize(
            &reading.0,
            &reading.1,
            plan.seq,
            &plan.voice,
            segment.start,
            segment.end,
        );
        self.read_aloud_segment_request = Some(id);
        tx.instant();
    }

    /// Fold one `readAloud/*` response. Returns `Err(result)` untouched
    /// when the id belongs to none of them, mirroring the host-response
    /// chain. Plan ids fold the plan; segment ids fold AudioFrames (each
    /// `Ok` value is one frame) and the `{streamEnded: true}` terminator;
    /// cancel ids are the stop acknowledgement and fold silently.
    pub(crate) fn fold_read_aloud_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.read_aloud_cancel_request {
            self.read_aloud_cancel_request = None;
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud_plan_request {
            self.read_aloud_plan_request = None;
            match result {
                Ok(value) => match crate::voice::read_aloud::parse_reading_plan(&value) {
                    Some(plan) => {
                        if plan.segments.is_empty() {
                            self.finish_reading(Some(ReadingNotice::NoText), tx, String::new());
                            return Ok(());
                        }
                        self.read_aloud.plan = Some(plan);
                        self.read_aloud.next_segment = 0;
                        self.read_aloud.received_segment = Some(0);
                        if let Err(error) = self.read_aloud.open_output() {
                            self.finish_reading(Some(ReadingNotice::Failed), tx, error);
                            return Ok(());
                        }
                        self.maybe_dispatch_segment(tx);
                    }
                    None => {
                        self.finish_reading(Some(ReadingNotice::Failed), tx, String::new());
                    }
                },
                Err(error) => {
                    let notice = notice_of(&error);
                    self.finish_reading(Some(notice), tx, error.message);
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud_segment_request {
            match result {
                Ok(value) => {
                    if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                        self.on_segment_stream_ended(tx);
                    } else if let Some(samples) =
                        crate::voice::read_aloud::parse_audio_frame(&value)
                    {
                        // Advance `next_segment` only once the segment was
                        // received in full, so a failure leaves it at the
                        // failed segment for resume.
                        self.read_aloud.enqueue(&samples);
                    }
                    // A malformed frame is dropped, never wedging the run.
                }
                Err(error) => {
                    let notice = notice_of(&error);
                    self.read_aloud_segment_request = None;
                    self.finish_reading(Some(notice), tx, error.message);
                    return Ok(());
                }
            }
            tx.instant();
            return Ok(());
        }
        Err(result)
    }

    /// One segment stream ended cleanly: advance past it, then either
    /// dispatch the next segment (when pacing allows) or close the run so
    /// the poll drain ends it once the queue plays out.
    fn on_segment_stream_ended(&mut self, tx: &mut Tx) {
        self.read_aloud_segment_request = None;
        let index = self.read_aloud.next_segment;
        let done = self
            .read_aloud
            .plan
            .as_ref()
            .is_some_and(|plan| index + 1 >= plan.segments.len());
        self.read_aloud.next_segment = index + 1;
        self.read_aloud.received_segment = Some(index + 1);
        if done {
            self.read_aloud.closing = true;
        } else {
            self.maybe_dispatch_segment(tx);
        }
    }

    /// End the current run: keep the plan when the failure passes (so the
    /// next Listen resumes at the failed segment), otherwise drop it, and
    /// notify with the notice copy. Audio already queued plays to its end
    /// before the button clears on a failure, mirroring the Web `end`.
    fn finish_reading(&mut self, notice: Option<ReadingNotice>, tx: &mut Tx, _error: String) {
        let (session_id, message_id) = self
            .read_aloud
            .reading
            .clone()
            .unwrap_or_else(|| (self.session.id.clone(), String::new()));
        let keep = notice.as_ref().is_some_and(ReadingNotice::passing)
            && self.read_aloud.plan.is_some()
            && !message_id.is_empty();
        if keep {
            let plan = self.read_aloud.plan.clone().expect("kept plan checked");
            let next = self.read_aloud.next_segment;
            self.read_aloud.kept = Some((session_id, message_id, plan, next));
        }
        self.read_aloud_plan_request = None;
        self.read_aloud_segment_request = None;
        self.read_aloud.reading = None;
        self.read_aloud.plan = None;
        self.read_aloud.next_segment = 0;
        self.read_aloud.received_segment = None;
        self.read_aloud.closing = false;
        self.read_aloud.close();
        if let Some(notice) = notice {
            self.notify(notice_copy(&notice), tx);
        }
    }

    /// Poll-side drain: flush retained samples, refresh the audible phase,
    /// dispatch the next segment when pacing allows, and end a closing run
    /// once its queue has played out. Returns `true` when state changed.
    pub(crate) fn drain_read_aloud(&mut self, tx: &mut Tx) -> bool {
        if self.read_aloud.reading.is_none() && self.read_aloud.plan.is_none() {
            return false;
        }
        let mut changed = false;
        if self.read_aloud.drain() {
            changed = true;
        }
        if self.read_aloud_segment_request.is_none()
            && !self.read_aloud.closing
            && self.read_aloud.plan.is_some()
        {
            let before = self.read_aloud_segment_request;
            self.maybe_dispatch_segment(tx);
            changed |= before != self.read_aloud_segment_request;
        }
        if self.read_aloud.closing && self.read_aloud.drained() {
            self.finish_reading(None, tx, String::new());
            changed = true;
        }
        // Keep the poll loop awake while audio is buffered: the next frame
        // must land to dispatch the following segment and to end the run.
        if self.read_aloud.reading.is_some() {
            tx.wake_after(std::time::Duration::from_millis(250));
        }
        changed
    }
}

fn notice_of(error: &crate::runtime::RpcError) -> ReadingNotice {
    let remote_code = error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .and_then(Value::as_str);
    let synthesis_code = error
        .data
        .as_ref()
        .and_then(|data| data.get("code"))
        .and_then(Value::as_str);
    crate::voice::read_aloud::reading_notice_of(remote_code, synthesis_code)
}

fn notice_copy(notice: &ReadingNotice) -> String {
    match notice {
        ReadingNotice::NoText => crate::t!("notify.read_aloud.no_text").to_string(),
        ReadingNotice::MessageNotFound => {
            crate::t!("notify.read_aloud.message_not_found").to_string()
        }
        ReadingNotice::StalePlan => crate::t!("notify.read_aloud.stale_plan").to_string(),
        ReadingNotice::Synthesis(code) => match code.as_str() {
            "sign-in-required" => crate::t!("notify.read_aloud.sign_in_required").to_string(),
            "api-key-invalid" => crate::t!("notify.read_aloud.api_key_invalid").to_string(),
            "quota-exceeded" => crate::t!("notify.read_aloud.quota_exceeded").to_string(),
            "rate-limited" => crate::t!("notify.read_aloud.rate_limited").to_string(),
            "service-unavailable" => crate::t!("notify.read_aloud.service_unavailable").to_string(),
            "timeout" => crate::t!("notify.read_aloud.timeout").to_string(),
            "text-rejected" => crate::t!("notify.read_aloud.text_rejected").to_string(),
            _ => crate::t!("notify.read_aloud.failed").to_string(),
        },
        ReadingNotice::Failed => crate::t!("notify.read_aloud.failed").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recording backend seam (mirrors voice tests): captures dispatch
    /// frames and answers the plan unary, then folds synthesize frames.
    struct RecordingBackend {
        sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>,
    }

    impl crate::runtime::backend::Backend for RecordingBackend {
        fn dispatch(&self, id: u64, method: &str, params: Value) {
            self.sent
                .lock()
                .expect("recording lock")
                .push((id, method.to_string(), params));
        }

        fn respond(&self, _id: crate::runtime::RpcId, _result: Value) {}

        fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}

        fn shutdown(&self, _id: u64) {}
    }

    type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

    fn app_with_recording_bridge() -> (App, SentFrames) {
        let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let backend = RecordingBackend { sent: sent.clone() };
        let (_tx, rx) = std::sync::mpsc::channel();
        let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
        let mut app = App {
            bridge: Some(bridge),
            ..Default::default()
        };
        app.session.id = "s1".to_string();
        (app, sent)
    }

    fn plan_fixture() -> Value {
        serde_json::json!({
            "seq": 42,
            "segments": [{ "start": 0, "end": 120 }, { "start": 120, "end": 300 }],
            "dispatchBelowMs": 15000,
            "sampleRate": 24000,
            "voice": "stella",
        })
    }

    fn sent_methods(sent: &SentFrames) -> Vec<String> {
        sent.lock()
            .expect("recording lock")
            .iter()
            .map(|(_, method, _)| method.clone())
            .collect()
    }

    #[test]
    fn toggle_without_bridge_notifies_typed_and_touches_nothing() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = App::default();
        app.session.id = "s1".to_string();
        app.draft = rune::TextEdit::new("keep me");
        let mut tx = Tx::default();
        app.toggle_read_aloud("s1", "m1", &mut tx);
        assert!(app.read_aloud.reading.is_none());
        assert_eq!(app.draft.text, "keep me");
        assert!(app.toast.is_some(), "typed unavailable notice shown");
    }

    #[test]
    fn toggle_dispatches_plan_and_folds_to_first_segment() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.toggle_read_aloud("s1", "m1", &mut tx);
        assert_eq!(sent_methods(&sent), ["readAloud/plan"]);
        assert_eq!(
            sent.lock().expect("recording lock")[0].2,
            serde_json::json!({ "sessionId": "s1", "messageId": "m1" })
        );
        let plan_id = app.read_aloud_plan_request.expect("plan id");
        app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
            .expect("handled");
        assert_eq!(app.read_aloud_plan_request, None);
        assert!(app.reading_message("m1"));
        assert_eq!(app.read_aloud.next_segment, 0);
        let segment_id = app.read_aloud_segment_request.expect("segment dispatched");
        assert_eq!(
            sent_methods(&sent),
            ["readAloud/plan", "readAloud/synthesize"]
        );
        assert_eq!(
            sent.lock().expect("recording lock")[1].2,
            serde_json::json!({
                "sessionId": "s1", "messageId": "m1", "seq": 42, "voice": "stella",
                "start": 0, "end": 120,
            })
        );
        // One audio frame folds into the player queue without advancing.
        app.handle_response_host(
            segment_id,
            Ok(serde_json::json!({ "pcm": "AQD+/ywB" })),
            &mut tx,
        )
        .expect("handled");
        assert_eq!(app.read_aloud.next_segment, 0);
        assert!(app.read_aloud.audible);
        // Stream end advances and dispatches segment 1 (paced: queue drained
        // below the generous fixture threshold).
        app.handle_response_host(
            segment_id,
            Ok(serde_json::json!({ "streamEnded": true })),
            &mut tx,
        )
        .expect("handled");
        assert_eq!(app.read_aloud.next_segment, 1);
        let second_id = app.read_aloud_segment_request.expect("second segment");
        assert_ne!(second_id, segment_id);
        assert_eq!(
            sent.lock().expect("recording lock")[2].2,
            serde_json::json!({
                "sessionId": "s1", "messageId": "m1", "seq": 42, "voice": "stella",
                "start": 120, "end": 300,
            })
        );
    }

    #[test]
    fn second_toggle_stops_and_cancels() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.toggle_read_aloud("s1", "m1", &mut tx);
        let plan_id = app.read_aloud_plan_request.expect("plan id");
        app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
            .expect("handled");
        let segment_id = app.read_aloud_segment_request.expect("segment id");
        app.toggle_read_aloud("s1", "m1", &mut tx);
        assert!(!app.reading_message("m1"));
        assert_eq!(app.read_aloud_segment_request, None);
        assert_eq!(
            sent_methods(&sent).last().map(String::as_str),
            Some("readAloud/cancel")
        );
        assert_eq!(
            sent.lock()
                .expect("recording lock")
                .last()
                .expect("cancel frame")
                .2,
            serde_json::json!({ "id": segment_id })
        );
    }

    #[test]
    fn empty_plan_and_not_found_notify_without_playing() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, _sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.toggle_read_aloud("s1", "m1", &mut tx);
        let plan_id = app.read_aloud_plan_request.expect("plan id");
        app.handle_response_host(
            plan_id,
            Ok(serde_json::json!({
                "seq": 1, "segments": [], "dispatchBelowMs": 15000,
                "sampleRate": 24000, "voice": "stella",
            })),
            &mut tx,
        )
        .expect("handled");
        assert!(app.read_aloud.reading.is_none());
        assert!(app.toast.is_some());
        // A fresh toggle refused by the host folds the typed notice.
        app.toggle_read_aloud("s1", "missing", &mut tx);
        let plan_id = app.read_aloud_plan_request.expect("second plan id");
        let error = crate::runtime::RpcError {
            code: None,
            message: "readAloud/message-not-found: no such message".to_string(),
            data: Some(
                serde_json::json!({ "remoteCode": "readAloud/message-not-found", "reason": "message-not-found" }),
            ),
        };
        app.handle_response_host(plan_id, Err(error), &mut tx)
            .expect("handled");
        assert!(app.read_aloud.reading.is_none());
        assert!(app.toast.is_some());
    }

    #[test]
    fn passing_synthesis_failure_keeps_plan_for_resume() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let (mut app, _sent) = app_with_recording_bridge();
        let mut tx = Tx::default();
        app.toggle_read_aloud("s1", "m1", &mut tx);
        let plan_id = app.read_aloud_plan_request.expect("plan id");
        app.handle_response_host(plan_id, Ok(plan_fixture()), &mut tx)
            .expect("handled");
        let segment_id = app.read_aloud_segment_request.expect("segment id");
        let error = crate::runtime::RpcError {
            code: None,
            message: "readAloud/synthesis-failed: rate limited".to_string(),
            data: Some(serde_json::json!({
                "remoteCode": "readAloud/synthesis-failed",
                "reason": "rate limited",
                "code": "rate-limited",
            })),
        };
        app.handle_response_host(segment_id, Err(error), &mut tx)
            .expect("handled");
        assert!(app.read_aloud.reading.is_none());
        let kept = app
            .read_aloud
            .kept
            .as_ref()
            .expect("passing failure keeps the plan");
        assert_eq!(kept.0, "s1");
        assert_eq!(kept.1, "m1");
        assert_eq!(kept.3, 0, "resume restarts at the failed segment");
        // Toggling Listen again resumes without a new plan request.
        app.toggle_read_aloud("s1", "m1", &mut tx);
        assert!(app.reading_message("m1"));
        assert!(app.read_aloud_segment_request.is_some());
    }

    #[test]
    fn foreign_response_ids_pass_through_untouched() {
        let mut app = App::default();
        let mut tx = Tx::default();
        let outcome = app.fold_read_aloud_response(
            999,
            Ok(serde_json::json!({ "pcm": "AQD+/ywB" })),
            &mut tx,
        );
        assert!(outcome.is_err(), "unknown ids stay for later handlers");
    }
}
