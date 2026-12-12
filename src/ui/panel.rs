//! Shared chrome for full-page panels: header, scrolling body, actions, and empty states.

use rune::{Color, Cursor, El, ScrollSpec, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{
    FONT_CAPTION, FONT_H2, FONT_SMALL, FONT_UI, FONT_UI_MED, HEADER_H, RADIUS_LG, RADIUS_MD, Theme,
};

/// One panel page: a 48-point header over a centered, scrolling body.
pub fn page(t: &Theme, title: &str, subtitle: &str, actions: Vec<El>, body: El) -> El {
    col()
        .key("panel")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(header(t, title, subtitle, actions))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(
                    col()
                        .w_full()
                        .max_w(920.0)
                        .self_center()
                        .padding(24.0)
                        .child(body),
                ),
        )
}

/// The panel header band, for pages that own their own scrolling body.
pub fn header(t: &Theme, title: &str, subtitle: &str, actions: Vec<El>) -> El {
    let mut header = row()
        .key("panel-header")
        .w_full()
        .h(HEADER_H)
        .px(16.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak)
        .child(
            col()
                .key("panel-header-title")
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(title.to_string())
                        .font(FONT_H2)
                        .color(t.text)
                        .w_full()
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(subtitle.to_string())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .w_full()
                        .min_w(0.0)
                        .single_line()
                        .truncate(),
                ),
        );
    for action in actions {
        header = header.child(action);
    }
    header
}

/// A neutral header action.
pub fn action(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &str,
    on_press: impl Fn(&mut App) + 'static,
) -> El {
    row()
        .key(format!("panel-action-{label}"))
        .h(28.0)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(rune::icon(icon, 14.0).color(t.text_tertiary))
        .child(
            text(label.to_string())
                .font(FONT_UI)
                .color(t.text_secondary),
        )
}

/// A header action that can use the Rune transaction.
pub fn action_tx(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &str,
    on_press: impl Fn(&mut App, &mut rune::Tx) + 'static,
) -> El {
    row()
        .key(format!("panel-action-{label}"))
        .h(28.0)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(rune::icon(icon, 14.0).color(t.text_tertiary))
        .child(
            text(label.to_string())
                .font(FONT_UI)
                .color(t.text_secondary),
        )
}

/// A prominent header action.
pub fn primary_action(
    t: &Theme,
    icon: &'static rune::Icon,
    label: &str,
    on_press: impl Fn(&mut App) + 'static,
) -> El {
    row()
        .key(format!("panel-action-{label}"))
        .h(28.0)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(RADIUS_MD)
        .fill(t.accent)
        .hover(t.accent_hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .on_press(on_press)
        .child(rune::icon(icon, 14.0).color(t.on_accent))
        .child(text(label.to_string()).font(FONT_UI_MED).color(t.on_accent))
}

/// Centered empty state with an explanation and optional actions.
pub fn empty(
    t: &Theme,
    icon: &'static rune::Icon,
    title: &str,
    body: &str,
    actions: Vec<El>,
) -> El {
    let mut column = col()
        .w_full()
        .pt(64.0)
        .gap(10.0)
        .center()
        .child(rune::icon(icon, 30.0).color(t.text_faint))
        .child(text(title.to_string()).font(FONT_H2).color(t.text))
        .child(
            text(body.to_string())
                .font(FONT_SMALL)
                .color(t.text_tertiary)
                .max_w(440.0)
                .align(rune::Align::Center)
                .wrap(),
        );
    if !actions.is_empty() {
        let mut row_actions = row().pt(8.0).gap(8.0);
        for action in actions {
            row_actions = row_actions.child(action);
        }
        column = column.child(row_actions);
    }
    column
}

/// A small state pill.
pub fn badge(_t: &Theme, label: &str, color: Color) -> El {
    row()
        .h(20.0)
        .px(6.0)
        .center_y()
        .radius(4.0)
        .fill(color.alpha(0.12))
        .child(text(label.to_string()).font(FONT_CAPTION).color(color))
}

/// A row card shared by workspaces, tasks, and plugins.
pub fn card(t: &Theme) -> El {
    col()
        .w_full()
        .radius(RADIUS_LG)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .hover(t.hover)
}

/// One quiet section label above a group.
pub fn group_label(t: &Theme, label: &str) -> El {
    row().w_full().pt(10.0).pb(4.0).child(
        text(label.to_string())
            .font(FONT_CAPTION)
            .color(t.text_faint),
    )
}

/// A glyph-only refresh action.
pub fn refresh_action(t: &Theme) -> El {
    action(
        t,
        &icons::REFRESH,
        crate::t!("panel.refresh"),
        |app: &mut App| app.refresh_panels(),
    )
}

pub use crate::ui::dock_panel::dock_area;
