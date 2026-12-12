//! Per-reply feedback chips (extracted from timeline.rs for the line cap).

use rune::{Cursor, El, row, text};

use crate::app::App;
use crate::theme::{FONT_CAPTION, Theme};

pub(crate) fn feedback_button(
    app: &App,
    t: &Theme,
    key: &str,
    message_id: &str,
    rating: &str,
) -> El {
    let active = app
        .feedback
        .get(message_id)
        .is_some_and(|item| item.rating == rating);
    let label = if rating == "positive" {
        crate::t!("timeline.helpful")
    } else {
        crate::t!("timeline.not_helpful")
    };
    let id = message_id.to_string();
    let rating = rating.to_string();
    rune::el()
        .key(format!("{key}-feedback-{rating}"))
        .h(22.0)
        .px(7.0)
        .center()
        .radius(4.0)
        .fill(if active { t.selected } else { t.hover })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.rate_message(&id, &rating, tx);
        })
        .child(
            text(label)
                .font(FONT_CAPTION)
                .color(if active { t.text } else { t.text_faint }),
        )
}

pub(crate) fn feedback_row(app: &App, t: &Theme, key: &str, message_id: &str, copy: String) -> El {
    row()
        .w_full()
        .justify_end()
        .gap(4.0)
        .child(feedback_button(app, t, key, message_id, "positive"))
        .child(feedback_button(app, t, key, message_id, "negative"))
        .child(
            rune::el()
                .key(format!("{key}-copy"))
                .h(22.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("timeline.copy_reply_label"))
                .focusable(true)
                .press_on_return()
                .on_press(move |app: &mut App, tx: &mut rune::Tx| {
                    tx.copy(copy.clone());
                    app.notify(crate::t!("timeline.copied_reply"), tx);
                })
                .child(
                    text(crate::t!("inspector.terminal.copy"))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        )
}
