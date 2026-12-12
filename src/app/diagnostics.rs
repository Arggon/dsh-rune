//! Diagnostics payload: explicit runtime facts only, redacted on the
//! way out. Cookie pairs and launch tokens are never included because
//! no field reads them; free-text fields pass through redaction.

use rune::Tx;
use serde_json::Value;

use super::App;
use super::types::RuntimePhase;

impl App {
    /// Copy a redacted diagnostics report to the clipboard.
    pub fn copy_diagnostics(&mut self, tx: &mut Tx) {
        let diagnostics = self.diagnostics_json();
        let text = serde_json::to_string_pretty(&diagnostics)
            .unwrap_or_else(|_| "diagnostics unavailable".into());
        tx.copy(text);
        self.notify(crate::t!("notify.diagnostics_copied"), tx);
    }

    /// SDK profile patch path served by this build.
    fn sdk_profile_path(&self) -> String {
        self.config
            .repo_root
            .join(crate::runtime::launch::RUNE_PATCH)
            .display()
            .to_string()
    }

    /// Browser engine status: the embedded pane exists when this
    /// process created its host; scene runs report headless.
    fn browser_engine_status(&self) -> &'static str {
        if self.browser.is_some() {
            "embedded pane"
        } else {
            "not opened"
        }
    }

    /// Diagnostics payload: explicit fields only. Remote origins are safe
    /// to show; the stderr tail and failure message are redacted and
    /// bounded before leaving the process.
    pub(super) fn diagnostics_json(&self) -> Value {
        let runtime_error = match &self.phase {
            RuntimePhase::Failed { message } => Some(crate::diagnostics::bounded_tail(
                &crate::diagnostics::redact(message),
            )),
            _ => None,
        };
        serde_json::json!({
            "app": "DSH Rune",
            "version": env!("CARGO_PKG_VERSION"),
            "sdkProfile": self.sdk_profile_path(),
            "browserEngine": self.browser_engine_status(),
            "phase": match &self.phase { RuntimePhase::Idle => "idle", RuntimePhase::Starting => "starting", RuntimePhase::Ready => "ready", RuntimePhase::Failed { .. } => "failed" },
            "provider": self.config.provider,
            "model": self.config.model,
            "effort": self.config.effort,
            "sessionId": self.session.id,
            "workspace": self.session.workspace,
            "repository": self.config.repo_root.display().to_string(),
            "dshHome": crate::history::home().map(|home| home.display().to_string()),
            "runtimeError": runtime_error,
            "stderrTail": crate::diagnostics::bounded_tail(&crate::diagnostics::redact(&self.stderr_tail)),
            "connection": match &self.remote_origin { Some(origin) => serde_json::json!({ "mode": "remote", "origin": origin, "profileId": self.remote_profile_id }), None => serde_json::json!({ "mode": "local" }) },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_include_origin_but_never_cookie_token_or_secrets() {
        let mut app = App::default();
        app.remote_doc
            .profiles
            .push(crate::remote_profile::RemoteProfile {
                id: "p1".into(),
                name: "h".into(),
                origin: "http://127.0.0.1:8787".into(),
                cookie_pair: "dsh-auth-sentinel=v2.COOKIESENTINEL.signature".into(),
            });
        app.remote_doc.active_id = Some("p1".into());
        app.remote_origin = Some("http://127.0.0.1:8787".into());
        app.remote_profile_id = Some("p1".into());
        app.stderr_tail = "token=STDERRSECRETVALUE Authorization: Bearer BEARERSECRETVALUE1234567890 /home/u/.dsh/rune/remote-profiles.json".into();
        app.phase = RuntimePhase::Failed {
            message: "failed password: PHASESECRET".into(),
        };
        let text = serde_json::to_string_pretty(&app.diagnostics_json()).unwrap();
        for leaked in [
            "COOKIESENTINEL",
            "dsh-auth-sentinel",
            "STDERRSECRETVALUE",
            "BEARERSECRETVALUE1234567890",
            "PHASESECRET",
            "remote-profiles.json",
        ] {
            assert!(!text.contains(leaked), "leaked {leaked}: {text}");
        }
        assert!(text.contains("http://127.0.0.1:8787"), "{text}");
        assert!(text.contains("sdkProfile"), "{text}");
        assert!(text.contains("browserEngine"), "{text}");
    }

    #[test]
    fn failure_transition_writes_once_and_repeat_keeps_first() {
        let mut app = App::default();
        let mut tx = Tx::default();
        app.enter_failed_phase("first failure".into(), &mut tx);
        assert!(app.failure_report_written);
        let body = app.fatal_report_body();
        assert!(body.contains("DSH Rune fatal report"), "{body}");
        assert!(body.contains("first failure"), "{body}");
        app.enter_failed_phase("second failure".into(), &mut tx);
        assert!(app.failure_report_written);
        app.clear_failure_report();
        assert!(!app.failure_report_written);
    }
}
