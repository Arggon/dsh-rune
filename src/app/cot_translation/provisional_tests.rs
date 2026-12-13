use super::super::cot_translation::tests::{SentFrames, app_with_recorder, limits_fixture, translate_frames};
use super::*;

fn seed_live_attempt(app: &mut App, turn: u32, reasoning: &str) {
    use crate::model::provisional::{AssistantChunk, AssistantStreamFrame, apply_frame};
    apply_frame(
        &mut app.session.provisional,
        &AssistantStreamFrame::Start {
            attempt_id: "live-1".into(),
            revision: 0,
            started_after_seq: -1,
            turn,
            step: 0,
        },
    );
    apply_frame(
        &mut app.session.provisional,
        &AssistantStreamFrame::Chunk {
            attempt_id: "live-1".into(),
            revision: 1,
            index: 0,
            chunk: AssistantChunk::BlockStart {
                block_index: 0,
                block_type: "reasoning".into(),
            },
        },
    );
    apply_frame(
        &mut app.session.provisional,
        &AssistantStreamFrame::Chunk {
            attempt_id: "live-1".into(),
            revision: 2,
            index: 1,
            chunk: AssistantChunk::ReasoningDelta {
                block_index: 0,
                text: reasoning.into(),
            },
        },
    );
}

fn grow_live_attempt(app: &mut App, appended: &str) {
    use crate::model::provisional::{AssistantChunk, AssistantStreamFrame, apply_frame};
    let live = app.session.provisional.live().expect("live attempt");
    let next = live.next_index;
    let revision = live.last_revision + 1;
    apply_frame(
        &mut app.session.provisional,
        &AssistantStreamFrame::Chunk {
            attempt_id: "live-1".into(),
            revision,
            index: next,
            chunk: AssistantChunk::ReasoningDelta {
                block_index: 0,
                text: appended.into(),
            },
        },
    );
}

fn provisional_app() -> (App, SentFrames) {
    let (mut app, sent) = app_with_recorder();
    app.session.id = "s1".into();
    app.cot.limits = parse_cot_limits(&limits_fixture()).expect("limits");
    app.session.turns = vec![crate::model::Turn {
        index: 1,
        status: crate::model::TurnStatus::Running,
        items: vec![],
        ..Default::default()
    }];
    (app, sent)
}

#[test]
fn toggle_on_running_provisional_dispatches_completed_only() {
    let (mut app, sent) = provisional_app();
    let mut tx = Tx::default();
    seed_live_attempt(&mut app, 1, "done\n\ntail growing");
    // Chip press on the live block: running=true, tail never sent (Web
    // TranslationBody running spec: unfinished tail dispatches nothing,
    // completed "First" dispatches, tail stays original).
    app.toggle_cot_translation("s1", 1, "done\n\ntail growing", true, &mut tx);
    let key = CotKey::new("s1", 1, "done\n\ntail growing");
    assert!(
        app.cot
            .shown
            .contains(&App::cot_view_key("s1", 1, "done\n\ntail growing"))
    );
    assert_eq!(translate_frames(&sent).len(), 1);
    assert_eq!(translate_frames(&sent)[0].1, "done");
    let id = *app.cot.latest.get(&key).expect("latest");
    app.fold_cot_translation_response(id, Ok(serde_json::json!("完")), &mut tx)
        .expect("handled");
    assert_eq!(translate_frames(&sent).len(), 1, "running tail never sent");
    assert_eq!(
        app.cot.cache.get(&key),
        Some(&CotState::Ready("完\n\ntail growing".to_string()))
    );
}

#[test]
fn sync_adopts_provisional_growth_dispatching_only_new_completed() {
    let (mut app, sent) = provisional_app();
    let mut tx = Tx::default();
    seed_live_attempt(&mut app, 1, "one\n\ntwo growing");
    app.toggle_cot_translation("s1", 1, "one\n\ntwo growing", true, &mut tx);
    let id = *app
        .cot
        .latest
        .get(&CotKey::new("s1", 1, "one\n\ntwo growing"))
        .expect("latest");
    app.fold_cot_translation_response(id, Ok(serde_json::json!("1")), &mut tx)
        .expect("handled");
    // Unchanged provisional text: sweep is a no-op (no dispatch storm).
    assert!(!app.sync_cot_live_blocks(&mut tx));
    assert_eq!(translate_frames(&sent).len(), 1);
    // Growth through the provisional buffer (no committed item yet):
    // only the newly completed middle fragment dispatches; the new tail
    // stays incomplete/original.
    grow_live_attempt(&mut app, "\n\nthree");
    assert!(app.sync_cot_live_blocks(&mut tx));
    let adopted = CotKey::new("s1", 1, "one\n\ntwo growing\n\nthree");
    assert_eq!(translate_frames(&sent).len(), 2);
    assert_eq!(translate_frames(&sent)[1].1, "two growing");
    assert!(
        app.cot.blocks[&adopted].running,
        "still running while provisional"
    );
    assert_eq!(
        app.cot.cache.get(&adopted),
        Some(&CotState::Ready("1\n\ntwo growing\n\nthree".to_string()))
    );
    // Repeated sweep with unchanged provisional text stays quiet.
    assert!(!app.sync_cot_live_blocks(&mut tx));
    assert_eq!(translate_frames(&sent).len(), 2);
}

#[test]
fn settle_completes_provisional_tail_exactly_once() {
    let (mut app, sent) = provisional_app();
    let mut tx = Tx::default();
    seed_live_attempt(&mut app, 1, "one\n\ntwo growing\n\nthree");
    app.toggle_cot_translation("s1", 1, "one\n\ntwo growing\n\nthree", true, &mut tx);
    let fold_next = |app: &mut App, tx: &mut Tx, out: &str| {
        let id = *app.cot.latest.values().next().expect("latest");
        app.fold_cot_translation_response(id, Ok(serde_json::json!(out)), tx)
            .expect("handled");
    };
    fold_next(&mut app, &mut tx, "1");
    fold_next(&mut app, &mut tx, "2");
    assert_eq!(translate_frames(&sent).len(), 2, "provisional tail held");
    // Settle: committed item appears, provisional tombstoned, turn closed.
    app.session.provisional.settle_turn(1);
    app.session.turns[0].items = vec![crate::model::Item::Assistant {
        id: "m1".into(),
        text: "answer".into(),
        reasoning: Some("one\n\ntwo growing\n\nthree".into()),
        interrupted: false,
        at_ms: 0,
    }];
    app.session.turns[0].status = crate::model::TurnStatus::Completed;
    assert!(app.sync_cot_live_blocks(&mut tx), "settle adopts");
    let adopted = CotKey::new("s1", 1, "one\n\ntwo growing\n\nthree");
    assert!(!app.cot.blocks[&adopted].running, "settled");
    assert_eq!(translate_frames(&sent).len(), 3);
    assert_eq!(translate_frames(&sent)[2].1, "three");
    fold_next(&mut app, &mut tx, "3");
    assert_eq!(
        app.cot.cache.get(&adopted),
        Some(&CotState::Ready("1\n\n2\n\n3".to_string()))
    );
    // Exactly once: further sweeps dispatch nothing and stay quiet.
    assert!(!app.sync_cot_live_blocks(&mut tx));
    assert!(!app.sync_cot_live_blocks(&mut tx));
    assert_eq!(translate_frames(&sent).len(), 3);
}
