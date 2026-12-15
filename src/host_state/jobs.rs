use serde_json::Value;

use crate::runtime::{bool_or, req_str, rows_req, str_or, u64_field, u64_or};

use crate::trajectory::JobRecord;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobObservation {
    pub job_id: String,
    pub text: String,
    pub next: u64,
    pub lossy: bool,
    pub error: Option<String>,
}

fn job_row(row: &Value) -> Option<JobRecord> {
    let id = req_str(row, "id")?;
    if id.is_empty() {
        return None;
    }
    let status = str_or(row, "status", "").to_string();
    Some(JobRecord {
        id,
        kind: str_or(row, "kind", "").to_string(),
        label: str_or(row, "label", "").to_string(),
        started_ms: u64_or(row, "startedAt", 0),
        finished_ms: u64_field(row, "finishedAt"),
        ok: status == "completed",
        detail: str_or(row, "detail", "").to_string(),
        status,
        exit_code: row.get("exitCode").and_then(Value::as_i64),
        progress: str_or(row, "progress", "").to_string(),
        output_total: row
            .pointer("/output/total")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    })
}

pub fn parse_jobs_list(value: &Value) -> Result<Vec<JobRecord>, String> {
    let rows = rows_req(value, "jobs", "jobs/list returned no jobs array")?;
    Ok(rows.iter().filter_map(job_row).collect())
}

pub fn parse_job_observe(
    value: &Value,
    prior: Option<&JobObservation>,
) -> Result<JobObservation, String> {
    let job = value
        .get("job")
        .ok_or_else(|| "jobs/observe returned no job".to_string())?;
    let job_id = req_str(job, "id").ok_or_else(|| "jobs/observe job has no id".to_string())?;
    let chunks = rows_req(value, "chunks", "jobs/observe returned no chunks array")?;
    let (mut text, mut lossy) = match prior.filter(|prior| prior.job_id == job_id) {
        Some(prior) => (prior.text.clone(), prior.lossy),
        None => (String::new(), false),
    };
    for chunk in chunks {
        if bool_or(chunk, "gapBefore", false) {
            lossy = true;
        }
        text.push_str(str_or(chunk, "text", ""));
    }
    if bool_or(value, "lossy", false) {
        lossy = true;
    }
    Ok(JobObservation {
        job_id,
        text,
        next: u64_or(value, "next", 0),
        lossy,
        error: None,
    })
}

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
        let prior = JobObservation {
            job_id: "bash-1".into(),
            text: "a".into(),
            next: 1,
            lossy: false,
            error: None,
        };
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
            JobRecord {
                id: id.into(),
                kind: "bash".into(),
                label: label.into(),
                started_ms: 1,
                finished_ms: None,
                ok: false,
                detail: String::new(),
                status: status.into(),
                exit_code: None,
                progress: String::new(),
                output_total,
            }
        }
        let folded = vec![
            row("bash-1", "old", "", 0),
            row("bash-2", "folded", "completed", 0),
        ];
        let live = vec![
            row("bash-1", "live", "running", 9),
            row("bash-9", "unowned", "running", 0),
        ];
        let merged = merge_jobs(&folded, &live);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[0].label, "live");
        assert_eq!(merged[0].output_total, 9);
        assert_eq!(merged[1].label, "folded");
        assert_eq!(merged[2].id, "bash-9");
    }
}
