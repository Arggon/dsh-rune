//! Workflow run card for the transcript.

use rune::{Cursor, El, col, row, text};

use crate::app::App;
use crate::model::{WorkflowRun, WorkflowRunStatus};
use crate::theme::{FONT_CAPTION, FONT_SMALL, FONT_UI_MED, RADIUS_LG, Theme};

/// Render one folded workflow run with members grouped by phase.
pub fn view(t: &Theme, run: &WorkflowRun) -> El {
    let mut card = col()
        .key(format!("workflow-run-{}", run.run_id))
        .w_full()
        .gap(8.0)
        .padding(12.0)
        .radius(RADIUS_LG)
        .border(1.0, t.hairline_weak)
        .fill(t.panel)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(run.name.clone())
                        .font(FONT_UI_MED)
                        .color(t.text)
                        .single_line(),
                )
                .child(status_chip(t, header_status(run)))
                .child(rune::el().grow(1.0))
                .child(
                    text(crate::t!(
                        "workflow.agents_count",
                        count = run.members.len()
                    ))
                    .font(FONT_CAPTION)
                    .color(t.text_faint),
                ),
        );
    let mut phases: Vec<(Option<String>, Vec<&crate::model::WorkflowMember>)> = Vec::new();
    for member in &run.members {
        match phases.iter_mut().find(|(phase, _)| *phase == member.phase) {
            Some((_, members)) => members.push(member),
            None => phases.push((member.phase.clone(), vec![member])),
        }
    }
    if phases.is_empty() {
        card = card.child(
            text(crate::t!("workflow.no_agents"))
                .font(FONT_SMALL)
                .color(t.text_faint),
        );
    }
    for (phase, members) in &phases {
        if let Some(phase) = phase {
            card = card.child(
                text(phase.clone())
                    .font(FONT_CAPTION)
                    .color(t.text_tertiary),
            );
        }
        for member in members {
            card = card.child(member_row(t, member));
        }
    }
    card
}

fn header_status(run: &WorkflowRun) -> WorkflowRunStatus {
    if run
        .members
        .iter()
        .any(|member| member.status == WorkflowRunStatus::Failed)
    {
        return WorkflowRunStatus::Failed;
    }
    if run
        .members
        .iter()
        .any(|member| member.status == WorkflowRunStatus::Running)
    {
        return WorkflowRunStatus::Running;
    }
    run.status
}

fn status_chip(t: &Theme, status: WorkflowRunStatus) -> El {
    let (label, color) = match status {
        WorkflowRunStatus::Running => (crate::t!("workflow.status_running"), t.accent_text),
        WorkflowRunStatus::Completed => (crate::t!("workflow.status_completed"), t.success),
        WorkflowRunStatus::Failed => (crate::t!("workflow.status_failed"), t.danger),
        WorkflowRunStatus::Cancelled => (crate::t!("workflow.status_cancelled"), t.warning),
        WorkflowRunStatus::Interrupted => (crate::t!("workflow.status_interrupted"), t.warning),
    };
    rune::el()
        .h(20.0)
        .px(7.0)
        .center()
        .radius(10.0)
        .fill(t.selected)
        .child(text(label).font(FONT_CAPTION).color(color))
}

fn member_row(t: &Theme, member: &crate::model::WorkflowMember) -> El {
    let color = match member.status {
        WorkflowRunStatus::Running => t.accent_text,
        WorkflowRunStatus::Completed => t.success,
        WorkflowRunStatus::Failed => t.danger,
        WorkflowRunStatus::Cancelled | WorkflowRunStatus::Interrupted => t.warning,
    };
    let mut member_el = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(format!("#{}", member.seq))
                .font(FONT_CAPTION)
                .color(t.text_faint),
        )
        .child(
            text(member.label.clone())
                .font(FONT_SMALL)
                .color(t.text)
                .single_line()
                .truncate()
                .grow(1.0),
        )
        .child(
            text(member.child_id.clone())
                .font(FONT_CAPTION)
                .color(t.text_faint)
                .single_line(),
        )
        .child(text(member.status.label()).font(FONT_CAPTION).color(color));
    if !member.child_id.is_empty() {
        let child_id = member.child_id.clone();
        member_el = member_el
            .radius(4.0)
            .hover(t.hover)
            .cursor(Cursor::Pointer)
            .role("button")
            .label(crate::t!("workflow.open_child_label", child_id = child_id))
            .focusable(true)
            .press_on_return()
            .on_press(move |app: &mut App| app.open_session_window(&child_id));
    }
    member_el
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::WorkflowMember;

    fn run(stored: WorkflowRunStatus, members: &[WorkflowRunStatus]) -> WorkflowRun {
        WorkflowRun {
            status: stored,
            members: members
                .iter()
                .enumerate()
                .map(|(index, status)| WorkflowMember {
                    seq: (index + 1) as u64,
                    status: *status,
                    ..WorkflowMember::default()
                })
                .collect(),
            ..WorkflowRun::default()
        }
    }

    #[test]
    fn all_completed_members_show_completed() {
        let run = run(
            WorkflowRunStatus::Completed,
            &[WorkflowRunStatus::Completed, WorkflowRunStatus::Completed],
        );
        assert_eq!(header_status(&run), WorkflowRunStatus::Completed);
    }

    #[test]
    fn failed_member_overrides_completed_run_status() {
        let run = run(
            WorkflowRunStatus::Completed,
            &[WorkflowRunStatus::Completed, WorkflowRunStatus::Failed],
        );
        assert_eq!(header_status(&run), WorkflowRunStatus::Failed);
    }

    #[test]
    fn running_member_shows_running() {
        let run = run(
            WorkflowRunStatus::Completed,
            &[WorkflowRunStatus::Completed, WorkflowRunStatus::Running],
        );
        assert_eq!(header_status(&run), WorkflowRunStatus::Running);
    }

    #[test]
    fn failed_member_takes_precedence_over_running_member() {
        let run = run(
            WorkflowRunStatus::Running,
            &[WorkflowRunStatus::Running, WorkflowRunStatus::Failed],
        );
        assert_eq!(header_status(&run), WorkflowRunStatus::Failed);
    }

    #[test]
    fn cancelled_run_status_is_preserved_without_failed_or_running_members() {
        let run = run(
            WorkflowRunStatus::Cancelled,
            &[WorkflowRunStatus::Cancelled],
        );
        assert_eq!(header_status(&run), WorkflowRunStatus::Cancelled);
    }

    #[test]
    fn running_run_status_is_preserved_without_failed_or_running_members() {
        let run = run(WorkflowRunStatus::Running, &[WorkflowRunStatus::Completed]);
        assert_eq!(header_status(&run), WorkflowRunStatus::Running);
    }
}
