//! session/follow journal handling: snapshot records, live events, and
//! assistant-stream frames become the same Events the stdio backend emits.
//!
//! Follow frame union (session-controller types): snapshot {header, cursor,
//! records, hasMore, projections, assistantStream?}, event entries
//! {type:event, event}, and assistant-stream {type:assistant-stream, frame}.
//! The gateway assistant-stream frame shape matches the SDK notification
//! frame, so the existing assistant_stream parser is the adapter.

use serde_json::{Value, json};

use super::backend::RemoteInner;
use crate::runtime::Event;

impl RemoteInner {
    /// Apply one follow item for session_id. Snapshot items also mark the
    /// stream ready for its resume waiter.
    pub(super) fn on_follow_item(&self, session_id: &str, value: &Value) {
        match value.get("type").and_then(Value::as_str) {
            Some("snapshot") => self.on_snapshot(session_id, value),
            Some("event") => {
                if let Some(event) = value.get("event") {
                    self.emit(Event::Session {
                        session_id: session_id.to_owned(),
                        event: event.clone(),
                    });
                }
            }
            Some("assistant-stream") => {
                if let Some(frame) = value.get("frame")
                    && let Some((_, parsed)) = crate::runtime::assistant_stream::parse(
                        &json!({ "sessionId": session_id, "frame": frame }),
                    )
                {
                    self.emit(Event::AssistantStream {
                        session_id: session_id.to_owned(),
                        frame: parsed,
                    });
                }
            }
            _ => {}
        }
    }

    fn on_snapshot(&self, session_id: &str, value: &Value) {
        if let Some(cursor) = value.get("cursor").and_then(Value::as_i64)
            && let Ok(mut cursors) = self.follow_cursors.lock()
        {
            cursors.insert(session_id.to_owned(), cursor);
        }
        if let Some(records) = value.get("records").and_then(Value::as_array) {
            for record in records {
                if record.get("type").and_then(Value::as_str) == Some("event")
                    && let Some(event) = record.get("event")
                {
                    self.emit(Event::Session {
                        session_id: session_id.to_owned(),
                        event: event.clone(),
                    });
                }
            }
        }
        if let Some(baseline) = value.get("assistantStream") {
            for frame in baseline_events(session_id, baseline) {
                self.emit(frame);
            }
        }
        if let Ok(mut seen) = self.snapshot_seen.lock() {
            seen.insert(session_id.to_owned());
        }
    }
}

/// Rebuild live assistant-stream frames from a follow opening baseline: a
/// start frame, one chunk frame per accumulated chunk, positioned at the
/// attempt's nextIndex, so the provisional assembler sees a dense sequence.
fn baseline_events(session_id: &str, baseline: &Value) -> Vec<Event> {
    let Some(attempt) = baseline
        .get("activeAttempt")
        .filter(|value| !value.is_null())
    else {
        return Vec::new();
    };
    let revision = baseline
        .get("revision")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    let attempt_id = attempt
        .get("attemptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut frames = vec![json!({
        "type": "start",
        "attemptId": attempt_id,
        "revision": revision,
        "startedAfterSeq": attempt.get("startedAfterSeq").cloned().unwrap_or_else(|| json!(0)),
        "turn": attempt.get("turn").cloned().unwrap_or_else(|| json!(0)),
        "step": attempt.get("step").cloned().unwrap_or_else(|| json!(0)),
    })];
    if let Some(chunks) = attempt.get("stream").and_then(Value::as_array) {
        for (index, chunk) in chunks.iter().enumerate() {
            frames.push(json!({
                "type": "chunk",
                "attemptId": attempt_id,
                "revision": revision,
                "index": index,
                "time": 0,
                "chunk": chunk,
            }));
        }
    }
    frames
        .iter()
        .filter_map(|frame| {
            crate::runtime::assistant_stream::parse(
                &json!({ "sessionId": session_id, "frame": frame }),
            )
            .map(|(_, parsed)| Event::AssistantStream {
                session_id: session_id.to_owned(),
                frame: parsed,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::provisional::AssistantStreamFrame;

    #[test]
    fn baseline_rebuilds_start_then_dense_chunks() {
        let baseline = json!({
            "revision": 4,
            "activeAttempt": {
                "attemptId": "a1", "startedAfterSeq": 9, "turn": 1, "step": 0, "nextIndex": 2,
                "stream": [{ "type": "text-delta", "index": 0, "text": "he" }, { "type": "text-delta", "index": 0, "text": "llo" }],
            },
        });
        let events = baseline_events("s1", &baseline);
        assert_eq!(events.len(), 3);
        assert!(matches!(
            events[0],
            Event::AssistantStream {
                frame: AssistantStreamFrame::Start { .. },
                ..
            }
        ));
        assert!(matches!(
            events[1],
            Event::AssistantStream {
                frame: AssistantStreamFrame::Chunk { index: 0, .. },
                ..
            }
        ));
        assert!(matches!(
            events[2],
            Event::AssistantStream {
                frame: AssistantStreamFrame::Chunk { index: 1, .. },
                ..
            }
        ));
    }

    #[test]
    fn baseline_without_active_attempt_is_empty() {
        assert!(baseline_events("s1", &json!({ "revision": 1 })).is_empty());
        assert!(baseline_events("s1", &json!({ "revision": 1, "activeAttempt": null })).is_empty());
    }
}
