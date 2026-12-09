use super::*;
use crate::model::events::apply_event;
use crate::model::session::Session;
use serde_json::json;

fn start(attempt_id: &str, revision: u64) -> AssistantStreamFrame {
    AssistantStreamFrame::Start {
        attempt_id: attempt_id.to_string(),
        revision,
        started_after_seq: -1,
        turn: 1,
        step: 1,
    }
}

fn chunk(
    attempt_id: &str,
    revision: u64,
    index: u64,
    chunk: AssistantChunk,
) -> AssistantStreamFrame {
    AssistantStreamFrame::Chunk {
        attempt_id: attempt_id.to_string(),
        revision,
        index,
        chunk,
    }
}

fn text_delta(attempt_id: &str, revision: u64, index: u64, text: &str) -> AssistantStreamFrame {
    chunk(
        attempt_id,
        revision,
        index,
        AssistantChunk::TextDelta {
            block_index: 0,
            text: text.to_string(),
        },
    )
}

fn session_with_turn() -> Session {
    let mut session = Session::new("s", "/work");
    apply_event(
        &mut session,
        &json!({"type": "turn/start", "seq": 1, "time": 1000, "data": {"turn": 1}}),
    );
    session
}

fn frames(session: &mut Session, frames: &[AssistantStreamFrame]) -> Vec<bool> {
    frames
        .iter()
        .map(|frame| apply_frame(&mut session.provisional, frame))
        .collect()
}

fn commit_assistant(session: &mut Session, text: &str, interrupted: bool) {
    let mut data = json!({
        "turn": 1, "step": 1,
        "message": {"role": "assistant", "content": [{"type": "text", "text": text}]},
        "usage": {"inputTokens": 3, "outputTokens": 2}
    });
    if interrupted {
        data["interrupted"] = json!(true);
    }
    apply_event(
        session,
        &json!({"type": "assistant/message", "seq": 9, "time": 2000, "data": data}),
    );
}

fn assistant_texts(session: &Session) -> Vec<String> {
    session.turns[0]
        .items
        .iter()
        .filter_map(|item| match item {
            crate::model::session::Item::Assistant { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn provisional_appears_from_start_and_text_chunks_committed_items_unchanged() {
    let mut session = session_with_turn();
    let changed = frames(
        &mut session,
        &[
            start("s:1", 1),
            chunk(
                "s:1",
                2,
                0,
                AssistantChunk::ReasoningDelta {
                    block_index: 1,
                    text: "thinking".to_string(),
                },
            ),
            text_delta("s:1", 3, 1, "Hello "),
            chunk(
                "s:1",
                4,
                2,
                AssistantChunk::BlockEnd {
                    block_index: 1,
                    block_type: Some("reasoning".to_string()),
                },
            ),
            text_delta("s:1", 5, 3, "world"),
        ],
    );
    assert_eq!(changed, [true, true, true, true, true]);
    let live = session.provisional.live().expect("live attempt");
    assert_eq!(live.text(), "Hello world");
    assert_eq!(live.reasoning(), "thinking");
    assert!(live.has_visible_content());
    assert!(session.turns[0].items.is_empty());
}

#[test]
fn settlement_replaces_provisional_exactly_once() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "Hel")],
    );
    commit_assistant(&mut session, "Hello", false);
    assert_eq!(assistant_texts(&session), ["Hello"]);
    assert!(matches!(
        &session.provisional,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Settled,
            ..
        }
    ));
    apply_frame(&mut session.provisional, &text_delta("s:1", 3, 1, "lo"));
    assert_eq!(assistant_texts(&session), ["Hello"]);
}

#[test]
fn duplicate_frames_do_not_duplicate_text() {
    let mut state = ProvisionalAttempt::None;
    assert!(apply_frame(&mut state, &start("s:1", 1)));
    assert!(apply_frame(&mut state, &text_delta("s:1", 2, 0, "ab")));
    assert!(!apply_frame(&mut state, &start("s:1", 1)));
    assert!(!apply_frame(&mut state, &text_delta("s:1", 2, 0, "ZZ")));
    assert!(apply_frame(&mut state, &text_delta("s:1", 3, 1, "c")));
    assert_eq!(state.live().expect("live").text(), "abc");
}

#[test]
fn late_frames_after_settle_do_not_resurrect_or_corrupt_committed_text() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "draft")],
    );
    commit_assistant(&mut session, "final", false);
    assert!(!apply_frame(&mut session.provisional, &start("s:1", 1)));
    assert!(!apply_frame(
        &mut session.provisional,
        &text_delta("s:1", 2, 0, "draft")
    ));
    assert!(!apply_frame(
        &mut session.provisional,
        &AssistantStreamFrame::End {
            attempt_id: "s:1".to_string(),
            revision: 3,
            index: 1,
            outcome: AssistantStreamOutcome::Committed {
                event_type: "assistant/message".to_string(),
                seq: 9,
            },
        }
    ));
    assert_eq!(assistant_texts(&session), ["final"]);
    assert!(session.provisional.live().is_none());
}

#[test]
fn settlement_with_no_prior_frames_behaves_as_today() {
    let mut session = session_with_turn();
    commit_assistant(&mut session, "only durable", false);
    assert_eq!(assistant_texts(&session), ["only durable"]);
    assert_eq!(session.provisional, ProvisionalAttempt::None);
}

#[test]
fn gap_clears_provisional_settlement_still_renders_full_text() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "partial")],
    );
    assert!(apply_frame(
        &mut session.provisional,
        &text_delta("s:1", 3, 2, "skipped")
    ));
    assert!(matches!(
        &session.provisional,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Gap,
            ..
        }
    ));
    assert!(!apply_frame(
        &mut session.provisional,
        &text_delta("s:1", 4, 3, "more")
    ));
    commit_assistant(&mut session, "the full committed text", false);
    assert_eq!(assistant_texts(&session), ["the full committed text"]);
    assert!(matches!(
        &session.provisional,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Settled,
            ..
        }
    ));
}

#[test]
fn revision_gap_on_the_live_attempt_suppresses_it() {
    let mut state = ProvisionalAttempt::None;
    apply_frame(&mut state, &start("s:1", 1));
    assert!(apply_frame(&mut state, &text_delta("s:1", 3, 0, "lost")));
    assert!(matches!(
        state,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Gap,
            ..
        }
    ));
}

#[test]
fn abandoned_end_clears_provisional_and_renders_nothing() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "draft")],
    );
    assert!(apply_frame(
        &mut session.provisional,
        &AssistantStreamFrame::End {
            attempt_id: "s:1".to_string(),
            revision: 3,
            index: 1,
            outcome: AssistantStreamOutcome::Abandoned,
        }
    ));
    assert!(session.turns[0].items.is_empty());
    assert!(matches!(
        &session.provisional,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Abandoned,
            ..
        }
    ));
    assert!(!apply_frame(
        &mut session.provisional,
        &text_delta("s:1", 4, 1, "late")
    ));
}

#[test]
fn committed_end_for_a_still_live_attempt_clears_without_creating_an_item() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "draft")],
    );
    assert!(apply_frame(
        &mut session.provisional,
        &AssistantStreamFrame::End {
            attempt_id: "s:1".to_string(),
            revision: 3,
            index: 1,
            outcome: AssistantStreamOutcome::Committed {
                event_type: "assistant/message".to_string(),
                seq: 9,
            },
        }
    ));
    assert!(session.turns[0].items.is_empty());
    assert!(session.provisional.live().is_none());
}

#[test]
fn interrupt_settlement_clears_provisional() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "part")],
    );
    commit_assistant(&mut session, "part", true);
    assert_eq!(assistant_texts(&session), ["part"]);
    assert!(matches!(
        &session.turns[0].items[0],
        crate::model::session::Item::Assistant {
            interrupted: true,
            ..
        }
    ));
    assert!(session.provisional.live().is_none());
}

#[test]
fn attempt_settlement_clears_provisional_and_keeps_attempt_notice() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "draft")],
    );
    apply_event(
        &mut session,
        &json!({"type": "assistant/attempt", "seq": 9, "time": 2000,
                "data": {"turn": 1, "step": 1, "stream": []}}),
    );
    assert!(matches!(
        &session.turns[0].items[0],
        crate::model::session::Item::Attempt { .. }
    ));
    assert!(matches!(
        &session.provisional,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Settled,
            ..
        }
    ));
}

#[test]
fn turn_end_clears_the_matching_live_attempt() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "draft")],
    );
    apply_event(
        &mut session,
        &json!({"type": "turn/end", "seq": 9, "time": 2000,
                "data": {"turn": 1, "reason": {"kind": "completed"}}}),
    );
    assert!(session.provisional.live().is_none());
}

#[test]
fn tool_call_deltas_never_become_prose_and_reasoning_stays_separate() {
    let mut state = ProvisionalAttempt::None;
    apply_frame(&mut state, &start("s:1", 1));
    apply_frame(
        &mut state,
        &chunk(
            "s:1",
            2,
            0,
            AssistantChunk::ReasoningDelta {
                block_index: 0,
                text: "pondering".to_string(),
            },
        ),
    );
    apply_frame(
        &mut state,
        &chunk(
            "s:1",
            3,
            1,
            AssistantChunk::TextDelta {
                block_index: 1,
                text: "answer".to_string(),
            },
        ),
    );
    apply_frame(
        &mut state,
        &chunk(
            "s:1",
            4,
            2,
            AssistantChunk::ToolCallDelta {
                block_index: 2,
                arguments_delta: "{\"path\":\"a.rs\"}".to_string(),
            },
        ),
    );
    let live = state.live().expect("live");
    assert_eq!(live.text(), "answer");
    assert_eq!(live.reasoning(), "pondering");
    assert!(matches!(
        live.blocks.get(&2),
        Some(ProvisionalBlock::ToolArguments(args)) if args == "{\"path\":\"a.rs\"}"
    ));
}

#[test]
fn unknown_and_usage_chunks_advance_counters_without_rendering() {
    let mut state = ProvisionalAttempt::None;
    apply_frame(&mut state, &start("s:1", 1));
    apply_frame(&mut state, &chunk("s:1", 2, 0, AssistantChunk::Unknown));
    apply_frame(&mut state, &chunk("s:1", 3, 1, AssistantChunk::Usage));
    apply_frame(&mut state, &chunk("s:1", 4, 2, AssistantChunk::Finish));
    assert!(apply_frame(&mut state, &text_delta("s:1", 5, 3, "hi")));
    let live = state.live().expect("live");
    assert_eq!(live.next_index, 4);
    assert_eq!(live.text(), "hi");
}

#[test]
fn chunks_for_another_attempt_do_not_disturb_the_live_attempt() {
    let mut state = ProvisionalAttempt::None;
    apply_frame(&mut state, &start("s:1", 1));
    apply_frame(&mut state, &text_delta("s:1", 2, 0, "mine"));
    assert!(!apply_frame(&mut state, &text_delta("s:2", 3, 0, "other")));
    assert!(!apply_frame(
        &mut state,
        &AssistantStreamFrame::End {
            attempt_id: "s:2".to_string(),
            revision: 4,
            index: 1,
            outcome: AssistantStreamOutcome::Abandoned,
        }
    ));
    let live = state.live().expect("live");
    assert_eq!(live.attempt_id, "s:1");
    assert_eq!(live.text(), "mine");
    assert_eq!(live.next_index, 1);
    assert!(apply_frame(&mut state, &start("s:2", 5)));
    let live = state.live().expect("replacement live");
    assert_eq!(live.attempt_id, "s:2");
    assert_eq!(live.text(), "");
}

#[test]
fn disconnect_clear_drops_the_live_attempt() {
    let mut session = session_with_turn();
    frames(
        &mut session,
        &[start("s:1", 1), text_delta("s:1", 2, 0, "draft")],
    );
    session.provisional.clear();
    assert_eq!(session.provisional, ProvisionalAttempt::None);
    assert!(session.turns[0].items.is_empty());
}

#[test]
fn flood_of_chunk_frames_stays_bounded_and_settlement_keeps_full_text() {
    let mut session = session_with_turn();
    assert!(apply_frame(&mut session.provisional, &start("s:1", 1)));
    let delta = "x".repeat(256);
    let started = std::time::Instant::now();
    let mut max_retained = 0usize;
    for index in 0..10_000u64 {
        apply_frame(
            &mut session.provisional,
            &chunk(
                "s:1",
                index + 2,
                index,
                AssistantChunk::TextDelta {
                    block_index: 0,
                    text: delta.clone(),
                },
            ),
        );
        if let Some(live) = session.provisional.live() {
            assert!(live.retained_bytes <= MAX_PROVISIONAL_BYTES);
            max_retained = max_retained.max(live.retained_bytes);
        }
    }
    let elapsed = started.elapsed();
    eprintln!(
        "provisional flood: frames=10000 max_retained_bytes={max_retained} cap={MAX_PROVISIONAL_BYTES} elapsed_ms={:.3}",
        elapsed.as_secs_f64() * 1000.0
    );
    assert!(max_retained > 0);
    assert!(matches!(
        &session.provisional,
        ProvisionalAttempt::Suppressed {
            reason: SuppressionReason::Overflow,
            ..
        }
    ));
    assert!(session.turns[0].items.is_empty());
    assert!(!apply_frame(&mut session.provisional, &start("s:1", 1)));
    commit_assistant(&mut session, "full committed text", false);
    assert_eq!(assistant_texts(&session), ["full committed text"]);
    assert!(!apply_frame(
        &mut session.provisional,
        &text_delta("s:1", 2, 0, "late")
    ));
    assert_eq!(assistant_texts(&session), ["full committed text"]);
}
