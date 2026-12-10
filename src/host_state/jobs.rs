//! Background-job records from the SDK jobs methods, kept out of the capped
//! host_state.rs following the presets submodule pattern.

use serde_json::Value;

use crate::trajectory::JobRecord;

/// Live output accumulated for one observed job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobObservation {
    /// Observed job id.
    pub job_id: String,
    /// Concatenated chunk text in offset order.
    pub text: String,
    /// Resume offset for the next observe read.
    pub next: u64,
    /// Whether any part of the stream was lost to retention or a chunk gap.
    pub lossy: bool,
    /// Host error from the latest failed observe read, when shown in the panel.
    pub error: Option<String>,
}

/// Parse one `jobs/list` row; rows without an id are dropped.
fn job_row(row: &Value) -> Option<JobRecord> {
    let id = row.get("id")?.as_str()?;
    if id.is_empty() {
        return None;
    }
    let status = row.get("status").and_then(Value::as_str).unwrap_or_default().to_string();
    Some(JobRecord {
        id: id.to_string(),
        kind: row.get("kind").and_then(Value::as_str).unwrap_or_default().to_string(),
        label: row.get("label").and_then(Value::as_str).unwrap_or_default().to_string(),
        started_ms: row.get("startedAt").and_then(Value::as_u64).unwrap_or(0),
        finished_ms: row.get("finishedAt").and_then(Value::as_u64),
        ok: status == "completed",
        detail: row.get("detail").and_then(Value::as_str).unwrap_or_default().to_string(),
        status,
        exit_code: row.get("exitCode").and_then(Value::as_i64),
        progress: row.get("progress").and_then(Value::as_str).unwrap_or_default().to_string(),
        output_total: row.pointer("/output/total").and_then(Value::as_u64).unwrap_or(0),
    })
}

/// Parse the `jobs/list` result: the visible roster in registration order.
pub fn parse_jobs_list(value: &Value) -> Result<Vec<JobRecord>, String> {
    let rows = value
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or_else(|| "jobs/list returned no jobs array".to_string())?;
    Ok(rows.iter().filter_map(job_row).collect())
}

/// Parse one `jobs/observe` result onto the accumulated observation.
///
/// A result for the observed job appends its chunks; any other job starts a
/// fresh accumulation. A lossy read or a chunk gap marks the stream lossy.
pub fn parse_job_observe(value: &Value, prior: Option<&JobObservation>) -> Result<JobObservation, String> {
    let job = value.get("job").ok_or_else(|| "jobs/observe returned no job".to_string())?;
    let job_id = job
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "jobs/observe job has no id".to_string())?;
    let chunks = value
        .get("chunks")
        .and_then(Value::as_array)
        .ok_or_else(|| "jobs/observe returned no chunks array".to_string())?;
    let (mut text, mut lossy) = match prior.filter(|prior| prior.job_id == job_id) {
        Some(prior) => (prior.text.clone(), prior.lossy),
        None => (String::new(), false),
    };
    for chunk in chunks {
        if chunk.get("gapBefore").and_then(Value::as_bool).unwrap_or(false) {
            lossy = true;
        }
        text.push_str(chunk.get("text").and_then(Value::as_str).unwrap_or_default());
    }
    if value.get("lossy").and_then(Value::as_bool).unwrap_or(false) {
        lossy = true;
    }
    Ok(JobObservation {
        job_id: job_id.to_string(),
        text,
        next: value.get("next").and_then(Value::as_u64).unwrap_or(0),
        lossy,
        error: None,
    })
}

/// Overlay live roster rows on the session-log fold, by job id.
///
/// Folded order is registration order; a live row replaces the folded record
/// with the same id in place, and live-only rows (unowned jobs) append.
pub fn merge_jobs(folded: &[JobRecord], live: &[JobRecord]) -> Vec<JobRecord> {
    let mut merged = folded.to_vec();
    for row in live {
        match merged.iter_mut().find(|job| job.id == row.id) {
            Some(slot) => *slot = row.clone(),
            None => merged.push(row.clone()),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_list_rows_for_running_settled_and_unowned_jobs() {
        let jobs = parse_jobs_list(&json!({"jobs": [
            {"id": "bash-1", "kind": "bash", "label": "cargo test", "owner": "sess-1", "status": "running", "progress": "3/10", "startedAt": 1000, "output": {"total": 12, "earliest": 0}},
            {"id": "bash-2", "kind": "bash", "label": "cargo clippy", "status": "completed", "detail": "exit code: 0", "exitCode": 0, "startedAt": 500, "finishedAt": 1500, "output": {"total": 4, "earliest": 0}},
            {"kind": "bash", "label": "no id"},
        ]}))
        .expect("jobs parse");
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].status, "running");
        assert_eq!(jobs[0].progress, "3/10");
        assert_eq!(jobs[0].output_total, 12);
        assert!(jobs[1].ok);
        assert_eq!(jobs[1].finished_ms, Some(1500));
        assert_eq!(jobs[1].exit_code, Some(0));
    }

    #[test]
    fn list_without_a_jobs_array_is_an_error() {
        assert!(parse_jobs_list(&json!({})).is_err());
    }

    #[test]
    fn observe_appends_for_the_same_job_and_restarts_for_a_new_one() {
        let first = parse_job_observe(
            &json!({"job": {"id": "bash-1"}, "chunks": [{"at": 0, "text": "hello\n"}], "next": 6, "lossy": false}),
            None,
        )
        .expect("first observe");
        let second = parse_job_observe(
            &json!({"job": {"id": "bash-1"}, "chunks": [{"at": 6, "text": "world\n"}], "next": 12, "lossy": false}),
            Some(&first),
        )
        .expect("second observe");
        assert_eq!(second.text, "hello\nworld\n");
        assert_eq!(second.next, 12);
        let other = parse_job_observe(
            &json!({"job": {"id": "bash-2"}, "chunks": [{"at": 0, "text": "fresh\n"}], "next": 6, "lossy": true}),
            Some(&second),
        )
        .expect("other observe");
        assert_eq!(other.job_id, "bash-2");
        assert_eq!(other.text, "fresh\n");
        assert!(other.lossy);
    }

    #[test]
    fn chunk_gap_marks_the_stream_lossy() {
        let prior = JobObservation { job_id: "bash-1".into(), text: "a".into(), next: 1, lossy: false, error: None };
        let next_obs = parse_job_observe(
            &json!({"job": {"id": "bash-1"}, "chunks": [{"at": 9, "text": "b", "gapBefore": true}], "next": 10, "lossy": false}),
            Some(&prior),
        )
        .expect("gap observe");
        assert!(next_obs.lossy);
        assert_eq!(next_obs.text, "ab");
    }

    #[test]
    fn merge_replaces_folded_rows_in_place_and_appends_live_only_rows() {
        fn row(id: &str, label: &str, status: &str, output_total: u64) -> JobRecord {
            JobRecord { id: id.into(), kind: "bash".into(), label: label.into(), started_ms: 1, finished_ms: None, ok: false, detail: String::new(), status: status.into(), exit_code: None, progress: String::new(), output_total }
        }
        let folded = vec![row("bash-1", "old", "", 0), row("bash-2", "folded", "completed", 0)];
        let live = vec![row("bash-1", "live", "running", 9), row("bash-9", "unowned", "running", 0)];
        let merged = merge_jobs(&folded, &live);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].label, "live");
        assert_eq!(merged[0].output_total, 9);
        assert_eq!(merged[1].label, "folded");
        assert_eq!(merged[2].id, "bash-9");
    }
}
