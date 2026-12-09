//! Mapping for `session.assistant-stream` notifications.
//!
//! Well-formed params become one typed frame; malformed params (missing
//! session or frame fields, unknown frame types, wrong field types) drop
//! silently, following the unknown-method drop pattern in
//! [`super::protocol`]. An unknown chunk variant inside a well-formed chunk
//! frame maps to [`AssistantChunk::Unknown`] so ordering counters still
//! advance and rendering waits for the durable settlement.

use serde_json::Value;

use crate::model::provisional::{AssistantChunk, AssistantStreamFrame, AssistantStreamOutcome};

/// Parse `session.assistant-stream` params into `(session_id, frame)`.
pub(crate) fn parse(params: &Value) -> Option<(String, AssistantStreamFrame)> {
    let session_id = string_field(params, "sessionId")?;
    if session_id.is_empty() {
        return None;
    }
    let frame = params.get("frame")?;
    let attempt_id = string_field(frame, "attemptId")?;
    if attempt_id.is_empty() {
        return None;
    }
    let revision = u64_field(frame, "revision")?;
    let parsed = match string_field(frame, "type")?.as_str() {
        "start" => AssistantStreamFrame::Start {
            attempt_id,
            revision,
            started_after_seq: i64_field(frame, "startedAfterSeq")?,
            turn: u32_field(frame, "turn")?,
            step: u32_field(frame, "step")?,
        },
        "chunk" => {
            let index = u64_field(frame, "index")?;
            let _time = u64_field(frame, "time")?;
            let chunk = parse_chunk(frame.get("chunk")?)?;
            AssistantStreamFrame::Chunk {
                attempt_id,
                revision,
                index,
                chunk,
            }
        }
        "end" => {
            let index = u64_field(frame, "index")?;
            let outcome = parse_outcome(frame.get("outcome")?)?;
            AssistantStreamFrame::End {
                attempt_id,
                revision,
                index,
                outcome,
            }
        }
        _ => return None,
    };
    Some((session_id, parsed))
}

fn parse_chunk(chunk: &Value) -> Option<AssistantChunk> {
    let parsed = match string_field(chunk, "type")?.as_str() {
        "block-start" => AssistantChunk::BlockStart {
            block_index: u32_field(chunk, "index")?,
            block_type: string_field(chunk, "blockType")?,
        },
        "text-delta" => AssistantChunk::TextDelta {
            block_index: u32_field(chunk, "index")?,
            text: string_field(chunk, "text")?,
        },
        "reasoning-delta" => AssistantChunk::ReasoningDelta {
            block_index: u32_field(chunk, "index")?,
            text: string_field(chunk, "text")?,
        },
        "tool-call-delta" => AssistantChunk::ToolCallDelta {
            block_index: u32_field(chunk, "index")?,
            arguments_delta: string_field(chunk, "argumentsDelta")?,
        },
        "block-end" => {
            let block = chunk.get("block")?;
            AssistantChunk::BlockEnd {
                block_index: u32_field(chunk, "index")?,
                block_type: Some(string_field(block, "type")?),
            }
        }
        "usage" => AssistantChunk::Usage,
        "finish" => AssistantChunk::Finish,
        _ => AssistantChunk::Unknown,
    };
    Some(parsed)
}

fn parse_outcome(outcome: &Value) -> Option<AssistantStreamOutcome> {
    match string_field(outcome, "kind")?.as_str() {
        "committed" => {
            let event_type = string_field(outcome, "eventType")?;
            if event_type != "assistant/message" && event_type != "assistant/attempt" {
                return None;
            }
            Some(AssistantStreamOutcome::Committed {
                event_type,
                seq: u64_field(outcome, "seq")?,
            })
        }
        "abandoned" => Some(AssistantStreamOutcome::Abandoned),
        _ => None,
    }
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn u64_field(value: &Value, key: &str) -> Option<u64> {
    value.get(key).and_then(Value::as_u64)
}

fn i64_field(value: &Value, key: &str) -> Option<i64> {
    value.get(key).and_then(Value::as_i64)
}

fn u32_field(value: &Value, key: &str) -> Option<u32> {
    u64_field(value, key).and_then(|number| u32::try_from(number).ok())
}

#[cfg(test)]
mod tests {
    use super::super::Event;
    use super::*;

    fn params(frame: Value) -> Value {
        serde_json::json!({"sessionId": "s1", "frame": frame})
    }

    #[test]
    fn maps_well_formed_start_chunk_and_end_frames() {
        let start = parse(&params(serde_json::json!({
            "type": "start", "attemptId": "s1:3", "revision": 9,
            "startedAfterSeq": 41, "turn": 2, "step": 1
        })))
        .expect("start frame");
        assert_eq!(
            start,
            (
                "s1".to_string(),
                AssistantStreamFrame::Start {
                    attempt_id: "s1:3".to_string(),
                    revision: 9,
                    started_after_seq: 41,
                    turn: 2,
                    step: 1,
                }
            )
        );

        let chunk = parse(&params(serde_json::json!({
            "type": "chunk", "attemptId": "s1:3", "revision": 10, "index": 0,
            "time": 1789625680177_u64,
            "chunk": {"type": "text-delta", "index": 0, "text": "Hel"}
        })))
        .expect("chunk frame");
        assert_eq!(
            chunk.1,
            AssistantStreamFrame::Chunk {
                attempt_id: "s1:3".to_string(),
                revision: 10,
                index: 0,
                chunk: AssistantChunk::TextDelta {
                    block_index: 0,
                    text: "Hel".to_string(),
                },
            }
        );

        let end = parse(&params(serde_json::json!({
            "type": "end", "attemptId": "s1:3", "revision": 14, "index": 4,
            "outcome": {"kind": "committed", "eventType": "assistant/message", "seq": 47}
        })))
        .expect("end frame");
        assert_eq!(
            end.1,
            AssistantStreamFrame::End {
                attempt_id: "s1:3".to_string(),
                revision: 14,
                index: 4,
                outcome: AssistantStreamOutcome::Committed {
                    event_type: "assistant/message".to_string(),
                    seq: 47,
                },
            }
        );
    }

    #[test]
    fn unknown_chunk_variant_maps_without_dropping_the_frame() {
        let parsed = parse(&params(serde_json::json!({
            "type": "chunk", "attemptId": "s1:3", "revision": 10, "index": 0,
            "time": 5, "chunk": {"type": "future-delta", "index": 0, "payload": 1}
        })))
        .expect("unknown chunk still parses");
        assert_eq!(
            parsed.1,
            AssistantStreamFrame::Chunk {
                attempt_id: "s1:3".to_string(),
                revision: 10,
                index: 0,
                chunk: AssistantChunk::Unknown,
            }
        );
    }

    #[test]
    fn malformed_frames_drop_silently() {
        let cases = [
            serde_json::json!({"frame": {"type": "start", "attemptId": "a", "revision": 1, "startedAfterSeq": -1, "turn": 1, "step": 0}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "pause", "attemptId": "a", "revision": 1}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "start", "attemptId": "a", "revision": 1, "startedAfterSeq": -1, "turn": 1}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "chunk", "attemptId": "a", "revision": "2", "index": 0, "time": 1, "chunk": {"type": "text-delta", "index": 0, "text": "x"}}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "chunk", "attemptId": "a", "revision": 2, "index": 0, "time": 1, "chunk": {"type": "text-delta", "index": 0}}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "chunk", "attemptId": "a", "revision": 2, "index": 0, "time": 1, "chunk": {"type": "tool-call-delta", "index": 0}}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "end", "attemptId": "a", "revision": 2, "index": 1, "outcome": {"kind": "committed", "eventType": "assistant/message"}}}),
            serde_json::json!({"sessionId": "s1", "frame": {"type": "end", "attemptId": "a", "revision": 2, "index": 1, "outcome": {"kind": "mystery"}}}),
            serde_json::json!({"sessionId": "s1"}),
        ];
        for case in &cases {
            assert!(parse(case).is_none(), "expected drop for {case}");
        }
    }

    #[test]
    fn notification_mapping_produces_an_assistant_stream_event() {
        let event = super::super::protocol::notification_event(
            "session.assistant-stream",
            &params(serde_json::json!({
                "type": "chunk", "attemptId": "s1:3", "revision": 10, "index": 0,
                "time": 5, "chunk": {"type": "reasoning-delta", "index": 0, "text": "hm"}
            })),
        )
        .expect("stream event");
        match event {
            Event::AssistantStream { session_id, frame } => {
                assert_eq!(session_id, "s1");
                assert!(matches!(
                    frame,
                    AssistantStreamFrame::Chunk {
                        chunk: AssistantChunk::ReasoningDelta { .. },
                        ..
                    }
                ));
            }
            other => panic!("expected assistant stream event, got {other:?}"),
        }
        assert!(
            super::super::protocol::notification_event(
                "session.assistant-stream",
                &serde_json::json!({"sessionId": "s1", "frame": {"type": "bogus"}}),
            )
            .is_none()
        );
    }
}
