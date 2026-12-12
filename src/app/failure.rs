//! Diagnostics state transitions: failure-phase entry, the redacted
//! report payload, and the once-per-failure fatal report file.

use rune::Tx;

use super::App;
use super::types::RuntimePhase;

impl App {
    /// Enter the failed phase, writing the fatal report file once for
    /// this failure; a repeat transition keeps the first report.
    pub(super) fn enter_failed_phase(&mut self, message: String, tx: &mut Tx) {
        self.set_failed_phase(message);
        tx.instant();
    }

    /// Same transition for setup-path callers that hold no Tx.
    pub(super) fn enter_failed_phase_silent(&mut self, message: String) {
        self.set_failed_phase(message);
    }

    fn set_failed_phase(&mut self, message: String) {
        let already = matches!(self.phase, RuntimePhase::Failed { .. });
        // Redact once at entry so every surface (banner, Runtime page,
        // diagnostics) shows the same safe text.
        let message = crate::diagnostics::bounded_tail(&crate::diagnostics::redact(&message));
        self.phase = RuntimePhase::Failed { message };
        if !already && !self.failure_report_written && !crate::entry::is_headless_run() {
            self.failure_report_written = true;
            let body = self.fatal_report_body();
            let ms = super::analytics::now_ms();
            if let Err(error) = crate::diagnostics::write_fatal_report(ms, "runtime", &body) {
                self.failure_report_written = false;
                eprintln!("diagnostics report write failed: {error}");
            }
        }
    }

    /// Clear the written-once guard when a new runtime begins.
    pub(super) fn clear_failure_report(&mut self) {
        self.failure_report_written = false;
    }

    /// Human-readable fatal report body: bounded and redacted.
    pub(super) fn fatal_report_body(&self) -> String {
        let ms = super::analytics::now_ms();
        let phase = match &self.phase {
            RuntimePhase::Idle => "idle",
            RuntimePhase::Starting => "starting",
            RuntimePhase::Ready => "ready",
            RuntimePhase::Failed { .. } => "failed",
        };
        let runtime_error = match &self.phase {
            RuntimePhase::Failed { message } => {
                crate::diagnostics::bounded_tail(&crate::diagnostics::redact(message))
            }
            _ => String::new(),
        };
        let stderr =
            crate::diagnostics::bounded_tail(&crate::diagnostics::redact(&self.stderr_tail));
        format!(
            "DSH Rune fatal report\ntime: {}\napp: DSH Rune {}\nphase: {phase}\nprovider: {}\nmodel: {}\nrepository: {}\ndshHome: {}\nruntimeError: {runtime_error}\nstderrTail:\n{stderr}\n",
            crate::diagnostics::fmt_utc(ms),
            env!("CARGO_PKG_VERSION"),
            self.config.provider,
            self.config.model,
            self.config.repo_root.display(),
            crate::history::home()
                .map(|home| home.display().to_string())
                .unwrap_or_default()
        )
    }
}
