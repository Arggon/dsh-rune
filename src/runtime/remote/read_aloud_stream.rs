//! Generic session-stream consumption for `readAloud/synthesize` (and the
//! identically-shaped `readAloud/sample`).
//!
//! The mux already speaks open/item/end/cancel; `follow.rs` consumes the
//! session journal and `backend.rs` routes items by stream id. This module
//! adds the smallest scoped consumer for one segment's audio stream: the
//! dispatch thread opens it, registers a frame sink by stream id, and the
//! mux thread routes `ServerFrame::Item` values (AudioFrame JSON) to that
//! sink until `End` or `Error`. The sink is an `mpsc::Sender` the app owns;
//! cancelling removes the sink and sends the mux cancel frame.
//!
//! Why a dedicated module instead of extending `follow.rs`: follow items
//! are session journal records synthesized into `Event::Session`; audio
//! frames are raw payloads with a different lifecycle (one shot per
//! segment, consumed by the poll loop). Keeping the shape here means the
//! backend routing stays a two-line stream-id lookup.

use std::sync::mpsc::Sender;

use serde_json::{Value, json};

use super::backend::RemoteInner;
use super::mux::{cancel_frame, new_stream_id, open_frame};

/// One routed stream outcome, in arrival order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StreamOutcome {
    /// One host item (`AudioFrame` JSON) for the stream.
    Item(Value),
    /// The host half-closed the stream (all frames delivered).
    End,
    /// The stream failed; `code`/`message` mirror the mux error frame and
    /// `details` carries the Remote error details (`{reason, code?}`).
    Error {
        /// Wire failure code (for example `readAloud/synthesis-failed`).
        code: String,
        /// Wire failure message.
        message: String,
        /// Wire failure details.
        details: Value,
    },
}

impl RemoteInner {
    /// Open one stream and register its outcome sink. Returns the mux
    /// stream id the caller cancels with [`Self::cancel_read_aloud_stream`].
    /// The sink receives at most the host's frames plus one terminal
    /// outcome; frames arriving after removal are dropped.
    pub(super) fn open_read_aloud_stream(
        &self,
        endpoint: &str,
        args: Value,
        sink: Sender<StreamOutcome>,
    ) -> Result<String, String> {
        let stream_id = new_stream_id();
        if let Ok(mut streams) = self.read_aloud_streams.lock() {
            streams.insert(stream_id.clone(), sink);
        }
        if let Err(error) = self.send_mux(open_frame(&stream_id, endpoint, args)) {
            if let Ok(mut streams) = self.read_aloud_streams.lock() {
                streams.remove(&stream_id);
            }
            return Err(error);
        }
        Ok(stream_id)
    }

    /// Cancel one open read-aloud stream: drop its sink and ask the host
    /// to stop synthesizing (the host contract's cancellation path).
    pub(super) fn cancel_read_aloud_stream(&self, stream_id: &str) {
        if let Ok(mut streams) = self.read_aloud_streams.lock() {
            streams.remove(stream_id);
        }
        let _ = self.send_mux(cancel_frame(stream_id));
    }

    /// Route one mux item to its read-aloud sink. Taken (removed) on the
    /// terminal outcome by the matching `on_*` helpers in backend.rs.
    pub(super) fn read_aloud_sink(&self, stream_id: &str) -> Option<Sender<StreamOutcome>> {
        self.read_aloud_streams
            .lock()
            .ok()
            .and_then(|streams| streams.get(stream_id).cloned())
    }

    /// Drop one sink without a terminal outcome (host half-close handled by
    /// the caller, which already removed it).
    pub(super) fn remove_read_aloud_sink(&self, stream_id: &str) {
        if let Ok(mut streams) = self.read_aloud_streams.lock() {
            streams.remove(stream_id);
        }
    }
}

/// Wire args for one `readAloud/synthesize` segment stream: the plan's
/// `{sessionId, messageId, seq, voice, start, end}` under the endpoint's
/// `request` parameter. Pure, so the golden tests pin it beside the plan.
#[allow(dead_code)] // wire-shape documented; plans.rs builds inline args
pub(super) fn synthesize_args(
    session_id: &str,
    message_id: &str,
    seq: u64,
    voice: &str,
    start: u64,
    end: u64,
) -> Value {
    json!({
        "request": {
            "sessionId": session_id,
            "messageId": message_id,
            "seq": seq,
            "voice": voice,
            "start": start,
            "end": end,
        }
    })
}

/// Wire args for one `readAloud/sample` audition stream (`SampleRequest`).
#[allow(dead_code)] // wire-shape documented; plans.rs builds inline args
pub(super) fn sample_args(voice: &str, language: &str) -> Value {
    json!({ "request": { "voice": voice, "language": language } })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesize_args_mirror_the_segment_request() {
        assert_eq!(
            synthesize_args("s1", "m1", 42, "stella", 120, 300),
            json!({
                "request": {
                    "sessionId": "s1",
                    "messageId": "m1",
                    "seq": 42,
                    "voice": "stella",
                    "start": 120,
                    "end": 300,
                }
            })
        );
    }

    #[test]
    fn sample_args_mirror_the_sample_request() {
        assert_eq!(
            sample_args("tide", "en"),
            json!({ "request": { "voice": "tide", "language": "en" } })
        );
    }
}
