use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, Theme};
use rune::{El, ScrollSpec, col, el, row, text};

pub(super) fn list_section(t: &Theme, title: &str, count: usize, rows: Vec<El>) -> El {
    let mut column = col()
        .w_full()
        .padding(10.0)
        .gap(5.0)
        .radius(crate::theme::RADIUS_MD)
        .border(crate::theme::HAIRLINE, t.hairline)
        .child(
            row()
                .w_full()
                .child(section(t, title))
                .child(el().grow(1.0))
                .child(
                    text(count.to_string())
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                ),
        );
    if rows.is_empty() {
        column = column.child(
            text(crate::t!("inspector.shared.none"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    for row_el in rows {
        column = column.child(row_el);
    }
    column
}

pub(super) fn section(t: &Theme, label: &str) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
}

pub(super) fn detail(t: &Theme, label: &str, value: &str) -> El {
    row()
        .w_full()
        .gap(8.0)
        .child(
            text(label.to_string())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .w(64.0),
        )
        .child(
            text(value.to_string())
                .font(FONT_CODE)
                .color(t.text_secondary)
                .single_line()
                .truncate()
                .grow(1.0),
        )
}

pub(super) fn empty_hint(t: &Theme, message: &str) -> El {
    col().w_full().pt(24.0).center().child(
        text(message.to_string())
            .font(FONT_SMALL)
            .color(t.text_faint)
            .align(rune::Align::Center),
    )
}

pub(super) fn scroll_body(t: &Theme, child: El) -> El {
    let _ = t;
    col()
        .key("inspector-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(child)
}

pub(super) fn ms_label(start: u64, end: u64) -> String {
    crate::ui::activity::ms_label(end.saturating_sub(start))
}

pub(crate) fn clock(ms: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        (ms / 3_600_000) % 24,
        (ms / 60_000) % 60,
        (ms / 1_000) % 60
    )
}
