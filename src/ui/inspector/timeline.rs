//! Session timeline and event log.

use rune::{El, col, el, row, text};
use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_SMALL, Theme};

use super::shared::{empty_hint, scroll_body, ms_label, clock};

pub(super) fn timeline(app: &App, t: &Theme) -> El {
    let trajectory = &app.session.trajectory;
    if trajectory.goals.is_empty() && trajectory.timeline.is_empty() {
        return scroll_body(
            t,
            col().w_full().padding(16.0).child(empty_hint(t, "No goals or timeline reports")),
        );
    }
    let mut body = col().w_full().padding(10.0).gap(8.0);
    for goal in &trajectory.goals {
        body = body.child(
            col()
                .key(format!("goal-{}", goal.id))
                .w_full()
                .padding(10.0)
                .gap(4.0)
                .radius(6.0)
                .border(1.0, t.hairline_weak)
                .fill(t.raised)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text("Goal")
                                .font(FONT_CAPTION)
                                .color(t.accent),
                        )
                        .child(
                            text(goal.phase.clone())
                                .font(FONT_CAPTION)
                                .color(t.text_faint),
                        ),
                )
                .child(
                    text(goal.objective.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .wrap(),
                ),
        );
    }
    for entry in trajectory.timeline.iter().rev() {
        let span = ms_label(entry.start_ms, entry.end_ms);
        let mut report = col()
            .key(format!("timeline-{}", entry.id))
            .w_full()
            .padding(10.0)
            .gap(4.0)
            .radius(6.0)
            .border(1.0, t.hairline_weak)
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(
                        text("Timeline")
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(text(span).font(FONT_CAPTION).color(t.text_faint))
                    .child(el().grow(1.0))
                    .child(
                        text(format!("{} tools", entry.tools))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            );
        for line in entry.summary.iter().take(3) {
            report = report.child(
                text(line.clone())
                    .font(FONT_SMALL)
                    .color(t.text_tertiary)
                    .wrap(),
            );
        }
        body = body.child(report);
    }
    scroll_body(t, body)
}

pub(super) fn log(app: &App, t: &Theme) -> El {
    if app.session.log.is_empty() {
        return scroll_body(t, col().w_full().padding(16.0).child(empty_hint(t, "No events yet")));
    }
    let query = app.log_filter.text.trim().to_lowercase();
    let matching = app
        .session
        .log
        .iter()
        .rev()
        .filter(|entry| {
            query.is_empty()
                || entry.kind.to_lowercase().contains(&query)
                || entry.summary.to_lowercase().contains(&query)
        })
        .take(300);
    let mut body = col().w_full().gap(1.0).padding(6.0);
    for (index, entry) in matching.enumerate() {
        body = body.child(
            row()
                .key(format!("log-{index}"))
                .w_full()
                .py(3.0)
                .px(4.0)
                .gap(6.0)
                .child(
                    text(clock(entry.time))
                        .font(FONT_CAPTION)
                        .color(t.text_faint),
                )
                .child(
                    text(entry.kind.clone())
                        .font(FONT_CODE)
                        .color(t.text_tertiary)
                        .single_line()
                        .truncate(),
                )
                .child(
                    text(entry.summary.clone())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(
            row().w_full().padding(8.0).child(
                rune::text_input(&app.log_filter, FONT_CAPTION)
                    .key("log-filter")
                    .w_full()
                    .h(26.0)
                    .radius(5.0)
                    .fill(t.raised)
                    .border(1.0, t.hairline_weak)
                    .on_edit(|app: &mut App| &mut app.log_filter),
            ),
        )
        .child(scroll_body(t, body))
}
