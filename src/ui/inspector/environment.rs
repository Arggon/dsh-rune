//! Environment panel.

use crate::app::App;
use crate::app::environment_selection::ENVIRONMENT_PANEL_ANCHOR;
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI, Theme};
use rune::{Cursor, El, col, el, row, text};

use super::shared::{detail, list_section, ms_label, scroll_body, section};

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
            .child(section(t, crate::t!("inspector.environment.workspace")))
            .child(detail(
                t,
                crate::t!("inspector.environment.worktree"),
                &env.worktree,
            ))
            .child(detail(
                t,
                crate::t!("inspector.environment.branch"),
                &env.branch,
            ))
            .child(detail(
                t,
                crate::t!("inspector.environment.directory"),
                &app.session.workspace,
            ))
            .child(detail(
                t,
                crate::t!("inspector.environment.changes"),
                &env.changes.to_string(),
            ))
            .child(detail(
                t,
                crate::t!("inspector.environment.diff"),
                &format!("+{} −{}", env.added, env.removed),
            )),
    );
    // Per-session panel mount (`conversation.session.panel.environment.row`,
    // order 10): committed pick or local, opens the same picker popover,
    // clear returns tools to the local machine. Hidden until hosts are
    // known (same gating as the composer chip); a queued hero pick keeps
    // it visible so the next session's target stays legible.
    body = body.child(environment_row(app, t));
    body = body.child(goals(app, t));
    body = body.child(list_section(
        t,
        crate::t!("inspector.environment.subagents"),
        app.session.trajectory.subagents.len(),
        {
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
                        .label(crate::t!(
                            "inspector.environment.open_subagent_label",
                            label = label
                        ))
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
        },
    ));
    body = body.child(team_tasks(app, t));
    body = body.child(jobs(app, t));
    scroll_body(t, body)
}

/// The panel environment row: host + cwd of the effective selection, or
/// the local-machine copy. Click opens the shared picker popover; Clear
/// (only with a selection) dispatches the existing clear flow.
fn environment_row(app: &App, t: &Theme) -> El {
    if !app.environment_chip_visible() {
        return el().size(0.0, 0.0);
    }
    let open = matches!(app.overlay, crate::app::Overlay::EnvironmentMenu)
        && app.environment_store.menu_anchor == ENVIRONMENT_PANEL_ANCHOR;
    let value = app.environment_panel_value();
    let has_selection = app.environment_effective_selection().is_some();
    let busy = app.environment_store.busy;
    let mut card = col()
        .w_full()
        .padding(10.0)
        .gap(5.0)
        .radius(6.0)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .child(section(t, crate::t!("composer.environment_label")))
        .child(
            row()
                .key(ENVIRONMENT_PANEL_ANCHOR)
                .w_full()
                .h(28.0)
                .px(6.0)
                .gap(8.0)
                .center_y()
                .radius(4.0)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .role("button")
                .label(crate::t!("composer.environment_label"))
                .expanded(open)
                .focusable(true)
                .press_on_return()
                .on_press(|app: &mut App, tx: &mut rune::Tx| {
                    app.toggle_environment_menu_at(tx, ENVIRONMENT_PANEL_ANCHOR);
                    if matches!(app.overlay, crate::app::Overlay::EnvironmentMenu) {
                        tx.focus("environment-cwd", true);
                    }
                })
                .child(
                    text(value)
                        .font(FONT_UI)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                ),
        );
    if has_selection {
        card = card.child(
            row().w_full().justify_end().child(
                el().key("inspector-environment-clear")
                    .h(20.0)
                    .px(6.0)
                    .center()
                    .radius(4.0)
                    .hover(t.hover)
                    .cursor(Cursor::Pointer)
                    .role("button")
                    .label(crate::t!("dialogs.environment.use_local"))
                    .focusable(true)
                    .press_on_return()
                    .disabled(busy)
                    .on_press(|app: &mut App, tx: &mut rune::Tx| {
                        app.clear_environment_selection(tx);
                    })
                    .child(
                        text(crate::t!("dialogs.environment.use_local"))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    ),
            ),
        );
    }
    card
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
        .child(section(t, crate::t!("inspector.environment.goals")));
    if trajectory.goals.is_empty() && trajectory.timeline.is_empty() {
        return card.child(
            text(crate::t!("inspector.environment.no_goals"))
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
                            text(crate::t!("inspector.environment.goal_badge"))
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
                        text(crate::t!("inspector.environment.timeline_badge"))
                            .font(FONT_CAPTION)
                            .color(t.text_faint),
                    )
                    .child(text(span).font(FONT_CAPTION).color(t.text_faint))
                    .child(el().grow(1.0))
                    .child(
                        text(crate::t!(
                            "inspector.environment.tools_count",
                            count = entry.tools
                        ))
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
    let owner = task
        .owner_name
        .as_deref()
        .or(task.owner.as_deref())
        .unwrap_or("");
    let mut block = col()
        .key(format!("team-task-{}", task.id))
        .w_full()
        .gap(1.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(
                    el().size(6.0, 6.0)
                        .radius(3.0)
                        .fill(if task.status == "completed" {
                            t.success
                        } else {
                            t.accent
                        }),
                )
                .child(
                    text(task.subject.clone())
                        .font(FONT_SMALL)
                        .color(t.text_secondary)
                        .single_line()
                        .truncate()
                        .grow(1.0),
                )
                .child(
                    text(owner.to_string())
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line(),
                )
                .child(
                    text(if task.ready {
                        crate::t!("inspector.environment.ready_status", status = task.status)
                    } else {
                        crate::t!("inspector.environment.status", status = task.status)
                    })
                    .font(FONT_CAPTION)
                    .color(t.text_faint)
                    .single_line(),
                ),
        );
    if !task.description.is_empty() {
        block = block.child(
            text(task.description.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .pl(12.0),
        );
    }
    block
}

fn team_tasks(app: &App, t: &Theme) -> El {
    let tasks = &app.session.trajectory.tasks;
    let done = tasks
        .iter()
        .filter(|task| task.status == "completed")
        .count();
    let show_completed = app.expanded.contains("team-completed");
    let mut ordered: Vec<&crate::trajectory::TaskRecord> = tasks.iter().collect();
    ordered.sort_by_key(|task| task_rank(task));
    let mut rows: Vec<El> = vec![
        text(crate::t!(
            "inspector.environment.completed_count",
            done = done,
            total = tasks.len()
        ))
        .font(FONT_CAPTION)
        .color(t.text_faint),
    ];
    for task in &ordered {
        if task.status == "completed" && !show_completed {
            continue;
        }
        rows.push(task_row(t, task));
    }
    if done > 0 {
        let label = if show_completed {
            crate::t!("inspector.environment.hide_completed").to_string()
        } else {
            crate::t!("inspector.environment.done_count", count = done)
        };
        rows.push(
            el().key("team-completed-toggle")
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
    list_section(
        t,
        crate::t!("inspector.environment.team_tasks"),
        tasks.len(),
        rows,
    )
}

fn jobs(app: &App, t: &Theme) -> El {
    let live: &[crate::trajectory::JobRecord] =
        if app.jobs.session.as_deref() == Some(app.session.id.as_str()) {
            &app.jobs.live
        } else {
            &[]
        };
    let merged = crate::host_state::merge_jobs(&app.session.trajectory.jobs, live);
    let jobs = &merged;
    let expanded = app.expanded.contains("jobs-expanded");
    let shown = if expanded { 20 } else { 5 };
    let mut rows: Vec<El> = jobs
        .iter()
        .rev()
        .take(shown)
        .map(|job| job_row(app, t, job))
        .collect();
    if jobs.len() > shown {
        let hidden = jobs.len() - shown;
        let label = crate::t!("inspector.environment.earlier_jobs", count = hidden);
        rows.push(
            el().key("jobs-expand-toggle")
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
    list_section(t, crate::t!("inspector.environment.jobs"), jobs.len(), rows)
}

/// What a job-row control does and how it is styled.
enum JobControl {
    /// Toggle the output panel.
    Output,
    /// Kill press while the job is running.
    KillStop,
    /// Confirming kill press while armed.
    KillConfirm,
    /// Kill in flight; the control is disabled.
    KillPending,
}

/// One small text control in a job row, following the fold-toggle pattern.
fn job_control(
    t: &Theme,
    key: String,
    label: String,
    aria: String,
    control: JobControl,
    job_id: String,
) -> El {
    let danger = matches!(control, JobControl::KillConfirm);
    let disabled = matches!(control, JobControl::KillPending);
    let button = el()
        .key(key)
        .h(20.0)
        .px(6.0)
        .center()
        .radius(4.0)
        .hover(t.hover)
        .cursor(Cursor::Pointer)
        .role("button")
        .label(aria)
        .focusable(true)
        .press_on_return()
        .disabled(disabled);
    let button = match control {
        JobControl::Output => button.on_press(move |app: &mut App| app.toggle_job_output(&job_id)),
        _ => button.on_press(move |app: &mut App| app.press_job_kill(&job_id)),
    };
    button.child(
        text(label)
            .font(FONT_CAPTION)
            .color(if danger { t.danger } else { t.text_faint }),
    )
}

fn job_row(app: &App, t: &Theme, job: &crate::trajectory::JobRecord) -> El {
    let running = job.finished_ms.is_none();
    let stopping = job.status == "stopping";
    let status = if stopping {
        crate::t!("inspector.environment.job_stopping").to_string()
    } else if running {
        crate::t!("inspector.environment.job_running").to_string()
    } else if job.status.is_empty() {
        if job.ok {
            crate::t!("inspector.environment.job_completed").to_string()
        } else {
            crate::t!("inspector.environment.job_failed").to_string()
        }
    } else {
        job.status.clone()
    };
    let duration = job
        .finished_ms
        .map(|finished| ms_label(job.started_ms, finished));
    let exit = job
        .exit_code
        .map(|code| crate::t!("inspector.environment.job_exit", code = code));
    let meta = [Some(status), duration, exit, Some(job.kind.clone())]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let mut block = col()
        .key(format!("job-{}", job.id))
        .w_full()
        .gap(1.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(el().size(6.0, 6.0).radius(3.0).fill(if running {
                    t.accent
                } else if job.ok {
                    t.success
                } else {
                    t.danger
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
                    text(meta)
                        .font(FONT_CAPTION)
                        .color(t.text_faint)
                        .single_line(),
                ),
        );
    let detail = if !job.progress.is_empty() {
        &job.progress
    } else {
        &job.detail
    };
    if !detail.is_empty() {
        block = block.child(
            text(detail.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line()
                .truncate()
                .pl(12.0),
        );
    }
    let killable = running && !stopping;
    let observable = running || job.output_total > 0;
    if killable || observable {
        let mut controls = row().w_full().gap(6.0).pl(12.0);
        if observable {
            let expanded_out = app.expanded.contains(&format!("job-output-{}", job.id));
            let label = if expanded_out {
                crate::t!("inspector.environment.job_output_hide").to_string()
            } else {
                crate::t!("inspector.environment.job_output_show").to_string()
            };
            controls = controls.child(job_control(
                t,
                format!("job-output-toggle-{}", job.id),
                label.clone(),
                label,
                JobControl::Output,
                job.id.clone(),
            ));
        }
        if killable {
            let pending = app.jobs.kill_request.is_some()
                && app.jobs.kill_target.as_deref() == Some(job.id.as_str());
            let armed = app.jobs.kill_armed.as_deref() == Some(job.id.as_str());
            let label = if pending {
                crate::t!("inspector.environment.job_kill_pending").to_string()
            } else if armed {
                crate::t!("inspector.environment.job_kill_confirm").to_string()
            } else {
                crate::t!("inspector.environment.job_kill_stop").to_string()
            };
            let aria = if armed || pending {
                label.clone()
            } else {
                crate::t!(
                    "inspector.environment.job_kill_stop_label",
                    label = job.label
                )
                .to_string()
            };
            let control = if pending {
                JobControl::KillPending
            } else if armed {
                JobControl::KillConfirm
            } else {
                JobControl::KillStop
            };
            controls = controls.child(job_control(
                t,
                format!("job-kill-{}", job.id),
                label,
                aria,
                control,
                job.id.clone(),
            ));
        }
        block = block.child(controls);
    }
    if app.expanded.contains(&format!("job-output-{}", job.id)) {
        block = block.child(job_output(app, t, &job.id));
    }
    block
}

/// The expanded live-output viewer for one job: last lines, gap and error notices.
fn job_output(app: &App, t: &Theme, job_id: &str) -> El {
    let mut out = col().w_full().gap(1.0).pl(12.0).pt(2.0);
    let observed = app
        .jobs
        .observed
        .as_ref()
        .filter(|obs| obs.job_id == job_id);
    let Some(observed) = observed else {
        return out.child(
            text(crate::t!("inspector.environment.job_output_loading"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    };
    if observed.lossy {
        out = out.child(
            text(crate::t!("inspector.environment.job_output_gap"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    if let Some(error) = &observed.error {
        out = out.child(
            text(crate::t!(
                "inspector.environment.job_output_error",
                error = error.clone()
            ))
            .font(FONT_CAPTION)
            .color(t.danger),
        );
    }
    let lines: Vec<&str> = observed.text.lines().collect();
    if lines.is_empty() && observed.error.is_none() {
        out = out.child(
            text(crate::t!("inspector.environment.job_output_empty"))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        );
    }
    for line in lines.iter().rev().take(30).rev() {
        let shown = if line.is_empty() { " " } else { line };
        out = out.child(
            text(shown.to_string())
                .font(crate::theme::FONT_TOOL_CODE)
                .color(t.text_secondary)
                .single_line()
                .truncate(),
        );
    }
    out
}
