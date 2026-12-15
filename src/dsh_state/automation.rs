use super::*;

pub fn read_automation(home: &Path) -> Vec<AutomationTask> {
    let Some(value) = read_state_file(&home.join("storages").join("schedule.json")) else {
        return Vec::new();
    };
    if !unit_matches(&value, "schedule", &[1, 2]) {
        return Vec::new();
    }
    let Some(tasks) = value
        .get("tables")
        .and_then(|tables| tables.get("tasks"))
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let mut automation: Vec<AutomationTask> = tasks
        .iter()
        .take(MAX_TASKS)
        .filter_map(|(key, task)| automation_task(key, task))
        .collect();
    automation.sort_by(|left, right| {
        status_rank(&left.status)
            .cmp(&status_rank(&right.status))
            .then_with(|| scheduled_order(&left.scheduled_at, &right.scheduled_at))
    });
    automation
}

pub(super) fn automation_task(key: &str, task: &Value) -> Option<AutomationTask> {
    let record = task.get("record")?;
    let id = record
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .unwrap_or(key);
    let kind = record.get("kind").and_then(Value::as_str)?;
    if !matches!(
        kind,
        "after" | "at" | "every" | "daily" | "weekly" | "cron" | "rrule"
    ) {
        return None;
    }
    let status = match task
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("active")
    {
        "active" => "active",
        "paused" => "paused",
        "inactive" | "ended" => "ended",
        _ => return None,
    };
    Some(AutomationTask {
        id: id.to_owned(),
        title: record
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        prompt: record
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        kind: kind.to_owned(),
        status: status.to_owned(),
        scheduled_at: instant(record.get("scheduledAt")),
        target: target_label(task)?,
        updated_at: instant(task.get("updatedAt")),
    })
}

pub(super) fn target_label(task: &Value) -> Option<String> {
    let Some(target) = task.get("target").and_then(Value::as_object) else {
        return Some(match task.get("sessionId").and_then(Value::as_str) {
            Some(session) => format!("Session {session}"),
            None => "New session once".to_owned(),
        });
    };
    match target.get("kind").and_then(Value::as_str)? {
        "session" => Some(match target.get("sessionId").and_then(Value::as_str) {
            Some(session) => format!("Session {session}"),
            None => "Session".to_owned(),
        }),
        "new_once" => Some("New session once".to_owned()),
        "new" => Some("New session each run".to_owned()),
        _ => None,
    }
}

pub(super) fn instant(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|instant| !instant.is_empty())
        .map(str::to_owned)
}

pub(super) fn status_rank(status: &str) -> u8 {
    match status {
        "active" => 0,
        "paused" => 1,
        _ => 2,
    }
}

pub(super) fn scheduled_order(left: &Option<String>, right: &Option<String>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => left.cmp(right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
