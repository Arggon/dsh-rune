//! Provisional (live, uncommitted) assistant rendering.
//!
//! Provisional text renders as plain text outside the committed markdown
//! path; settlement replaces it. Reasoning mirrors the committed thought
//! disclosure: a collapsed header until expanded, then the original with
//! the translation chip and completed-fragment translations below it
//! while the tail stays original (Web `ReasoningTranslation` running
//! semantics). No copy, feedback, or action controls besides the chip.

use rune::{Cursor, El, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::model::provisional::LiveAttempt;
use crate::theme::{FONT_SMALL, FONT_UI, Theme};
use crate::ui::timeline::cot_thought_block;

/// Render one live attempt inside its running turn, or `None` when it holds
/// no non-whitespace text or reasoning yet.
///
/// Buffers render in committed-assistant shape: reasoning first behind the
/// thought disclosure, then prose. Tool-call argument buffers never render
/// here. The block carries no copy or feedback controls.
pub fn provisional_row(app: &App, t: &Theme, live: &LiveAttempt) -> Option<El> {
    if !live.has_visible_content() {
        return None;
    }
    let mut block = col()
        .key(format!("provisional-{}", live.attempt_id))
        .w_full()
        .gap(10.0);
    let reasoning = live.reasoning();
    if !reasoning.trim().is_empty() {
        let toggle = format!("{}-thought", live.turn);
        let open = provisional_thought_open(app, &toggle);
        block = block.child(provisional_thought_header(t, &toggle, open));
        if open {
            block = block.child(cot_thought_block(app, t, live.turn, &reasoning, true));
        }
    }
    let prose = live.text();
    if !prose.trim().is_empty() {
        block = block.child(
            col()
                .w_full()
                .opacity(0.8)
                .child(text(prose).font(t.text_font).color(t.text).wrap()),
        );
    }
    Some(block)
}

/// Whether live reasoning starts expanded: verbose transcript view, or the
/// reader already opened this turn's thought disclosure.
fn provisional_thought_open(app: &App, toggle: &str) -> bool {
    app.transcript_view() == "verbose" || app.expanded.contains(toggle)
}

/// Collapsed thought header for live reasoning, mirroring committed
/// `thought_row`: same expanded key (`{turn}-thought`), press toggles it.
fn provisional_thought_header(t: &Theme, toggle: &str, open: bool) -> El {
    let toggle_owned = toggle.to_string();
    let label = crate::t!("timeline.thought").to_string();
    row()
        .key("provisional-thought-row")
        .h(24.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(if open {
            crate::t!("timeline.hide_reasoning")
        } else {
            crate::t!("timeline.show_reasoning")
        })
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.toggle(toggle_owned.clone());
            tx.instant();
        })
        .child(rune::icon(&icons::BRAIN, 14.0).color(t.text_faint))
        .child(text(label).font(FONT_UI).color(t.text_tertiary))
        .child(
            rune::icon(
                if open {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                12.0,
            )
            .color(t.text_faint),
        )
        .child(
            text(crate::t!("timeline.working"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::provisional::{
        AssistantChunk, AssistantStreamFrame, ProvisionalAttempt, apply_frame,
    };

    fn live_with(reasoning: &str, prose: &str) -> ProvisionalAttempt {
        let mut state = ProvisionalAttempt::None;
        apply_frame(
            &mut state,
            &AssistantStreamFrame::Start {
                attempt_id: "a1".into(),
                revision: 0,
                started_after_seq: -1,
                turn: 3,
                step: 0,
            },
        );
        let mut idx = 0;
        let mut push = |chunk: AssistantChunk| {
            idx += 1;
            apply_frame(
                &mut state,
                &AssistantStreamFrame::Chunk {
                    attempt_id: "a1".into(),
                    revision: idx,
                    index: idx - 1,
                    chunk,
                },
            );
        };
        if !reasoning.is_empty() {
            push(AssistantChunk::BlockStart {
                block_index: 0,
                block_type: "reasoning".into(),
            });
            push(AssistantChunk::ReasoningDelta {
                block_index: 0,
                text: reasoning.into(),
            });
        }
        if !prose.is_empty() {
            push(AssistantChunk::BlockStart {
                block_index: 1,
                block_type: "text".into(),
            });
            push(AssistantChunk::TextDelta {
                block_index: 1,
                text: prose.into(),
            });
        }
        state
    }

    #[test]
    fn thought_open_follows_expanded_key_and_verbose() {
        let mut app = App::default();
        assert!(!provisional_thought_open(&app, "3-thought"));
        app.expanded.insert("3-thought".into());
        assert!(provisional_thought_open(&app, "3-thought"));
        assert!(!provisional_thought_open(&app, "4-thought"), "per-turn key");
    }

    #[test]
    fn row_renders_shapes_without_chip_state() {
        let theme = Theme::new(true);
        let app = App::default();
        // Collapsed: header + prose row only (no translation block yet).
        let state = live_with("thinking\n\nmore", "answer so far");
        assert!(provisional_row(&app, &theme, state.live().expect("live")).is_some());
        // Expanded: original + chip block below the header.
        let mut app = App::default();
        app.expanded.insert("3-thought".into());
        assert!(provisional_row(&app, &theme, state.live().expect("live")).is_some());
        // Reasoning-only and prose-only both render; empty renders none.
        let only = live_with("just thinking", "");
        assert!(provisional_row(&app, &theme, only.live().unwrap()).is_some());
        let prose = live_with("", "just prose");
        assert!(provisional_row(&app, &theme, prose.live().unwrap()).is_some());
        let empty = live_with("", "");
        assert!(provisional_row(&app, &theme, empty.live().unwrap()).is_none());
    }
}
