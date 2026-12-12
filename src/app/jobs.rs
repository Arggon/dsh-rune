//! Background-job actions: live roster refetch, two-press kill, and output observation.

use super::App;

/// Roster, kill, and observation state for the environment panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobsState {
    /// In-flight jobs/list request id.
    pub list_request: Option<u64>,
    /// Session the last applied jobs/list belongs to.
    pub session: Option<String>,
    /// A jobs change landed while a list request was in flight; refetch when it lands.
    pub refresh_pending: bool,
    /// Live roster rows from the last applied jobs/list.
    pub live: Vec<crate::trajectory::JobRecord>,
    /// In-flight jobs/kill request id.
    pub kill_request: Option<u64>,
    /// Job the in-flight kill targets.
    pub kill_target: Option<String>,
    /// Job whose kill is armed for a confirming press.
    pub kill_armed: Option<String>,
    /// In-flight jobs/observe request id.
    pub observe_request: Option<u64>,
    /// Job the in-flight observe targets.
    pub observe_target: Option<String>,
    /// An output notice landed while an observe request was in flight; resume when it lands.
    pub observe_pending: bool,
    /// Output accumulated for the expanded job.
    pub observed: Option<crate::host_state::JobObservation>,
}

impl JobsState {
    /// Drop every live job record; called on a session switch.
    pub fn clear(&mut self) {
        *self = JobsState::default();
    }
}

impl App {
    /// Refetch the live roster for the current session when the runtime is ready.
    pub(super) fn request_jobs(&mut self) {
        if !self.phase.is_ready() || self.session.id.is_empty() {
            return;
        }
        if self.jobs.list_request.is_some() {
            self.jobs.refresh_pending = true;
            return;
        }
        let Some(bridge) = &self.bridge else { return };
        self.jobs.session = Some(self.session.id.clone());
        self.jobs.list_request = Some(bridge.jobs_list(&self.session.id));
    }

    /// A lifecycle commit landed; refetch the roster (in-flight reads refetch on landing).
    pub(super) fn invalidate_jobs(&mut self) {
        self.request_jobs();
    }

    /// Drop live job state; called when the displayed session changes.
    pub(super) fn clear_live_jobs(&mut self) {
        self.jobs.clear();
    }

    /// Toggle one job's output panel; expanding starts (or resumes) observation.
    pub fn toggle_job_output(&mut self, job_id: &str) {
        let key = format!("job-output-{job_id}");
        if self.expanded.remove(&key) {
            if self
                .jobs
                .observed
                .as_ref()
                .is_some_and(|obs| obs.job_id == job_id)
            {
                self.jobs.observed = None;
            }
            return;
        }
        self.expanded.insert(key);
        self.observe_job(job_id);
    }

    /// Resume output observation for the expanded job from its stored cursor.
    pub(super) fn observe_job(&mut self, job_id: &str) {
        if !self.phase.is_ready() || self.jobs.observe_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else { return };
        let session = if self.session.id.is_empty() {
            None
        } else {
            Some(self.session.id.as_str())
        };
        let from = self
            .jobs
            .observed
            .as_ref()
            .filter(|obs| obs.job_id == job_id)
            .map(|obs| obs.next);
        self.jobs.observe_request = Some(bridge.jobs_observe(session, job_id, from));
        self.jobs.observe_target = Some(job_id.to_string());
    }

    /// An output commit landed for the observed job; resume its read.
    pub(super) fn refresh_job_observe(&mut self) {
        let Some(job_id) = self.jobs.observed.as_ref().map(|obs| obs.job_id.clone()) else {
            return;
        };
        if self.jobs.observe_request.is_some() {
            self.jobs.observe_pending = true;
            return;
        }
        self.observe_job(&job_id);
    }

    /// Two-press kill: the first press arms, the confirming press sends jobs/kill.
    pub fn press_job_kill(&mut self, job_id: &str) {
        if self.jobs.kill_armed.as_deref() != Some(job_id) {
            self.jobs.kill_armed = Some(job_id.to_string());
            return;
        }
        self.jobs.kill_armed = None;
        if !self.phase.is_ready() || self.session.id.is_empty() || self.jobs.kill_request.is_some()
        {
            return;
        }
        let Some(bridge) = &self.bridge else { return };
        let session_id = self.session.id.clone();
        self.jobs.kill_request = Some(bridge.jobs_kill(&session_id, job_id));
        self.jobs.kill_target = Some(job_id.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_kill_needs_a_confirming_press() {
        let mut app = App::default();
        app.press_job_kill("bash-1");
        assert_eq!(app.jobs.kill_armed.as_deref(), Some("bash-1"));
        assert!(app.jobs.kill_request.is_none(), "first press only arms");
        app.press_job_kill("bash-2");
        assert_eq!(
            app.jobs.kill_armed.as_deref(),
            Some("bash-2"),
            "arming another job moves the arm"
        );
        app.press_job_kill("bash-2");
        assert!(app.jobs.kill_armed.is_none(), "confirming press disarms");
    }

    #[test]
    fn output_toggle_expands_without_a_bridge_and_collapse_clears() {
        let mut app = App::default();
        app.toggle_job_output("bash-1");
        assert!(app.expanded.contains("job-output-bash-1"));
        app.jobs.observed = Some(crate::host_state::JobObservation {
            job_id: "bash-1".into(),
            text: "hello\n".into(),
            next: 6,
            lossy: false,
            error: None,
        });
        app.toggle_job_output("bash-1");
        assert!(!app.expanded.contains("job-output-bash-1"));
        assert!(
            app.jobs.observed.is_none(),
            "collapse stops the observation"
        );
    }
}
