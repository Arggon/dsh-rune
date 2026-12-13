//! Expanded-reasoning translation chip and block (extracted for the line cap).

use rune::{Cursor, El, col, row, text};

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_THOUGHT, Theme};

pub(crate) fn cot_chip(
    app: &App,
    t: &Theme,
    turn_index: u32,
    running: bool,
    reasoning: &str,
) -> El {
    use crate::app::cot_translation::{CotKey, CotState};
    let sid = app.session.id.clone();
    let idx = turn_index;
    let shown = app
        .cot
        .shown
        .contains(&App::cot_view_key(&sid, idx, reasoning));
    let failed = app.cot.cache.get(&CotKey::new(&sid, idx, reasoning)) == Some(&CotState::Failed);
    let label = if failed {
        crate::t!("timeline.cot_failed")
    } else if shown {
        crate::t!("timeline.cot_original")
    } else {
        crate::t!("timeline.cot_translate")
    };
    let text_owned = reasoning.to_string();
    rune::el()
        .h(22.0)
        .px(7.0)
        .center()
        .radius(4.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            if failed {
                app.retry_cot_translation(&sid, idx, &text_owned, running, tx);
            } else {
                app.toggle_cot_translation(&sid, idx, &text_owned, running, tx);
            }
        })
        .child(text(label).font(FONT_CAPTION).color(t.text_faint))
}

pub(crate) fn cot_thought_block(
    app: &App,
    t: &Theme,
    turn_index: u32,
    reasoning: &str,
    running: bool,
) -> El {
    use crate::app::cot_translation::{CotKey, CotState};
    let mut block = col().w_full().gap(4.0).child(
        text(reasoning.to_string())
            .font(FONT_THOUGHT)
            .color(t.text_tertiary)
            .wrap()
            .pl(22.0)
            .border_sides([0.0, 0.0, 0.0, 2.0], t.hairline),
    );
    let sid = &app.session.id;
    if !app
        .cot
        .shown
        .contains(&App::cot_view_key(sid, turn_index, reasoning))
    {
        return block.child(
            row()
                .w_full()
                .justify_end()
                .child(cot_chip(app, t, turn_index, running, reasoning)),
        );
    }
    let key = CotKey::new(sid, turn_index, reasoning);
    match app.cot.cache.get(&key) {
        Some(CotState::Ready(translated)) => {
            block = block.child(
                row()
                    .w_full()
                    .justify_end()
                    .child(cot_chip(app, t, turn_index, running, reasoning)),
            );
            block.child(
                text(translated.clone())
                    .font(FONT_THOUGHT)
                    .color(t.text)
                    .wrap()
                    .pl(22.0)
                    .border_sides([0.0, 0.0, 0.0, 2.0], t.accent),
            )
        }
        Some(CotState::Failed) => block
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .child(cot_chip(app, t, turn_index, running, reasoning)),
            )
            .child(
                text(crate::t!("timeline.cot_failed"))
                    .font(FONT_CAPTION)
                    .color(t.danger)
                    .pl(22.0),
            ),
        _ => block
            .child(
                row()
                    .w_full()
                    .justify_end()
                    .child(cot_chip(app, t, turn_index, running, reasoning)),
            )
            .child(
                text(crate::t!("timeline.cot_translating"))
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .pl(22.0),
            ),
    }
}
