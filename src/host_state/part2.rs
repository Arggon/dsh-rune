//! Wire records for the Part 2 SDK slices (schedule create, action-card
//! describe, official connector catalog, skill detail), kept out of the
//! capped host_state.rs following the presets submodule pattern.

use serde_json::Value;

use super::SdkScheduleTask;

/// Parse one schedule task row shared by catalog and create results.
fn schedule_row(row: &Value) -> Option<SdkScheduleTask> {
    let id = row.get("id")?.as_str()?;
    Some(SdkScheduleTask {
        id: id.to_string(),
        title: row.get("title").and_then(Value::as_str).unwrap_or_default().to_string(),
        prompt: row.get("prompt").and_then(Value::as_str).unwrap_or_default().to_string(),
        status: row.get("status").and_then(Value::as_str).unwrap_or("ended").to_string(),
        kind: row.get("kind").and_then(Value::as_str).unwrap_or("unknown").to_string(),
        scheduled_at: row.get("scheduledAt").and_then(Value::as_str).map(str::to_string),
        target: row.get("target").and_then(Value::as_str).map(str::to_string),
        updated_at: row.get("updatedAt").and_then(Value::as_str).map(str::to_string),
    })
}

/// Parse the `schedule/create` result: the created task.
pub fn parse_schedule_create(value: &Value) -> Result<SdkScheduleTask, String> {
    let task = value.get("task").ok_or_else(|| "schedule/create returned no task".to_string())?;
    schedule_row(task).ok_or_else(|| "schedule/create task has no id".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_schedule_create_task() {
        let value = json!({"task": {"id": "t9", "title": "Daily", "prompt": "p", "status": "active",
            "kind": "daily", "scheduledAt": "2026-01-01T09:00:00Z", "target": "new_once"}});
        let task = parse_schedule_create(&value).unwrap();
        assert_eq!(task.id, "t9");
        assert_eq!(task.kind, "daily");
        assert_eq!(task.target.as_deref(), Some("new_once"));
        assert!(parse_schedule_create(&json!({})).is_err());
    }
}
