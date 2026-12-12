//! Right inspector: workspace files, environment, and terminal.

pub mod environment;
pub mod files;
pub mod shared;
pub mod sidechat;
pub mod terminal;

use crate::app::{App, InspectorTab};
use crate::theme::{FONT_CAPTION, FONT_UI, FONT_UI_MED, Theme};
use rune::{Cursor, El, col, el, row, text};
use rune_theme_opencode::icons;

use self::environment::environment;
use self::files::files;
use self::terminal::terminal;

/// The inspector column inside the session card.
pub fn view(app: &App, t: &Theme) -> El {
    let mut header = row()
        .w_full()
        .h(44.0)
        .px(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
        .child(
            text(crate::t!("inspector.title"))
                .font(FONT_UI_MED)
                .color(t.text)
                .grow(1.0),
        );
    if app.inspector_busy {
        header = header.child(
            text(crate::t!("inspector.reading"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    header = header.child(
        rune::el()
            .key("inspector-close")
            .size(24.0, 24.0)
            .center()
            .radius(5.0)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("inspector.close_label"))
            .focusable(true)
            .press_on_return()
            .on_press(|app: &mut App, tx: &mut rune::Tx| {
                app.inspector_open = false;
                tx.focus("inspector-toggle", true);
            })
            .child(rune::icon(&icons::CLOSE, 13.0).color(t.text_faint)),
    );
    let body = tab_body(app, t, app.inspector_tab);
    col()
        .key("inspector")
        .w(app.inspector_width)
        .h_full()
        .min_h(0.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.hairline_weak)
        .child(header)
        .child(tabs(app, t))
        .child(body)
}

fn tabs(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .focus_group()
        .w_full()
        .h(32.0)
        .px(6.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [
        InspectorTab::Files,
        InspectorTab::Environment,
        InspectorTab::Terminal,
    ] {
        if tab == InspectorTab::Environment && !app.developer_tools_enabled() {
            continue;
        }
        let selected = app.inspector_tab == tab;
        bar = bar.child(
            el().key(format!("inspector-tab-{}", tab.stable_name()))
                .h(24.0)
                .px(7.0)
                .center()
                .radius(4.0)
                .fill(if selected {
                    t.selected
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("tab")
                .label(tab.label())
                .focusable(true)
                .focus_selected(selected)
                .press_on_return()
                .on_press(move |app: &mut App| app.set_inspector_tab(tab))
                .child(
                    text(tab.label())
                        .font(if selected { FONT_UI_MED } else { FONT_UI })
                        .color(if selected { t.text } else { t.text_tertiary }),
                ),
        );
    }
    bar
}

/// One inspector kind's body, for dock panes rendering a tab.
///
/// When the current session has side conversations, the section
/// listing them is appended under the body (hidden entirely when
/// there are none, mirroring the Web session-panel section).
pub(crate) fn tab_body(app: &App, t: &Theme, kind: InspectorTab) -> El {
    let body = match kind {
        InspectorTab::Files => files(app, t),
        InspectorTab::Environment => environment(app, t),
        InspectorTab::Terminal => terminal(app, t),
    };
    if app.sidechat_children().is_empty() {
        return body;
    }
    col()
        .key("inspector-body-with-sidechat")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(body.grow(1.0).min_h(0.0))
        .child(sidechat::section(app, t))
}
