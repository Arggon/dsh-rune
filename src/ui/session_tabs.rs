//! Chat, Trajectory, and Statistics tab bar for the session card.

use rune::{El, row, text};
use rune_theme_opencode::icons;

use crate::app::{App, SessionTab};
use crate::theme::{FONT_CAPTION, FONT_UI, FONT_UI_MED, Theme};

/// The 36-point tab bar under the session header.
pub fn view(app: &App, t: &Theme) -> El {
    let mut bar = row()
        .key("session-tabs")
        .w_full()
        .h(36.0)
        .px(16.0)
        .gap(2.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], t.hairline_weak);
    for tab in [SessionTab::Chat, SessionTab::Trajectory, SessionTab::Statistics] {
        bar = bar.child(tab_button(app, t, tab));
    }
    bar.child(rune::el().grow(1.0))
        .child(
            rune::text(format!(
                "{} steps · {} tools",
                app.session.trajectory.turns.iter().map(|turn| turn.steps.len()).sum::<usize>(),
                app.session
                    .trajectory
                    .turns
                    .iter()
                    .flat_map(|turn| &turn.steps)
                    .map(|step| step.tools.len())
                    .sum::<usize>()
            ))
            .font(FONT_CAPTION)
            .color(t.text_faint),
        )
        .child(
            rune::el()
                .key("inspector-toggle")
                .size(24.0, 24.0)
                .center()
                .radius(6.0)
                .hover(t.hover)
                .cursor(rune::Cursor::Pointer)
                .role("button")
                .label("Toggle inspector")
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| app.toggle_inspector())
                .child(
                    rune::icon(&icons::SIDEBAR, 14.0)
                        .color(if app.inspector_open { t.text } else { t.text_faint }),
                ),
        )
}

fn tab_button(app: &App, t: &Theme, tab: SessionTab) -> El {
    let selected = app.session_tab == tab;
    rune::el()
        .key(format!("session-tab-{}", tab.label()))
        .h(26.0)
        .px(9.0)
        .center()
        .radius(5.0)
        .fill(if selected { t.selected } else { rune::Color::TRANSPARENT })
        .hover(t.hover)
        .cursor(rune::Cursor::Pointer)
        .role("tab")
        .label(tab.label())
        .focusable(true)
        .press_on_return()
        .on_press(move |app: &mut App| app.session_tab = tab)
        .child(
            text(tab.label())
                .font(if selected { FONT_UI_MED } else { FONT_UI })
                .color(if selected { t.text } else { t.text_tertiary }),
        )
}
