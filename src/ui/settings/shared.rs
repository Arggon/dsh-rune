//! Shared settings helpers.

use crate::theme::{FONT_CODE, FONT_SMALL, FONT_UI, Theme};
use rune::{El, row, text};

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
