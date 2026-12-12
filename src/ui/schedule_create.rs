//! Pure draft-to-wire mapping for the structured schedule-create dialog.
//!
//! The dialog collects a timing kind plus kind-specific text fields and a
//! target kind; these builders turn that draft into the schedule/create
//! params or the first validation error, without touching App state.

use serde_json::{Value, json};

/// Timing kinds the dialog offers, in display order (wire kind, label).
pub fn timing_kinds() -> [(&'static str, &'static str); 7] {
    [
        ("at", crate::t!("schedule_create.timing_at")),
        ("after", crate::t!("schedule_create.timing_after")),
        ("every", crate::t!("schedule_create.timing_every")),
        ("daily", crate::t!("schedule_create.timing_daily")),
        ("weekly", crate::t!("schedule_create.timing_weekly")),
        ("cron", crate::t!("schedule_create.timing_cron")),
        ("rrule", crate::t!("schedule_create.timing_rrule")),
    ]
}

/// Target kinds the dialog offers, in display order (wire kind, label).
pub fn target_kinds() -> [(&'static str, &'static str); 3] {
    [
        ("new_once", crate::t!("schedule_create.target_new_once")),
        ("new", crate::t!("schedule_create.target_new")),
        ("session", crate::t!("schedule_create.target_session")),
    ]
}

/// Placeholder describing what the timing value field expects for one kind.
pub fn timing_hint(kind: &str) -> &'static str {
    match kind {
        "at" => crate::t!("schedule_create.hint_at"),
        "after" => crate::t!("schedule_create.hint_after"),
        "every" => crate::t!("schedule_create.hint_every"),
        "daily" | "weekly" => crate::t!("schedule_create.hint_daily_weekly"),
        "cron" => crate::t!("schedule_create.hint_cron"),
        _ => crate::t!("schedule_create.hint_rrule"),
    }
}

fn zone_or_utc(zone: &str) -> &str {
    let zone = zone.trim();
    if zone.is_empty() { "UTC" } else { zone }
}

/// Normalize a daily/weekly clock field: HH:MM gains :00 seconds.
fn clock(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(crate::t!("schedule_create.error_time_required").to_string());
    }
    if value.len() == 5 {
        return Ok(format!("{value}:00"));
    }
    Ok(value.to_string())
}

fn positive_seconds(value: &str, field: &str) -> Result<u64, String> {
    match value.trim().parse::<u64>() {
        Ok(seconds) if seconds > 0 => Ok(seconds),
        _ => Err(crate::t!(
            "schedule_create.error_positive_seconds",
            field = field
        )),
    }
}

fn weekdays(text: &str) -> Result<Vec<u64>, String> {
    let parts: Vec<&str> = text
        .split(',')
        .filter(|part| !part.trim().is_empty())
        .collect();
    let days: Result<Vec<u64>, _> = parts
        .iter()
        .map(|part| part.trim().parse::<u64>())
        .collect();
    match days {
        Ok(days) if !days.is_empty() && days.iter().all(|day| (1..=7).contains(day)) => Ok(days),
        _ => Err(crate::t!("schedule_create.error_weekdays").to_string()),
    }
}

/// Build the wire timing object for one dialog draft.
pub fn build_timing(
    kind: &str,
    value: &str,
    zone: &str,
    weekday_text: &str,
) -> Result<Value, String> {
    match kind {
        "after" => Ok(
            json!({"kind": "after", "after_seconds": positive_seconds(value, crate::t!("schedule_create.field_after_delay"))?}),
        ),
        "at" => {
            let at = value.trim();
            if at.is_empty() {
                return Err(crate::t!("schedule_create.error_at_required").to_string());
            }
            Ok(json!({"kind": "at", "at": at}))
        }
        "every" => Ok(
            json!({"kind": "every", "every_seconds": positive_seconds(value, crate::t!("schedule_create.field_every_interval"))?}),
        ),
        "daily" => Ok(
            json!({"kind": "daily", "daily": {"time": clock(value)?, "time_zone": zone_or_utc(zone)}}),
        ),
        "weekly" => Ok(json!({"kind": "weekly", "weekly": {
            "time": clock(value)?, "time_zone": zone_or_utc(zone), "weekdays": weekdays(weekday_text)?,
        }})),
        "cron" => {
            let expression = value.trim();
            if expression.is_empty() {
                return Err(crate::t!("schedule_create.error_cron_required").to_string());
            }
            Ok(
                json!({"kind": "cron", "cron": {"expression": expression, "time_zone": zone_or_utc(zone)}}),
            )
        }
        "rrule" => {
            let rrule = value.trim();
            if rrule.is_empty() {
                return Err(crate::t!("schedule_create.error_rrule_required").to_string());
            }
            Ok(json!({"kind": "rrule", "rrule": rrule}))
        }
        _ => Err(crate::t!(
            "schedule_create.error_unknown_timing",
            kind = kind
        )),
    }
}

/// Build the wire target object for one dialog draft.
pub fn build_target(kind: &str, session_id: &str) -> Result<Value, String> {
    match kind {
        "new_once" => Ok(json!({"kind": "new_once"})),
        "new" => Ok(json!({"kind": "new"})),
        "session" => {
            let session_id = session_id.trim();
            if session_id.is_empty() {
                return Err(crate::t!("schedule_create.error_session_required").to_string());
            }
            Ok(json!({"kind": "session", "sessionId": session_id}))
        }
        _ => Err(crate::t!(
            "schedule_create.error_unknown_target",
            kind = kind
        )),
    }
}

/// Build the full schedule/create params object, validating title and prompt.
pub fn build_create_params(
    title: &str,
    prompt: &str,
    timing: Value,
    target: Value,
) -> Result<Value, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err(crate::t!("schedule_create.error_title_required").to_string());
    }
    if prompt.trim().is_empty() {
        return Err(crate::t!("schedule_create.error_prompt_required").to_string());
    }
    Ok(json!({
        "title": title,
        "prompt": prompt.trim(),
        "timing": timing,
        "target": target,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_every_timing_kind() {
        assert_eq!(
            build_timing("after", "3600", "", "").unwrap(),
            json!({"kind": "after", "after_seconds": 3600})
        );
        assert_eq!(
            build_timing("at", "2026-12-10T09:00:00Z", "", "").unwrap(),
            json!({"kind": "at", "at": "2026-12-10T09:00:00Z"})
        );
        assert_eq!(
            build_timing("every", "600", "", "").unwrap(),
            json!({"kind": "every", "every_seconds": 600})
        );
        assert_eq!(
            build_timing("daily", "09:00", "UTC", "").unwrap(),
            json!({"kind": "daily", "daily": {"time": "09:00:00", "time_zone": "UTC"}})
        );
        assert_eq!(
            build_timing("daily", "09:00:30", "", "").unwrap()["daily"]["time_zone"],
            json!("UTC")
        );
        assert_eq!(
            build_timing("weekly", "16:00", "Europe/Berlin", "1, 5").unwrap(),
            json!({"kind": "weekly", "weekly": {"time": "16:00:00", "time_zone": "Europe/Berlin", "weekdays": [1, 5]}})
        );
        assert_eq!(
            build_timing("cron", "0 9 * * *", "UTC", "").unwrap(),
            json!({"kind": "cron", "cron": {"expression": "0 9 * * *", "time_zone": "UTC"}})
        );
        assert_eq!(
            build_timing("rrule", "DTSTART:x", "", "").unwrap(),
            json!({"kind": "rrule", "rrule": "DTSTART:x"})
        );
    }

    #[test]
    fn rejects_invalid_drafts() {
        assert!(build_timing("after", "0", "", "").is_err());
        assert!(build_timing("every", "abc", "", "").is_err());
        assert!(build_timing("at", " ", "", "").is_err());
        assert!(build_timing("daily", "", "UTC", "").is_err());
        assert!(build_timing("weekly", "09:00", "UTC", "8").is_err());
        assert!(build_timing("weekly", "09:00", "UTC", "").is_err());
        assert!(build_timing("cron", "", "UTC", "").is_err());
        assert!(build_timing("monthly", "x", "", "").is_err());
        assert!(build_target("session", " ").is_err());
        assert!(build_target("folder", "s1").is_err());
        let timing = build_timing("every", "60", "", "").unwrap();
        let target = build_target("new_once", "").unwrap();
        assert!(build_create_params(" ", "p", timing.clone(), target.clone()).is_err());
        assert!(build_create_params("t", " ", timing, target).is_err());
    }

    #[test]
    fn builds_targets_and_params() {
        assert_eq!(build_target("new", "").unwrap(), json!({"kind": "new"}));
        assert_eq!(
            build_target("session", "sess-1").unwrap(),
            json!({"kind": "session", "sessionId": "sess-1"})
        );
        let params = build_create_params(
            "T",
            "P",
            json!({"kind": "every", "every_seconds": 60}),
            json!({"kind": "new_once"}),
        )
        .unwrap();
        assert_eq!(params["title"], json!("T"));
        assert_eq!(params["target"]["kind"], json!("new_once"));
    }
}
