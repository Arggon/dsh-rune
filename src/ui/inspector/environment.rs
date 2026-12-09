//! Environment panel.

use rune::{Cursor, El, col, el, row, text};
use crate::app::{App};
use crate::theme::{FONT_CAPTION, FONT_SMALL, Theme};

use super::shared::{list_section, section, detail, scroll_body, ms_label};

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
    body = body.child(goals(app, t));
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
    body = body.child(team_tasks(app, t));
    body = body.child(jobs(app, t));
    scroll_body(t, body)
}

/// Goals and plugin timeline reports for this session.
fn goals(app: &App, t: &Theme) -> El {
    let trajectory = &app.session.trajectory;
    let mut card = col()
        .w_full()
        .padding(10.0)
        .gap(5.0)
        .radius(6.0)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .child(section(t, "Goals"));
    if trajectory.goals.is_empty() && trajectory.timeline.is_empty() {
        return card.child(
            text("No goals or timeline reports")
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    for goal in &trajectory.goals {
        card = card.child(
            col()
                .key(format!("goal-{}", goal.id))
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
        card = card.child(report);
    }
    card
}

fn task_rank(task: &crate::trajectory::TaskRecord) -> usize {
    match task.status.as_str() {
        "in_progress" => 0,
        "pending" if task.ready => 1,
        "pending" => 2,
        "completed" => 3,
        _ => 4,
    }
}

fn task_row(t: &Theme, task: &crate::trajectory::TaskRecord) -> El {
    let owner = task.owner_name.as_deref().or(task.owner.as_deref()).unwrap_or("");
    let ready = if task.ready { "ready " } else { "" };
    let mut block = col()
        .key(format!("team-task-{}", task.id))
        .w_full()
        .gap(1.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(if task.status == "completed" { t.success } else { t.accent }))
                .child(text(task.subject.clone()).font(FONT_SMALL).color(t.text_secondary).single_line().truncate().grow(1.0))
                .child(text(owner.to_string()).font(FONT_CAPTION).color(t.text_faint).single_line())
                .child(text(format!("{ready}{}", task.status)).font(FONT_CAPTION).color(t.text_faint).single_line()),
        );
    if !task.description.is_empty() {
        block = block.child(text(task.description.clone()).font(FONT_CAPTION).color(t.text_faint).single_line().truncate().pl(12.0));
    }
    block
}

fn team_tasks(app: &App, t: &Theme) -> El {
    let tasks = &app.session.trajectory.tasks;
    let done = tasks.iter().filter(|task| task.status == "completed").count();
    let show_completed = app.expanded.contains("team-completed");
    let mut ordered: Vec<&crate::trajectory::TaskRecord> = tasks.iter().collect();
    ordered.sort_by_key(|task| task_rank(task));
    let mut rows: Vec<El> = vec![text(format!("{done}/{} completed", tasks.len())).font(FONT_CAPTION).color(t.text_faint)];
    for task in &ordered {
        if task.status == "completed" && !show_completed { continue; }
        rows.push(task_row(t, task));
    }
    if done > 0 {
        let label = if show_completed { "Hide completed".to_string() } else { format!("{done} completed") };
        rows.push(
            el()
                .key("team-completed-toggle")
                .h(20.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| {
                    if !app.expanded.remove("team-completed") {
                        app.expanded.insert("team-completed".to_string());
                    }
                })
                .child(text(label).font(FONT_CAPTION).color(t.text_faint)),
        );
    }
    list_section(t, "Team tasks", tasks.len(), rows)
}

fn jobs(app: &App, t: &Theme) -> El {
    let jobs = &app.session.trajectory.jobs;
    let expanded = app.expanded.contains("jobs-expanded");
    let shown = if expanded { 20 } else { 5 };
    let mut rows: Vec<El> = jobs.iter().rev().take(shown).map(|job| job_row(t, job)).collect();
    if jobs.len() > shown {
        let hidden = jobs.len() - shown;
        let label = format!("{hidden} earlier jobs");
        rows.push(
            el()
                .key("jobs-expand-toggle")
                .h(20.0)
                .px(6.0)
                .center()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App| {
                    if !app.expanded.remove("jobs-expanded") {
                        app.expanded.insert("jobs-expanded".to_string());
                    }
                })
                .child(text(label).font(FONT_CAPTION).color(t.text_faint)),
        );
    }
    list_section(t, "Background jobs", jobs.len(), rows)
}

fn job_row(t: &Theme, job: &crate::trajectory::JobRecord) -> El {
    let running = job.finished_ms.is_none();
    let status = if running { "running".to_string() } else if job.status.is_empty() { if job.ok { "completed".into() } else { "failed".into() } } else { job.status.clone() };
    let duration = job.finished_ms.map(|finished| ms_label(job.started_ms, finished));
    let exit = job.exit_code.map(|code| format!("exit {code}"));
    let meta = [Some(status), duration, exit, Some(job.kind.clone())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let mut block = col()
        .key(format!("job-{}", job.id))
        .w_full()
        .gap(1.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(if running { t.accent } else if job.ok { t.success } else { t.danger }))
                .child(text(job.label.clone()).font(FONT_SMALL).color(t.text_secondary).single_line().truncate().grow(1.0))
                .child(text(meta).font(FONT_CAPTION).color(t.text_faint).single_line()),
        );
    if !job.detail.is_empty() {
        block = block.child(text(job.detail.clone()).font(FONT_CAPTION).color(t.text_faint).single_line().truncate().pl(12.0));
    }
    block
}
