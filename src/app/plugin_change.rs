//! Plugin change actions: install/remove through the SDK manager or
//! the profile CLI fallback, with failure retention in the dialog.
//!
//! Installs first read the manager's spec inspection, then run under a
//! caller request id so progress, cancellation, pending build approvals,
//! and lost-reply recovery are all named operations on that id.

#[allow(unused_imports)]
use std::sync::mpsc;

use rune::Tx;
use serde_json::Value;

use super::App;
use super::types::*;

/// What the plugin manager's spec check answered for one package field value.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginInspection {
    /// Spec text the inspection was read for.
    pub spec: String,
    /// Whether the spec names an installable bundle package.
    pub accepted: bool,
    /// Package name the spec names, when known before install.
    pub name: Option<String>,
    /// Package version the spec names, when known before install.
    pub version: Option<String>,
    /// Form the spec takes (registry, path, git, or tarball), when accepted.
    pub kind: Option<String>,
    /// Refusal problem code, when refused.
    pub problem: Option<String>,
    /// Refusal reason text, when refused.
    pub reason: Option<String>,
}

/// Install-dialog inspection, progress, and approval state.
#[derive(Debug, Default)]
pub struct PluginInstallUi {
    /// Latest spec inspection, matched against the field text before reuse.
    pub inspection: Option<PluginInspection>,
    /// In-flight `plugins/inspect` request id.
    pub inspect_request: Option<u64>,
    /// Request ids cancelled locally whose late responses must be dropped.
    pub dropped_requests: Vec<u64>,
    /// In-flight `plugins/wait-install` recovery request id.
    pub wait_request: Option<u64>,
    /// In-flight `plugins/cancel-install` request id.
    pub cancel_request: Option<u64>,
    /// Install error retained while a wait recovery is in flight.
    pub wait_fallback_error: Option<String>,
    /// Request id the active installation started with.
    pub active_request_id: Option<String>,
    /// Pending build approvals the user confirmed for the next attempt.
    pub approved_builds: Vec<String>,
    /// Build approvals an install result still needs from the user.
    pub pending_builds: Vec<String>,
    /// Latest Host phase of the active installation.
    pub progress_phase: Option<String>,
    /// Latest registry attempt (one-based index, total asked).
    pub progress_attempt: Option<(u64, u64)>,
    /// Counter naming each installation this session starts.
    pub install_seq: u64,
}

impl PluginInstallUi {
    /// Whether an accepted inspection covers this exact spec text.
    pub fn accepted_for(&self, spec: &str) -> bool {
        self.inspection
            .as_ref()
            .is_some_and(|inspection| inspection.accepted && inspection.spec == spec)
    }
}

/// Parse one `plugins/inspect` result value for the submitted spec.
pub fn parse_plugin_inspection(spec: &str, value: &Value) -> PluginInspection {
    let inspection = value.get("inspection").unwrap_or(value);
    let text = |field: &str| {
        inspection
            .get(field)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    PluginInspection {
        spec: spec.to_string(),
        accepted: inspection.get("status").and_then(Value::as_str) == Some("accepted"),
        name: text("name"),
        version: text("version"),
        kind: text("kind"),
        problem: text("problem"),
        reason: text("reason"),
    }
}

/// Pending build approvals one install result carries (empty when none).
pub fn pending_builds_of(value: &Value) -> Vec<String> {
    value
        .get("pendingBuilds")
        .and_then(Value::as_array)
        .map(|builds| {
            builds
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Record one install progress notice when it names the active installation.
pub fn record_install_progress(
    ui: &mut PluginInstallUi,
    request_id: &str,
    phase: &str,
    attempt_index: Option<u64>,
    attempt_total: Option<u64>,
) -> bool {
    if ui.active_request_id.as_deref() != Some(request_id) {
        return false;
    }
    ui.progress_phase = Some(phase.to_string());
    ui.progress_attempt = match (attempt_index, attempt_total) {
        (Some(index), Some(total)) => Some((index, total)),
        _ => None,
    };
    true
}

impl App {
    /// Record one `plugins.install-state` notice for the active install.
    pub fn note_plugin_install_progress(
        &mut self,
        request_id: &str,
        phase: &str,
        attempt_index: Option<u64>,
        attempt_total: Option<u64>,
    ) -> bool {
        record_install_progress(
            &mut self.plugin_install_ui,
            request_id,
            phase,
            attempt_index,
            attempt_total,
        )
    }

    pub fn change_plugin(
        &mut self,
        action: crate::dsh_state::PluginAction,
        package: String,
        tx: &mut Tx,
    ) {
        if package.trim().is_empty() {
            self.notify(crate::t!("notify.enter_package_first"), tx);
            return;
        }
        self.plugin_failure = None;
        if self.phase.is_ready()
            && let Some(bridge) = &self.bridge
        {
            let inspecting = action == crate::dsh_state::PluginAction::Add
                && !self.plugin_install_ui.accepted_for(&package);
            let request = if inspecting {
                bridge.inspect_plugin(&package)
            } else if action == crate::dsh_state::PluginAction::Add {
                self.plugin_install_ui.install_seq += 1;
                let request_id = format!("rune-install-{}", self.plugin_install_ui.install_seq);
                let approved = std::mem::take(&mut self.plugin_install_ui.approved_builds);
                self.plugin_install_ui.active_request_id = Some(request_id.clone());
                self.plugin_install_ui.progress_phase = None;
                self.plugin_install_ui.progress_attempt = None;
                bridge.install_plugin(
                    &package,
                    self.plugin_enabled_choice,
                    Some(&request_id),
                    &approved,
                )
            } else {
                bridge.remove_plugin(&package)
            };
            if inspecting {
                self.plugin_install_ui.inspect_request = Some(request);
            } else if action == crate::dsh_state::PluginAction::Add {
                self.plugin_install_request = Some(request);
            } else {
                self.plugin_remove_request = Some(request);
            }
            self.panel_busy = true;
            self.plugin_busy = Some(package);
            return;
        }
        let (Some(tx_panel), Some(wake)) = (self.panel_tx.clone(), self.wake.clone()) else {
            self.notify(crate::t!("notify.panel_channel_not_ready"), tx);
            return;
        };
        let repo_root = self.config.repo_root.clone();
        self.panel_busy = true;
        self.plugin_busy = Some(package.clone());
        let _ = std::thread::Builder::new()
            .name("dsh-plugin-change".into())
            .spawn(move || {
                let result = crate::dsh_state::change_plugin(&repo_root, "sdk", action, &package);
                let _ = tx_panel.send(PanelEvent::PluginFinished {
                    action,
                    package,
                    result,
                });
                wake();
            });
    }

    /// Cancel an in-flight inspection locally: the response, when it lands,
    /// no longer matches `inspect_request` and is dropped by the bridge fold.
    pub fn cancel_plugin_inspection(&mut self) {
        if let Some(id) = self.plugin_install_ui.inspect_request.take() {
            self.plugin_install_ui.dropped_requests.push(id);
            self.plugin_busy = None;
            self.panel_busy = false;
        }
    }

    /// Fold one plugin-change response family: inspect, wait recovery,
    /// cancel acknowledgement, and the install/remove call itself.
    /// Returns true when the response belonged to this family.
    pub(super) fn fold_plugin_change_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> bool {
        if let Some(position) = self
            .plugin_install_ui
            .dropped_requests
            .iter()
            .position(|dropped| *dropped == id)
        {
            self.plugin_install_ui.dropped_requests.remove(position);
            return true;
        }
        if Some(id) == self.plugin_install_ui.inspect_request {
            self.plugin_install_ui.inspect_request = None;
            let package = self.plugin_busy.clone().unwrap_or_default();
            match result {
                Ok(value) => {
                    let inspection = parse_plugin_inspection(&package, &value);
                    let accepted = inspection.accepted;
                    let reason = inspection.reason.clone().unwrap_or_default();
                    self.plugin_install_ui.inspection = Some(inspection);
                    if accepted {
                        self.change_plugin(crate::dsh_state::PluginAction::Add, package, tx);
                    } else {
                        self.plugin_busy = None;
                        self.panel_busy = false;
                        self.fail_plugin_change(
                            crate::dsh_state::PluginAction::Add,
                            if reason.is_empty() {
                                crate::t!("dialogs.install_plugin.inspect_refused").to_string()
                            } else {
                                reason
                            },
                        );
                    }
                }
                Err(error) => {
                    self.plugin_busy = None;
                    self.panel_busy = false;
                    self.fail_plugin_change(crate::dsh_state::PluginAction::Add, error.to_string());
                }
            }
            return true;
        }
        if Some(id) == self.plugin_install_ui.wait_request {
            self.plugin_install_ui.wait_request = None;
            self.plugin_install_request = None;
            self.plugin_busy = None;
            self.panel_busy = false;
            let fallback = self
                .plugin_install_ui
                .wait_fallback_error
                .take()
                .unwrap_or_default();
            let recovered = match result {
                Ok(value) => value
                    .get("result")
                    .filter(|result| !result.is_null())
                    .cloned(),
                Err(_) => None,
            };
            match recovered {
                Some(value) => self.plugin_installed_outcome(true, &value, tx),
                None => {
                    self.track_install_result("", false, Some(&fallback), 0);
                    self.fail_plugin_change(crate::dsh_state::PluginAction::Add, fallback);
                }
            }
            return true;
        }
        if Some(id) == self.plugin_install_ui.cancel_request {
            self.plugin_install_ui.cancel_request = None;
            return true;
        }
        if Some(id) == self.plugin_install_request || Some(id) == self.plugin_remove_request {
            let installed = Some(id) == self.plugin_install_request;
            if installed {
                self.plugin_install_request = None;
            } else {
                self.plugin_remove_request = None;
            }
            let package = self.plugin_busy.clone();
            self.plugin_busy = None;
            self.panel_busy = false;
            match result {
                Ok(value) => self.plugin_installed_outcome(installed, &value, tx),
                Err(error) => {
                    if installed
                        && let Some(request_id) = self.plugin_install_ui.active_request_id.clone()
                        && let Some(bridge) = &self.bridge
                    {
                        self.plugin_install_ui.wait_request =
                            Some(bridge.wait_for_install(&request_id));
                        self.plugin_install_ui.wait_fallback_error = Some(error.to_string());
                        self.plugin_busy = package;
                        self.panel_busy = true;
                        return true;
                    }
                    self.track_install_result("", false, Some(&error.to_string()), 0);
                    self.fail_plugin_change(
                        if installed {
                            crate::dsh_state::PluginAction::Add
                        } else {
                            crate::dsh_state::PluginAction::Remove
                        },
                        error.to_string(),
                    );
                    self.notify(crate::t!("notify.error.plugin_change", error = error), tx);
                }
            }
            return true;
        }
        false
    }

    /// Fold one settled install/remove outcome value.
    /// Successful removals and installs notify, refresh, and restart;
    /// pending build approvals keep the dialog open for approval instead.
    pub(super) fn plugin_installed_outcome(&mut self, installed: bool, value: &Value, tx: &mut Tx) {
        self.plugin_install_ui.active_request_id = None;
        self.plugin_install_ui.progress_phase = None;
        self.plugin_install_ui.progress_attempt = None;
        let application = value
            .get("application")
            .and_then(Value::as_str)
            .unwrap_or(crate::t!("notify.applied"))
            .to_string();
        if installed && application == "cancelled" {
            self.plugin_install_ui.pending_builds.clear();
            self.plugin_failure = None;
            self.overlay = Overlay::None;
            self.notify(crate::t!("notify.plugin_install_cancelled"), tx);
            return;
        }
        if installed {
            let pending = pending_builds_of(value);
            if !pending.is_empty() {
                self.plugin_install_ui.pending_builds = pending;
                self.plugin_failure = None;
                self.plugin_busy = None;
                self.panel_busy = false;
                self.notify(crate::t!("notify.plugin_install_pending_builds"), tx);
                return;
            }
        }
        if application == "failed" || value.get("error").is_some() {
            let code = value
                .pointer("/error/code")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let detail = if code == "stop-profile" {
                let name = value
                    .get("bundle")
                    .and_then(Value::as_str)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| self.plugin_field.text.trim().to_string());
                crate::t!("dialogs.install_plugin.stop_profile_note", name = name)
            } else {
                value
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .filter(|message| !message.is_empty())
                    .map(str::to_string)
                    .or_else(|| (!code.is_empty()).then(|| code.clone()))
                    .unwrap_or_else(|| "failed".to_string())
            };
            self.plugin_busy = None;
            self.panel_busy = false;
            self.track_install_result("", false, Some(&detail), 0);
            self.fail_plugin_change(
                if installed {
                    crate::dsh_state::PluginAction::Add
                } else {
                    crate::dsh_state::PluginAction::Remove
                },
                detail.clone(),
            );
            self.notify(crate::t!("notify.error.plugin_change", error = detail), tx);
            return;
        }
        self.plugin_failure = None;
        self.plugin_confirm_remove = false;
        self.overlay = Overlay::None;
        let bundle = value
            .get("bundle")
            .and_then(Value::as_str)
            .unwrap_or_default();
        self.notify(
            if installed {
                crate::t!(
                    "notify.bundle_installed",
                    bundle = bundle,
                    application = application.as_str()
                )
            } else {
                crate::t!("notify.bundle_removed", application = application.as_str())
            },
            tx,
        );
        self.track_install_result(bundle, true, None, 0);
        self.request_host_state();
        self.refresh_panels();
        self.restart_runtime(tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_accepted_and_refused_inspections() {
        let accepted = parse_plugin_inspection(
            "pkg-a",
            &json!({"inspection": {"status": "accepted", "kind": "registry", "name": "pkg-a", "version": "1.2.3", "bundle": true, "registry": null}}),
        );
        assert!(accepted.accepted);
        assert_eq!(accepted.name.as_deref(), Some("pkg-a"));
        assert_eq!(accepted.version.as_deref(), Some("1.2.3"));
        let refused = parse_plugin_inspection(
            "pkg-b",
            &json!({"inspection": {"status": "refused", "problem": "not-a-bundle", "reason": "pkg-b declares no dsh.bundle"}}),
        );
        assert!(!refused.accepted);
        assert_eq!(refused.problem.as_deref(), Some("not-a-bundle"));
        assert_eq!(
            refused.reason.as_deref(),
            Some("pkg-b declares no dsh.bundle")
        );
    }

    #[test]
    fn pending_builds_are_read_from_the_result() {
        assert_eq!(
            pending_builds_of(&json!({"pendingBuilds": ["esbuild", "sharp"]})),
            vec!["esbuild".to_string(), "sharp".to_string()]
        );
        assert!(pending_builds_of(&json!({"application": "applied"})).is_empty());
    }

    #[test]
    fn failed_outcome_with_pending_builds_offers_approval_not_failure() {
        let mut app = App {
            overlay: Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add,
            },
            plugin_busy: Some("probe-bundle".to_string()),
            panel_busy: true,
            ..App::default()
        };
        let mut tx = Tx::default();
        app.plugin_installed_outcome(
            true,
            &json!({"changed": false, "application": "failed", "error": {"code": "operation-error", "message": "ignored builds"}, "pendingBuilds": ["esbuild@0.25.12"]}),
            &mut tx,
        );
        assert_eq!(
            app.plugin_install_ui.pending_builds,
            vec!["esbuild@0.25.12".to_string()]
        );
        assert_eq!(app.plugin_failure, None);
        assert!(matches!(app.overlay, Overlay::InstallPlugin { .. }));
        assert_eq!(app.plugin_busy, None);
        assert!(!app.panel_busy);
    }

    #[test]
    fn stop_profile_failure_shows_actionable_guidance() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let mut app = App {
            overlay: Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Remove,
            },
            plugin_busy: Some("@deepseek-ai/dsh-linear".to_string()),
            plugin_field: rune::TextEdit::new("@deepseek-ai/dsh-linear"),
            ..App::default()
        };
        let mut tx = Tx::default();
        app.plugin_installed_outcome(
            false,
            &json!({"changed": false, "application": "failed", "error": {"code": "stop-profile"}}),
            &mut tx,
        );
        let failure = app.plugin_failure.clone().unwrap_or_default();
        assert!(
            failure.contains("stop"),
            "guidance names the stop step: {failure}"
        );
        assert!(
            failure.contains("dsh plugin --profile sdk remove @deepseek-ai/dsh-linear"),
            "guidance carries the exact command: {failure}"
        );
        assert!(matches!(app.overlay, Overlay::InstallPlugin { .. }));
        crate::i18n::set_locale("");
    }

    #[test]
    fn failed_outcome_keeps_failure_in_the_dialog_without_restarting() {
        let mut app = App {
            overlay: Overlay::InstallPlugin {
                action: crate::dsh_state::PluginAction::Add,
            },
            plugin_busy: Some("@deepseek-ai/dsh-feishu".to_string()),
            ..App::default()
        };
        let mut tx = Tx::default();
        app.plugin_installed_outcome(
            true,
            &json!({"changed": false, "application": "failed", "enabled": true, "error": {"code": "incompatible-version"}}),
            &mut tx,
        );
        assert_eq!(app.plugin_failure.as_deref(), Some("incompatible-version"));
        assert!(matches!(app.overlay, Overlay::InstallPlugin { .. }));
        assert_eq!(app.plugin_busy, None);
        assert!(!app.panel_busy);
        assert_eq!(app.plugin_install_ui.active_request_id, None);
    }

    #[test]
    fn cancel_plugin_inspection_clears_busy_and_drops_the_late_response() {
        let mut app = App {
            plugin_busy: Some("@deepseek-ai/dsh-linear".to_string()),
            panel_busy: true,
            plugin_install_ui: PluginInstallUi {
                inspect_request: Some(41),
                ..Default::default()
            },
            ..App::default()
        };
        app.cancel_plugin_inspection();
        assert_eq!(app.plugin_busy, None);
        assert!(!app.panel_busy);
        assert_eq!(app.plugin_install_ui.inspect_request, None);

        // The late inspect response is claimed as dropped: no failure is set
        // and no follow-up install starts from the stale acceptance.
        let mut tx = Tx::default();
        assert!(app.fold_plugin_change_response(
            41,
            Ok(json!({"inspection": {"status": "accepted", "kind": "registry", "name": "x", "version": "1", "bundle": true, "registry": null}})),
            &mut tx,
        ));
        assert_eq!(app.plugin_failure, None);
        assert_eq!(app.plugin_install_ui.inspect_request, None);
        assert_eq!(app.plugin_install_request, None);
        assert!(app.plugin_install_ui.dropped_requests.is_empty());
    }

    #[test]
    fn progress_only_records_for_the_active_install() {
        let mut ui = PluginInstallUi {
            active_request_id: Some("req-1".to_string()),
            ..Default::default()
        };
        assert!(record_install_progress(
            &mut ui,
            "req-1",
            "installing",
            Some(1),
            Some(2)
        ));
        assert_eq!(ui.progress_phase.as_deref(), Some("installing"));
        assert_eq!(ui.progress_attempt, Some((1, 2)));
        assert!(!record_install_progress(
            &mut ui,
            "req-other",
            "applying",
            None,
            None
        ));
        assert_eq!(ui.progress_phase.as_deref(), Some("installing"));
    }
}
