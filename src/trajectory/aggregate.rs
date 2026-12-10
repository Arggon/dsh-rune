use super::*;

impl Trajectory {
    /// Apply one session event: `kind` its type, `time` its Unix epoch milliseconds, `data` its
    /// payload. Unknown kinds, unreadable numbers, and payloads missing required fields are
    /// ignored, leaving the model unchanged.
    pub fn push(&mut self, kind: &str, time: u64, data: &Value) {
        match kind {
            "turn/start" => self.push_turn_start(time, data),
            "turn/end" => self.push_turn_end(time, data),
            "step/start" => self.push_step_start(time, data),
            "step/end" => self.push_step_end(time, data),
            "assistant/message" => self.apply_usage(data),
            "tool/call" => self.push_tool_call(time, data),
            "tool/result" => self.apply_tool_result(time, data),
            "job/registered" => self.push_job_registered(time, data),
            "job/settled" => self.push_job_settled(time, data),
            "subagent/catalog" => self.push_subagent(time, data),
            "team/task" => self.push_task(data),
            "goal/change" => self.push_goal_change(data),
            "plugin:timeline/report" => self.push_timeline(time, data),
            _ => {}
        }
    }

    /// Whether no turn, timeline report, goal, subagent, Team task, or job was recorded.
    #[allow(dead_code)] // Public model API; no call site yet.
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
            && self.timeline.is_empty()
            && self.goals.is_empty()
            && self.subagents.is_empty()
            && self.tasks.is_empty()
            && self.jobs.is_empty()
    }

    /// Aggregate the recorded turns into per-turn and session-wide statistics.
    ///
    /// Wall time uses `finished_ms - started_ms` when both ends exist, otherwise zero. Tool
    /// time sums settled tool durations; running tools contribute zero.
    pub fn statistics(&self) -> Statistics {
        let mut statistics = Statistics::default();
        for turn in &self.turns {
            let mut stats = TurnStats {
                turn: turn.turn,
                wall_ms: turn
                    .finished_ms
                    .map_or(0, |end| end.saturating_sub(turn.started_ms)),
                ..TurnStats::default()
            };
            for step in &turn.steps {
                stats.steps += 1;
                stats.input += step.usage.input;
                stats.output += step.usage.output;
                stats.cache_read += step.usage.cache_read;
                for tool in &step.tools {
                    stats.tools += 1;
                    stats.tool_ms += tool
                        .finished_ms
                        .map_or(0, |end| end.saturating_sub(tool.started_ms));
                }
            }
            statistics.steps += stats.steps;
            statistics.tools += stats.tools;
            statistics.input += stats.input;
            statistics.output += stats.output;
            statistics.cache_read += stats.cache_read;
            statistics.wall_ms += stats.wall_ms;
            statistics.tool_ms += stats.tool_ms;
            statistics.turns.push(stats);
        }
        statistics
    }

    fn turn_pos(&self, turn: u64) -> Option<usize> {
        self.turns.iter().position(|record| record.turn == turn)
    }

    /// Find a turn, appending it when the turn/start event was never recorded.
    fn ensure_turn(&mut self, turn: u64, time: u64) -> usize {
        if let Some(pos) = self.turn_pos(turn) {
            return pos;
        }
        self.turns.push(TurnRecord {
            turn,
            started_ms: time,
            finished_ms: None,
            status: StepStatus::Running,
            steps: Vec::new(),
        });
        cap(&mut self.turns, MAX_TURNS);
        self.turns.len() - 1
    }

    fn push_turn_start(&mut self, time: u64, data: &Value) {
        let Some(turn) = number(data, "turn") else {
            return;
        };
        self.ensure_turn(turn, time);
    }

    fn push_turn_end(&mut self, time: u64, data: &Value) {
        let Some(turn) = number(data, "turn") else {
            return;
        };
        let Some(pos) = self.turn_pos(turn) else {
            return;
        };
        let kind = data
            .get("reason")
            .and_then(|reason| reason.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("completed");
        let status = match kind {
            "completed" => StepStatus::Completed,
            "interrupted" => StepStatus::Interrupted,
            _ => StepStatus::Failed,
        };
        let record = &mut self.turns[pos];
        record.finished_ms = Some(time);
        record.status = status;
    }

    fn push_step_start(&mut self, time: u64, data: &Value) {
        let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) else {
            return;
        };
        let turn_pos = self.ensure_turn(turn, time);
        let record = &mut self.turns[turn_pos];
        if record.steps.iter().any(|existing| existing.step == step) {
            return;
        }
        record.steps.push(StepRecord {
            turn,
            step,
            started_ms: time,
            finished_ms: None,
            status: StepStatus::Running,
            usage: UsageRecord::default(),
            tools: Vec::new(),
        });
        cap(&mut record.steps, MAX_STEPS);
    }

    fn push_step_end(&mut self, time: u64, data: &Value) {
        let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) else {
            return;
        };
        let Some(turn_pos) = self.turn_pos(turn) else {
            return;
        };
        let Some(step_pos) = self.turns[turn_pos].step_pos(step) else {
            return;
        };
        let record = &mut self.turns[turn_pos].steps[step_pos];
        record.finished_ms.get_or_insert(time);
        record.status = StepStatus::Completed;
    }

    /// Replace the step usage named by an assistant message.
    fn apply_usage(&mut self, data: &Value) {
        let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step")) else {
            return;
        };
        let Some(usage) = data.get("usage").filter(|usage| usage.is_object()) else {
            return;
        };
        let Some(turn_pos) = self.turn_pos(turn) else {
            return;
        };
        let Some(step_pos) = self.turns[turn_pos].step_pos(step) else {
            return;
        };
        self.turns[turn_pos].steps[step_pos].usage = parse_usage(usage);
    }

    fn push_tool_call(&mut self, time: u64, data: &Value) {
        let Some(call_id) = non_empty(data, "callId") else {
            return;
        };
        let Some((turn_pos, step_pos)) = self.resolve_step(data) else {
            return;
        };
        let step = &mut self.turns[turn_pos].steps[step_pos];
        if step.tools.iter().any(|tool| tool.call_id == call_id) {
            return;
        }
        step.tools.push(ToolRecord {
            call_id: call_id.to_string(),
            name: text(data, "name").to_string(),
            summary: summarize_arguments(data.get("arguments")),
            started_ms: time,
            finished_ms: None,
            ok: false,
            output: String::new(),
        });
        cap(&mut step.tools, MAX_TOOLS);
    }

    fn apply_tool_result(&mut self, time: u64, data: &Value) {
        let Some(call_id) = tool_call_id(data) else {
            return;
        };
        let failed = data.get("error").is_some() || message_is_error(data);
        let preferred = self.resolve_step(data);
        let Some(tool) = self.tool_mut(call_id, preferred) else {
            return;
        };
        tool.finished_ms = Some(time);
        tool.ok = !failed;
        tool.output = clip(&result_text(data), MAX_TOOL_OUTPUT_CHARS);
    }

    /// Resolve the step a tool event targets, falling back to the newest running step.
    fn resolve_step(&self, data: &Value) -> Option<(usize, usize)> {
        if let (Some(turn), Some(step)) = (number(data, "turn"), number(data, "step"))
            && let Some(turn_pos) = self.turn_pos(turn)
                && let Some(step_pos) = self.turns[turn_pos].step_pos(step) {
                    return Some((turn_pos, step_pos));
                }
        for (turn_pos, turn) in self.turns.iter().enumerate().rev() {
            if turn.status != StepStatus::Running {
                continue;
            }
            if let Some((step_pos, _)) = turn
                .steps
                .iter()
                .enumerate()
                .rev()
                .find(|(_, step)| step.status == StepStatus::Running)
            {
                return Some((turn_pos, step_pos));
            }
        }
        None
    }

    /// Find a tool by call id, preferring the step the event names.
    fn tool_mut(
        &mut self,
        call_id: &str,
        preferred: Option<(usize, usize)>,
    ) -> Option<&mut ToolRecord> {
        let holds_tool = |turn_pos: usize, step_pos: usize| {
            self.turns
                .get(turn_pos)
                .and_then(|turn| turn.steps.get(step_pos))
                .is_some_and(|step| step.tools.iter().any(|tool| tool.call_id == call_id))
        };
        let position = preferred.filter(|&(turn_pos, step_pos)| holds_tool(turn_pos, step_pos));
        let position = position.or_else(|| {
            self.turns.iter().enumerate().find_map(|(turn_pos, turn)| {
                turn.steps.iter().enumerate().find_map(|(step_pos, step)| {
                    step.tools
                        .iter()
                        .any(|tool| tool.call_id == call_id)
                        .then_some((turn_pos, step_pos))
                })
            })
        });
        let (turn_pos, step_pos) = position?;
        self.turns[turn_pos].steps[step_pos]
            .tools
            .iter_mut()
            .find(|tool| tool.call_id == call_id)
    }

    fn push_job_registered(&mut self, time: u64, data: &Value) {
        self.upsert_job(time, data, None);
    }

    fn push_job_settled(&mut self, time: u64, data: &Value) {
        let finished_ms = number(data, "finishedAt").unwrap_or(time);
        self.upsert_job(time, data, Some(finished_ms));
    }

    /// Merge a job registration or settlement; `finished_ms` is `None` until settled.
    fn upsert_job(&mut self, time: u64, data: &Value, finished_ms: Option<u64>) {
        let Some(id) = non_empty(data, "jobId") else {
            return;
        };
        let kind = text(data, "kind");
        let label = text(data, "label");
        let started_ms = number(data, "startedAt").unwrap_or(time);
        let detail = text(data, "detail");
        let ok = finished_ms.is_some() && text(data, "status") == "completed";
        if let Some(job) = self.jobs.iter_mut().find(|job| job.id == id) {
            if !kind.is_empty() {
                job.kind = kind.to_string();
            }
            if !label.is_empty() {
                job.label = label.to_string();
            }
            if job.started_ms == 0 {
                job.started_ms = started_ms;
            }
            if let Some(finished_ms) = finished_ms {
                job.finished_ms = Some(finished_ms);
                job.ok = ok;
                job.detail = detail.to_string();
                let status = text(data, "status");
                if !status.is_empty() {
                    job.status = status.to_string();
                }
            }
            if let Some(exit_code) = data.get("exitCode").and_then(Value::as_i64) {
                job.exit_code = Some(exit_code);
            }
            return;
        }
        self.jobs.push(JobRecord {
            id: id.to_string(),
            kind: kind.to_string(),
            label: label.to_string(),
            started_ms,
            finished_ms,
            ok,
            detail: detail.to_string(),
            status: if finished_ms.is_some() { text(data, "status").to_string() } else { String::new() },
            exit_code: data.get("exitCode").and_then(Value::as_i64),
            progress: String::new(),
            output_total: 0,
        });
        cap(&mut self.jobs, MAX_JOBS);
    }

    fn push_subagent(&mut self, time: u64, data: &Value) {
        let Some(id) = non_empty(data, "childId") else {
            return;
        };
        let label = text(data, "label");
        let name = text(data, "name");
        let created_ms = number(data, "childCreatedAt").unwrap_or(time);
        if let Some(record) = self.subagents.iter_mut().find(|record| record.id == id) {
            if !label.is_empty() {
                record.label = label.to_string();
            }
            if !name.is_empty() {
                record.name = name.to_string();
            }
            if created_ms > 0 {
                record.created_ms = created_ms;
            }
            return;
        }
        self.subagents.push(SubagentRecord {
            id: id.to_string(),
            label: label.to_string(),
            name: name.to_string(),
            created_ms,
        });
        cap(&mut self.subagents, MAX_SUBAGENTS);
    }

    fn push_task(&mut self, data: &Value) {
        let Some(task) = data.get("task").filter(|task| task.is_object()) else {
            return;
        };
        let Some(id) = non_empty(task, "id") else {
            return;
        };
        let revision = number(task, "revision").unwrap_or(0);
        if let Some(record) = self.tasks.iter_mut().find(|record| record.id == id) {
            if revision < record.revision {
                return;
            }
            record.revision = revision;
            if let Some(subject) = text_at(task, "subject") {
                record.subject = subject.to_string();
            }
            if let Some(status) = text_at(task, "status") {
                record.status = status.to_string();
            }
            record.owner = task_owner(task);
            if let Some(description) = text_at(task, "description") {
                record.description = description.to_string();
            }
            if let Some(name) = text_at(task, "ownerName") {
                record.owner_name = Some(name.to_string());
            }
            if let Some(blockers) = task_blockers(task) {
                record.blocked_by = blockers;
            }
            self.refresh_task_ready();
            return;
        }
        self.tasks.push(TaskRecord {
            id: id.to_string(),
            subject: text(task, "subject").to_string(),
            status: text(task, "status").to_string(),
            owner: task_owner(task),
            revision,
            description: text(task, "description").to_string(),
            owner_name: text_at(task, "ownerName").map(str::to_string),
            blocked_by: task_blockers(task).unwrap_or_default(),
            ready: false,
        });
        self.refresh_task_ready();
        cap(&mut self.tasks, MAX_TASKS);
    }

    /// Recompute ready flags: pending tasks whose blockers are all completed.
    fn refresh_task_ready(&mut self) {
        let statuses: Vec<(String, String)> = self.tasks.iter().map(|task| (task.id.clone(), task.status.clone())).collect();
        for task in &mut self.tasks {
            task.ready = task.status == "pending" && task.blocked_by.iter().all(|blocker| {
                statuses.iter().any(|(id, status)| id == blocker && status == "completed")
            });
        }
    }

    fn push_goal_change(&mut self, data: &Value) {
        let operation = text(data, "operation");
        if operation == "delete" || operation == "clear" {
            let target = data.get("goal").or_else(|| data.get("cleared"));
            if let Some(id) = target.and_then(|value| value.get("id")).and_then(Value::as_str) {
                self.goals.retain(|goal| goal.id != id);
            }
            return;
        }
        let Some(goal) = data.get("goal").filter(|goal| goal.is_object()) else {
            return;
        };
        let Some(id) = non_empty(goal, "id") else {
            return;
        };
        if let Some(record) = self.goals.iter_mut().find(|record| record.id == id) {
            if let Some(objective) = text_at(goal, "objective") {
                record.objective = objective.to_string();
            }
            if let Some(phase) = text_at(goal, "phase") {
                record.phase = phase.to_string();
            }
            if let Some(revision) = number(goal, "revision") {
                record.revision = revision;
            }
            record.blocked_reason = blocked_reason(goal);
            return;
        }
        self.goals.push(GoalRecord {
            id: id.to_string(),
            objective: text(goal, "objective").to_string(),
            phase: text(goal, "phase").to_string(),
            revision: number(goal, "revision").unwrap_or(0),
            blocked_reason: blocked_reason(goal),
        });
        cap(&mut self.goals, MAX_GOALS);
    }

    fn push_timeline(&mut self, time: u64, data: &Value) {
        let Some(report) = data.get("report").filter(|report| report.is_object()) else {
            return;
        };
        let Some(id) = non_empty(report, "id") else {
            return;
        };
        let summary = report
            .get("summary")
            .and_then(|summary| summary.get("progress"))
            .and_then(Value::as_array)
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(Value::as_str)
                    .take(MAX_TIMELINE_SUMMARY_LINES)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let start_ms = number(report, "start").unwrap_or(time);
        let entry = TimelineEntry {
            id: id.to_string(),
            level: to_u32(number(report, "level").unwrap_or(0)),
            start_ms,
            end_ms: number(report, "end").unwrap_or(start_ms),
            tools: to_u32(number(report, "toolCount").unwrap_or(0)),
            summary,
        };
        match self.timeline.iter_mut().find(|entry| entry.id == id) {
            Some(existing) => *existing = entry,
            None => {
                self.timeline.push(entry);
                cap(&mut self.timeline, MAX_TIMELINE);
            }
        }
    }
}

impl TurnRecord {
    fn step_pos(&self, step: u64) -> Option<usize> {
        self.steps.iter().position(|record| record.step == step)
    }
}
