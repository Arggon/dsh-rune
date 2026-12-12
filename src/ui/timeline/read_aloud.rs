//! Read-aloud Listen/Stop chip in the assistant action row (extracted
//! from timeline.rs for the line cap, mirroring feedback.rs).
//!
//! The Web control shows a speaker while idle, pulsing bars while loading,
//! and a waveform while audio plays (`ReadControl.tsx`); Rune keeps one
//! chip whose label is the next action: Listen while idle, Stop while a
//! reading loads or plays. The chip renders only for a committed assistant
//! message with a durable id; an empty id (a message the host never
//! identified) cannot be planned and shows no control.

use rune::{Cursor, El, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, Theme};

/// The Listen/Stop chip for one assistant message, or an empty row when
/// the message carries no durable id to read aloud.
pub(crate) fn read_aloud_button(
    app: &App,
    t: &Theme,
    key: &str,
    session_id: &str,
    message_id: &str,
) -> El {
    if message_id.is_empty() {
        return row();
    }
    let reading = app.reading_message(message_id);
    let label = if reading {
        crate::t!("timeline.stop_reading")
    } else {
        crate::t!("timeline.read_aloud")
    };
    let session = session_id.to_string();
    let message = message_id.to_string();
    rune::el()
        .key(format!("{key}-read-aloud"))
        .h(22.0)
        .px(7.0)
        .center()
        .gap(4.0)
        .radius(4.0)
        .fill(if reading { t.selected } else { t.hover })
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App, tx: &mut rune::Tx| {
            app.toggle_read_aloud(&session, &message, tx);
        })
        .child(
            rune::icon(
                if reading {
                    &icons::STOP
                } else {
                    &icons::OUTLINE_WAVE_AUDIO
                },
                12.0,
            )
            .color(if reading { t.text } else { t.text_faint }),
        )
        .child(
            text(label)
                .font(FONT_CAPTION)
                .color(if reading { t.text } else { t.text_faint }),
        )
}
