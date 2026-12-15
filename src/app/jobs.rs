use super::App;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JobsState {
    pub list_request: Option<u64>,
    pub session: Option<String>,
    pub refresh_pending: bool,
    pub live: Vec<crate::trajectory::JobRecord>,
    pub kill_request: Option<u64>,
    pub kill_target: Option<String>,
    pub kill_armed: Option<String>,
    pub observe_request: Option<u64>,
    pub observe_target: Option<String>,
    pub observe_pending: bool,
    pub observed: Option<crate::host_state::JobObservation>,
}

impl JobsState {
    pub fn clear(&mut self) {
        *self = JobsState::default();
    }
}

impl App {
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

    pub(super) fn invalidate_jobs(&mut self) {
        self.request_jobs();
    }

    pub(super) fn clear_live_jobs(&mut self) {
        self.jobs.clear();
    }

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
