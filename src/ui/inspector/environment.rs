//! Environment panel.

use rune::{Cursor, El, col, el, row, text};
use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_SMALL, Theme};

use super::shared::{list_section, section, detail, scroll_body};

pub(super) fn environment(app: &App, t: &Theme) -> El {
    let env = &app.environment;
    let mut body = col().w_full().padding(10.0).gap(10.0);
    body = body.child(
        col()
            .w_full()
            .padding(10.0)
            .gap(5.0)
            .radius(6.0)
            .border(1.0, t.hairline_weak)
            .fill(t.raised)
            .child(section(t, "Workspace"))
            .child(detail(t, "Worktree", &env.worktree))
            .child(detail(t, "Branch", &env.branch))
            .child(detail(t, "Directory", &app.session.workspace))
            .child(detail(t, "Changes", &env.changes.to_string()))
            .child(detail(
                t,
                "Diff",
                &format!("+{} −{}", env.added, env.removed),
            )),
    );
    body = body.child(list_section(t, "Subagents", app.session.trajectory.subagents.len(), {
        app.session
            .trajectory
            .subagents
            .iter()
            .map(|subagent| {
                let id = subagent.id.clone();
                let label = subagent.label.clone();
                row()
                    .key(format!("subagent-{}", subagent.id))
                    .w_full()
                    .gap(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(format!("Open subagent {label}"))
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |app: &mut App| app.open_session_window(&id))
                    .child(el().size(6.0, 6.0).radius(3.0).fill(t.success))
                    .child(
                        text(subagent.label.clone())
                            .font(FONT_SMALL)
                            .color(t.text_secondary)
                            .single_line()
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(subagent.name.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
            })
            .collect::<Vec<_>>()
    }));
    body = body.child(list_section(t, "Team tasks", app.session.trajectory.tasks.len(), {
        app.session
            .trajectory
            .tasks
            .iter()
            .map(|task| {
                row()
                    .w_full()
                    .gap(6.0)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(t.accent))
                    .child(
                        text(task.subject.clone())
                            .font(FONT_SMALL)
                            .color(t.text_secondary)
                            .single_line()
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(task.status.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
            })
            .collect::<Vec<_>>()
    }));
    body = body.child(list_section(t, "Background jobs", app.session.trajectory.jobs.len(), {
        app.session
            .trajectory
            .jobs
            .iter()
            .rev()
            .take(20)
            .map(|job| {
                row()
                    .w_full()
                    .gap(6.0)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(if job.ok {
                        t.success
                    } else {
                        t.text_faint
                    }))
                    .child(
                        text(job.label.clone())
                            .font(FONT_SMALL)
                            .color(t.text_secondary)
                            .single_line()
                            .truncate()
                            .grow(1.0),
                    )
                    .child(
                        text(job.kind.clone())
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
            })
            .collect::<Vec<_>>()
    }));
    scroll_body(t, body)
}
