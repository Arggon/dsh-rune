//! Workflow run folding for tool-workflow session events.

use serde_json::Value;

use super::session::{Item, Session};

pub(crate) fn apply_workflow(
    session: &mut Session,
    kind: &str,
    data: &Value,
    turn: u32,
    at: u64,
) -> bool {
    use crate::model::session::{WorkflowMember, WorkflowRun, WorkflowRunStatus};
    let run_id = data
        .get("runId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if run_id.is_empty() {
        return false;
    }
    if kind == "tool-workflow/run-start" {
        if find_workflow(session, run_id).is_some() {
            return false;
        }
        let name = data
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("workflow")
            .to_string();
        session.turn_mut(turn, at).items.push(Item::WorkflowRun {
            run: WorkflowRun {
                run_id: run_id.to_string(),
                name,
                status: WorkflowRunStatus::Running,
                members: Vec::new(),
            },
        });
        return true;
    }
    let Some(run) = find_workflow(session, run_id) else {
        return false;
    };
    match kind {
        "tool-workflow/agent-start" => {
            let seq = data.get("seq").and_then(Value::as_u64).unwrap_or(0);
            if run.members.iter().any(|member| member.seq == seq) {
                return false;
            }
            run.members.push(WorkflowMember {
                seq,
                label: data
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("agent")
                    .to_string(),
                phase: data
                    .get("phase")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                child_id: data
                    .get("childId")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                status: WorkflowRunStatus::Running,
            });
            true
        }
        "tool-workflow/agent-end" => {
            let seq = data.get("seq").and_then(Value::as_u64).unwrap_or(0);
            let next = workflow_member_status(
                data.get("outcome")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            let Some(member) = run.members.iter_mut().find(|member| member.seq == seq) else {
                return false;
            };
            if member.status == next {
                return false;
            }
            member.status = next;
            true
        }
        "tool-workflow/run-end" => {
            let next = workflow_run_status(
                data.get("stopReason")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            let Some(next) = next else { return false };
            if run.status == next {
                return false;
            }
            run.status = next;
            true
        }
        _ => false,
    }
}

fn find_workflow<'a>(
    session: &'a mut Session,
    run_id: &str,
) -> Option<&'a mut crate::model::session::WorkflowRun> {
    session
        .turns
        .iter_mut()
        .flat_map(|turn| &mut turn.items)
        .find_map(|item| match item {
            Item::WorkflowRun { run } if run.run_id == run_id => Some(run),
            _ => None,
        })
}

fn workflow_member_status(outcome: &str) -> crate::model::session::WorkflowRunStatus {
    use crate::model::session::WorkflowRunStatus;
    match outcome {
        "completed" => WorkflowRunStatus::Completed,
        "cancelled" => WorkflowRunStatus::Cancelled,
        _ => WorkflowRunStatus::Failed,
    }
}

fn workflow_run_status(stop_reason: &str) -> Option<crate::model::session::WorkflowRunStatus> {
    use crate::model::session::WorkflowRunStatus;
    match stop_reason {
        "completed" => Some(WorkflowRunStatus::Completed),
        "cancelled" => Some(WorkflowRunStatus::Cancelled),
        "error" => Some(WorkflowRunStatus::Failed),
        _ => None,
    }
}

pub(crate) fn mark_workflows_interrupted(session: &mut Session, turn_index: u32) {
    use crate::model::session::WorkflowRunStatus;
    for turn in &mut session.turns {
        if turn.index != turn_index {
            continue;
        }
        for item in &mut turn.items {
            if let Item::WorkflowRun { run } = item {
                if run.status == WorkflowRunStatus::Running {
                    run.status = WorkflowRunStatus::Interrupted;
                }
                for member in &mut run.members {
                    if member.status == WorkflowRunStatus::Running {
                        member.status = WorkflowRunStatus::Interrupted;
                    }
                }
            }
        }
    }
}
