//! Provisional (live, uncommitted) assistant rendering.
//!
//! Provisional text renders as plain text, not through the committed
//! markdown path: that helper reparses the whole prose on every redraw, so
//! its cost grows quadratically over a long reply, and partial markdown
//! (unclosed fences or tables) flickers before settlement replaces it. The
//! durable settlement re-renders through markdown.

use rune::{El, col, text};

use crate::model::provisional::LiveAttempt;
use crate::theme::{FONT_BODY, FONT_THOUGHT, Theme};

/// Render one live attempt inside its running turn, or `None` when it holds
/// no non-whitespace text or reasoning yet.
///
/// Buffers render in committed-assistant shape: reasoning first as plain
/// thought text, then prose. Tool-call argument buffers never render here.
/// The block carries no copy, feedback, or action controls, because a
/// provisional block has no durable message id.
pub fn provisional_row(t: &Theme, live: &LiveAttempt) -> Option<El> {
    if !live.has_visible_content() {
        return None;
    }
    let mut block = col()
        .key(format!("provisional-{}", live.attempt_id))
        .w_full()
        .gap(10.0);
    let reasoning = live.reasoning();
    if !reasoning.trim().is_empty() {
        block = block.child(
            text(reasoning)
                .font(FONT_THOUGHT)
                .color(t.text_tertiary)
                .wrap()
                .pl(22.0)
                .border_sides([0.0, 0.0, 0.0, 2.0], t.hairline),
        );
    }
    let prose = live.text();
    if !prose.trim().is_empty() {
        block = block.child(
            col()
                .w_full()
                .opacity(0.8)
                .child(text(prose).font(FONT_BODY).color(t.text).wrap()),
        );
    }
    Some(block)
}
