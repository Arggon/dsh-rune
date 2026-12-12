//! Shared settings helpers.

use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, FONT_UI, FONT_UI_MED, RADIUS_MD, Theme};

pub(crate) fn detail_row(t: &Theme, label: &str, value: &str, mono: bool) -> El {
    row()
        .key(format!("detail-row-{label}"))
        .w_full()
        .gap(12.0)
        .child(text(label).font(FONT_SMALL).color(t.text_faint).w(84.0))
        .child(
            text(value.to_string())
                .font(if mono { FONT_CODE } else { FONT_UI })
                .color(t.text_secondary)
                .grow(1.0)
                .min_w(0.0)
                .wrap(),
        )
}

/// Labeled input field: caption label (with an optional inline hint) over a
/// bordered code-background row holding `input`.
pub(crate) fn field(t: &Theme, label: &str, hint: Option<&str>, input: El) -> El {
    let mut head = row()
        .w_full()
        .gap(6.0)
        .child(text(label.to_string()).font(FONT_UI_MED).color(t.text));
    if let Some(hint) = hint {
        head = head.child(
            text(hint.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    col().w_full().gap(4.0).child(head).child(
        row()
            .w_full()
            .padding(8.0)
            .radius(RADIUS_MD)
            .fill(t.code_bg)
            .border(1.0, t.hairline_weak)
            .child(input),
    )
}

/// Back navigation row: left arrow + "Back" label, keyed and pressable.
pub(crate) fn back_row(
    t: &Theme,
    key: &'static str,
    label: &str,
    action: impl Fn(&mut App) + 'static,
) -> El {
    row().w_full().child(
        el().key(key)
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center()
            .radius(6.0)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(label.to_string())
            .focusable(true)
            .press_on_return()
            .on_press(action)
            .child(rune::icon(&icons::ARROW_LEFT, 14.0).color(t.text_faint))
            .child(
                text(label.to_string())
                    .font(FONT_UI_MED)
                    .color(t.text_secondary),
            ),
    )
}
