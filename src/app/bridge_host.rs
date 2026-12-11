//! Host and panel responses to runtime requests.

use rune::{TextEdit, Tx};
use serde_json::Value;

use super::types::*;

use super::App;

impl App {
    /// Fetch Host-shared session reading records when none is in flight.
    pub fn fetch_session_status(&mut self) {
        if self.session_status_request.is_none()
            && let Some(bridge) = &self.bridge {
            self.session_status_request = Some(bridge.session_status_list());
        }
    }

    /// Fetch the active session's Host context pressure when none is in flight.
    pub fn fetch_context_pressure(&mut self) {
        if self.context_pressure_request.is_none()
            && !self.session.id.is_empty()
            && let Some(bridge) = &self.bridge {
            let session_id = self.session.id.clone();
            self.context_pressure_request = Some((bridge.session_context_pressure(&session_id), session_id));
        }
    }

    /// Push one local manual unread toggle to the Host reading records.
    pub fn push_session_status_mark(&self, session_id: &str, marked_unread: bool) {
        let through_turn = self.host_completed_turns.get(session_id).copied().unwrap_or(0);
        let action = if marked_unread {
            serde_json::json!({ "type": "unread" })
        } else {
            serde_json::json!({ "type": "read", "throughTurn": through_turn })
        };
        if let Some(bridge) = &self.bridge {
            let _ = bridge.session_status_mark(session_id, &action);
        }
    }

    /// Acknowledge the Host-known completed turns after opening a session.
    pub fn push_session_status_ack(&self, session_id: &str) {
        let through_turn = self.host_completed_turns.get(session_id).copied().unwrap_or(0);
        let action = serde_json::json!({ "type": "acknowledge", "throughTurn": through_turn });
        if let Some(bridge) = &self.bridge {
            let _ = bridge.session_status_mark(session_id, &action);
        }
    }

    /// Handle host-inventory and panel responses from the runtime.
    pub(super) fn handle_response_host(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<bool, Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.plugins_request {
            self.plugins_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_plugins(&value) {
                    Ok(plugins) => self.sdk_plugins = Some(plugins),
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.extensions_inventory", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.official_catalog_request {
            self.official_catalog_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_official_catalog(&value) {
                    Ok(rows) => self.official_connectors = Some(rows),
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.official_connectors", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.connectors_request {
            self.connectors_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_connectors(&value) {
                    Ok(connectors) => {
                        self.sdk_connectors = Some(connectors);
                        self.sync_connector_auth_from_live();
                    }
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.connectors_inventory", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.bundles_request {
            self.bundles_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_bundles(&value) {
                    Ok(bundles) => self.sdk_bundles = Some(bundles),
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.bundles_inventory", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.presets_request {
            self.presets_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_presets(&value) {
                    Ok(presets) => self.sdk_presets = Some(presets),
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.preset_inventory", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.voice.speech_request {
            self.voice.speech_request = None;
            let session_matches = self.voice.speech_session.as_deref() == Some(self.session.id.as_str());
            self.voice.speech_session = None;
            match result {
                Ok(value) if session_matches => {
                    let text = value.get("text").and_then(Value::as_str).unwrap_or_default().to_string();
                    self.voice.finished = None;
                    if text.trim().is_empty() {
                        self.voice.error = Some(crate::voice::RecordingError::Empty);
                    } else {
                        let draft = crate::voice::insert_transcript(&self.draft.text, &text);
                        self.draft = TextEdit::new(draft);
                        self.voice.error = None;
                    }
                }
                Ok(_) => {
                    // The session changed while transcription ran; the transcript lands nowhere.
                    self.voice.finished = None;
                    self.voice.error = Some(crate::voice::RecordingError::Cancelled);
                }
                Err(_) => {
                    self.voice.finished = None;
                    self.voice.error = Some(crate::voice::RecordingError::Unavailable);
                    self.notify(crate::t!("notify.transcription_unavailable"), tx);
                }
            }
            tx.instant();
            return Ok(true);
        }
        if Some(id) == self.session_status_request {
            self.session_status_request = None;
            if let Ok(value) = result {
                let items: Vec<crate::session_state::HostReadRecord> = value
                    .get("items")
                    .and_then(Value::as_array)
                    .map(|rows| {
                        rows.iter()
                            .filter_map(|row| {
                                let session_id = row.get("sessionId")?.as_str()?.to_string();
                                Some(crate::session_state::HostReadRecord {
                                    session_id,
                                    completed_turn: row.get("completedTurn").and_then(Value::as_u64).unwrap_or(0),
                                    read_turn: row.get("readTurn").and_then(Value::as_u64).unwrap_or(0),
                                    manual_unread: row.get("manualUnread").and_then(Value::as_bool).unwrap_or(false),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                for item in &items {
                    self.host_completed_turns.insert(item.session_id.clone(), item.completed_turn);
                }
                let mut modified = std::collections::BTreeMap::new();
                for summary in &self.history {
                    modified.insert(summary.id.clone(), summary.modified_at);
                }
                self.session_state.apply_host_read_records(&items, &|id| modified.get(id).copied().unwrap_or(0));
            }
            return Ok(true);
        }
        if self.context_pressure_request.as_ref().is_some_and(|(request, _)| *request == id) {
            let (_, session_id) = self.context_pressure_request.take().expect("request checked");
            if session_id == self.session.id {
                self.session.context_pressure = match result {
                    Ok(value) => crate::model::context_meter::ContextPressure::parse(&value),
                    Err(_) => None,
                };
            }
            return Ok(true);
        }
        if Some(id) == self.preset_select_request {
            self.preset_select_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_preset_selection(&value) {
                    Ok(preset) => {
                        self.session.preset = Some(preset.clone());
                        if self.staged_preset.as_deref() == Some(preset.as_str()) {
                            self.staged_preset = None;
                        }
                    }
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => {
                    self.staged_preset = None;
                    self.notify(crate::t!("notify.error.preset_selection", error = error), tx);
                }
            }
            return Ok(true);
        }
        if Some(id) == self.preset_default_request {
            self.preset_default_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_preset_selection(&value) {
                    Ok(preset) => {
                        self.notify(crate::t!("notify.error.default_preset", error = crate::host_state::preset_label(&preset)), tx);
                        if let Some(bridge) = &self.bridge {
                            self.presets_request = Some(bridge.presets_list());
                        }
                    }
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.default_preset", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.preset_read_request {
            self.preset_read_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_preset_document(&value) {
                    Ok(document) => {
                        let selected = self.preset_editor_id.as_deref() == Some(document.agent_preset.as_str());
                        if selected {
                            self.preset_draft = TextEdit::new(document.content.clone());
                        }
                        self.preset_document = Some(document);
                        self.preset_editor_error = None;
                    }
                    Err(error) => self.notify(crate::t!("notify.error.preset_editor", error = error), tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.preset_editor", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.preset_composition_request {
            self.preset_composition_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_preset_composition(&value) {
                    Ok(rows) => self.preset_composition = Some(rows),
                    Err(error) => self.notify(crate::t!("notify.error.preset_editor", error = error), tx),
                },
                Err(error) => self.notify(crate::t!("notify.error.preset_editor", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.bundle_toggle_request {
            self.bundle_toggle_request = None;
            self.bundle_busy = None;
            match result {
                Ok(value) => {
                    self.bundle_error = None;
                    let application = value
                        .get("application")
                        .and_then(Value::as_str)
                        .unwrap_or(crate::t!("notify.applied"));
                    self.notify(crate::t!("notify.bundle_updated", application = application), tx);
                    self.request_host_state();
                    self.refresh_panels();
                    self.restart_runtime(tx);
                }
                Err(error) => {
                    let message = error.to_string();
                    self.bundle_error = Some(message.clone());
                    self.notify(crate::t!("notify.error.bundle_change", error = message), tx);
                }
            }
            return Ok(true);
        }
        if Some(id) == self.plugin_toggle_request {
            self.plugin_toggle_request = None;
            match result {
                Ok(value) => {
                    let application = value
                        .get("application")
                        .and_then(Value::as_str)
                        .unwrap_or(crate::t!("notify.applied"));
                    let enabled = value
                        .get("enabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    self.notify(
                        if enabled { crate::t!("notify.plugin_toggled_enabled", application = application) } else { crate::t!("notify.plugin_toggled_disabled", application = application) },
                        tx,
                    );
                    self.request_host_state();
                    self.refresh_panels();
                }
                Err(error) => self.notify(crate::t!("notify.error.plugin_change", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.plugin_install_ui.inspect_request
            || Some(id) == self.plugin_install_ui.wait_request
            || Some(id) == self.plugin_install_ui.cancel_request
            || Some(id) == self.plugin_install_request
            || Some(id) == self.plugin_remove_request
            || self.plugin_install_ui.dropped_requests.contains(&id)
        {
            self.fold_plugin_change_response(id, result, tx);
            return Ok(true);
        }
        if Some(id) == self.connector_restart_request {
            self.connector_restart_request = None;
            match result {
                Ok(_) => {
                    self.notify(crate::t!("notify.restarting_connector"), tx);
                    self.request_host_state();
                }
                Err(error) => self.notify(crate::t!("notify.error.connector_restart", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.connector_auth_request {
            self.connector_auth_request = None;
            match result {
                Ok(value) => {
                    if let Some(auth) = &mut self.connector_auth {
                        if let Some(attempt) = value.get("id").and_then(Value::as_str) {
                            auth.attempt = attempt.to_string();
                        }
                        if let Some(phase) = value.get("phase").and_then(Value::as_str) {
                            auth.phase = phase.to_string();
                        }
                        auth.url = value.get("url").and_then(Value::as_str).map(str::to_string);
                        auth.error = value
                            .get("error")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                    }
                    self.request_host_state();
                }
                Err(error) => {
                    if let Some(auth) = &mut self.connector_auth {
                        auth.phase = "failed".into();
                        auth.error = Some(error.to_string());
                    }
                }
            }
            return Ok(true);
        }
        if Some(id) == self.connector_auth_cancel_request {
            self.connector_auth_cancel_request = None;
            match result {
                Ok(_) => {
                    self.connector_auth = None;
                    self.overlay = Overlay::None;
                    self.notify(crate::t!("notify.authorization_cancelled"), tx);
                    self.request_host_state();
                }
                Err(error) => self.notify(crate::t!("notify.error.cancel_authorization", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.connector_signout_request {
            self.connector_signout_request = None;
            match result {
                Ok(_) => {
                    self.connector_auth = None;
                    self.overlay = Overlay::None;
                    self.notify(crate::t!("notify.connector_signed_out"), tx);
                    self.request_host_state();
                    self.refresh_panels();
                }
                Err(error) => self.notify(crate::t!("notify.error.connector_sign_out", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.market_indexes_request {
            self.market_indexes_request = None;
            self.market_busy = false;
            match result {
                Ok(value) => {
                    let indexes = crate::market::parse_indexes(&value);
                    let selected = self
                        .market_selected
                        .clone()
                        .filter(|url| indexes.iter().any(|index| &index.url == url))
                        .or_else(|| indexes.first().map(|index| index.url.clone()));
                    self.market_indexes = Some(indexes);
                    self.market_selected = selected;
                    self.market_busy = false;
                    if self.market_selected.is_some() {
                        self.request_market_search();
                    }
                }
                Err(error) => {
                    self.market_error = Some(crate::t!("notify.error.market_indexes", error = error));
                }
            }
            return Ok(true);
        }
        if Some(id) == self.market_detail_request {
            self.market_detail_request = None;
            let name = self.market_detail_name.take().unwrap_or_default();
            match result {
                Ok(value) => {
                    if let Some(detail) = crate::market::parse_detail(&value, &name) {
                        self.market_detail = Some(detail);
                    } else {
                        self.overlay = Overlay::None;
                        self.notify(crate::t!("notify.no_long_description"), tx);
                    }
                }
                Err(error) => {
                    self.overlay = Overlay::None;
                    self.notify(crate::t!("notify.error.market_detail", error = error), tx);
                }
            }
            return Ok(true);
        }
        if Some(id) == self.market_search_request {
            let snapshot = self.market_search_snapshot.take();
            self.market_search_request = None;
            self.market_busy = false;
            if super::actions::market_snapshot_stale(
                snapshot.as_ref(),
                self.market_selected.as_deref(),
                &self.extensions_query.text,
                self.market_category.as_deref(),
            ) {
                self.request_market_search();
                return Ok(true);
            }
            match result {
                Ok(value) => {
                    self.market_page = Some(crate::market::parse_search(&value));
                    self.market_error = None;
                }
                Err(error) => {
                    self.market_error = Some(crate::t!("notify.error.market_search", error = error));
                }
            }
            return Ok(true);
        }
        if Some(id) == self.market_set_request {
            self.market_set_request = None;
            self.market_busy = false;
            match result {
                Ok(_) => {
                    self.market_index_draft = TextEdit::new("");
                    self.market_indexes_request = None;
                    self.request_market_indexes();
                }
                Err(error) => {
                    self.market_error = Some(crate::t!("notify.error.market_index", error = error));
                }
            }
            return Ok(true);
        }
        if Some(id) == self.credential_describe_request {
            self.credential_describe_request = None;
            if let Ok(value) = result {
                self.credential_info = Some(crate::host_state::parse_credentials(&value));
            }
            return Ok(true);
        }
        if Some(id) == self.credential_write_request {
            self.credential_write_request = None;
            if let Err(error) = result {
                self.notify(crate::t!("notify.error.credential", error = error), tx);
            } else {
                self.credential_describe_request = None;
                self.request_credentials();
            }
            return Ok(true);
        }
        if Some(id) == self.analytics_enabled_request {
            self.analytics_enabled_request = None;
            self.fold_analytics_policy(&result);
            return Ok(true);
        }
        if Some(id) == self.settings_describe_request {
            self.settings_describe_request = None;
            match result {
                Ok(value) => match crate::settings_form::parse_describe(&value) {
                    Ok(rows) => {
                        self.settings_namespaces = Some(rows);
                        self.settings_selected = 0;
                        let pending = self.settings_pending_ns.take();
                        if let Some(name) = &pending
                            && let Some(index) = self.settings_namespaces.as_ref().and_then(|rows| {
                                rows.iter().position(|row| row.ns == *name)
                            }) {
                                self.settings_selected = index;
                            }
                        if let Some(detail) = &mut self.extensions_detail
                            && detail.namespaces.is_empty()
                            && let Some(name) = &pending
                            && let Some(rows) = &self.settings_namespaces {
                                detail.namespaces = rows
                                    .iter()
                                    .filter(|row| row.ns == *name)
                                    .map(|row| row.ns.clone())
                                    .collect();
                            }
                        self.seed_settings_edits();
                        self.settings_error = None;
                        self.request_credentials();
                    }
                    Err(error) => self.settings_error = Some(error),
                },
                Err(error) => {
                    self.settings_error = Some(crate::t!("notify.error.plugin_settings", error = error));
                }
            }
            return Ok(true);
        }
        if Some(id) == self.settings_save_request {
            self.settings_save_request = None;
            self.settings_busy = false;
            match result {
                Ok(value) => match crate::settings_form::parse_namespace(&value) {
                    Some(namespace) => {
                        if let Some(rows) = &mut self.settings_namespaces
                            && let Some(row) = rows.iter_mut().find(|row| row.ns == namespace.ns) {
                                *row = namespace;
                            }
                        self.seed_settings_edits();
                        self.settings_error = None;
                        self.notify(crate::t!("notify.plugin_settings_saved"), tx);
                    }
                    None => {
                        self.settings_error = Some("settings/mutate returned no namespace".into());
                    }
                },
                Err(error) => {
                    self.settings_error = Some(crate::t!("notify.error.save_settings", error = error));
                }
            }
            return Ok(true);
        }
        if let Some(card_id) = self.card_describe_requests.remove(&id) {
            let details = match result {
                Ok(value) => crate::host_state::parse_recommendation_details(&value)
                    .unwrap_or(crate::host_state::RecommendationDetails::Refused {
                        reason: "unavailable".to_string(),
                    }),
                Err(_) => crate::host_state::RecommendationDetails::Refused {
                    reason: "unavailable".to_string(),
                },
            };
            self.card_details.insert(card_id, details);
            return Ok(true);
        }
        if Some(id) == self.schedule_create_request {
            self.schedule_create_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_schedule_create(&value) {
                    Ok(task) => {
                        self.schedule_create_error = None;
                        self.overlay = Overlay::None;
                        self.notify(crate::t!("notify.schedule_created", title = task.title), tx);
                        self.request_host_state();
                        self.refresh_panels();
                    }
                    Err(error) => self.schedule_create_error = Some(error),
                },
                Err(error) => {
                    self.schedule_create_error = Some(crate::t!("notify.error.schedule_create", error = error));
                }
            }
            return Ok(true);
        }
        if Some(id) == self.schedule_catalog_request {
            self.schedule_catalog_request = None;
            match result {
                Ok(value) => match crate::host_state::parse_schedule(&value) {
                    Ok(rows) => {
                        self.automation = rows
                            .into_iter()
                            .map(|row| crate::dsh_state::AutomationTask {
                                id: row.id,
                                title: row.title,
                                prompt: row.prompt,
                                kind: row.kind,
                                status: row.status,
                                scheduled_at: row.scheduled_at,
                                target: row.target.unwrap_or_else(|| "session".into()),
                                updated_at: row.updated_at,
                            })
                            .collect();
                        self.schedule_error = None;
                    }
                    Err(error) => self.schedule_error = Some(error),
                },
                Err(error) => {
                    self.schedule_error = Some(crate::t!("notify.error.schedule_catalog", error = error));
                }
            }
            if self.schedule_refresh_pending {
                self.schedule_refresh_pending = false;
                self.request_host_state();
            }
            return Ok(true);
        }
        if Some(id) == self.schedule_action_request {
            self.schedule_action_request = None;
            self.schedule_busy = false;
            match result {
                Ok(value) => {
                    let code = value.get("code").and_then(Value::as_str);
                    self.notify(
                        match code {
                            Some("schedule_conflict") => {
                                crate::t!("notify.schedule_changed_refreshed").to_string()
                            }
                            Some("schedule_not_found") => crate::t!("notify.schedule_gone").to_string(),
                            Some("schedule_execution_pending") => {
                                crate::t!("notify.schedule_run_in_progress").to_string()
                            }
                            _ => crate::t!("notify.schedule_updated").to_string(),
                        },
                        tx,
                    );
                    self.request_host_state();
                    self.refresh_panels();
                }
                Err(error) => self.schedule_error = Some(crate::t!("notify.error.schedule_action", error = error)),
            }
            return Ok(true);
        }
        if Some(id) == self.jobs.list_request {
            self.jobs.list_request = None;
            let expected = self.jobs.session.clone();
            match result {
                Ok(value) => {
                    if expected.as_deref() == Some(self.session.id.as_str()) {
                        match crate::host_state::parse_jobs_list(&value) {
                            Ok(rows) => self.jobs.live = rows,
                            Err(error) => self.notify(error, tx),
                        }
                    }
                }
                Err(error) => self.notify(crate::t!("notify.error.jobs_list", error = error), tx),
            }
            if self.jobs.refresh_pending {
                self.jobs.refresh_pending = false;
                self.request_jobs();
            } else if expected.as_deref() != Some(self.session.id.as_str()) {
                self.request_jobs();
            }
            return Ok(true);
        }
        if Some(id) == self.jobs.kill_request {
            self.jobs.kill_request = None;
            self.jobs.kill_target = None;
            match result {
                Ok(value) => {
                    if value.get("code").and_then(Value::as_str) == Some("job_not_found") {
                        self.notify(crate::t!("notify.job_kill_gone"), tx);
                    }
                    self.request_jobs();
                }
                Err(error) => self.notify(crate::t!("notify.error.jobs_kill", error = error), tx),
            }
            return Ok(true);
        }
        if Some(id) == self.jobs.observe_request {
            self.jobs.observe_request = None;
            let target = self.jobs.observe_target.take();
            match result {
                Ok(value) => match crate::host_state::parse_job_observe(&value, self.jobs.observed.as_ref()) {
                    Ok(observed) => self.jobs.observed = Some(observed),
                    Err(error) => self.notify(error, tx),
                },
                Err(error) => {
                    let message = error.to_string();
                    match (target.as_deref(), self.jobs.observed.as_mut()) {
                        (Some(job_id), Some(obs)) if obs.job_id == job_id => obs.error = Some(message),
                        (Some(job_id), _) => {
                            self.jobs.observed = Some(crate::host_state::JobObservation {
                                job_id: job_id.to_string(),
                                text: String::new(),
                                next: 0,
                                lossy: false,
                                error: Some(message),
                            });
                        }
                        _ => {}
                    }
                }
            }
            if self.jobs.observe_pending {
                self.jobs.observe_pending = false;
                if let Some(job_id) = target.filter(|job_id| self.expanded.contains(&format!("job-output-{job_id}"))) {
                    self.observe_job(&job_id);
                }
            }
            return Ok(true);
        }
        Err(result)
    }
}

impl App {
    /// Act on one action card carrying a card-kind payload (personalized pages).
    pub fn act_action_card_payload(&mut self, card_id: &str, verb: &str, payload: Option<Value>, tx: &mut Tx) {
        if self.action_card_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.runtime_not_ready"), tx);
            return;
        };
        let request = bridge.action_card_act(&self.session.id, card_id, verb, payload);
        self.action_card_request = Some((request, card_id.to_string(), verb.to_string()));
        self.notify(crate::t!("notify.sending_card_action"), tx);
    }

    /// Request catalog details for every visible plugin card not yet cached.
    pub fn request_card_details(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.session.id.is_empty() {
            return;
        }
        let mut wanted: Vec<String> = Vec::new();
        for turn in &self.session.turns {
            for item in &turn.items {
                let crate::model::Item::Assistant { id, text, .. } = item else {
                    continue;
                };
                for card in crate::action_card::split_cards(text).1 {
                    if card.action == "enable_official_plugin"
                        && !self.card_details.contains_key(id)
                        && !self.card_describe_requests.values().any(|pending| pending == id)
                        && !wanted.contains(id)
                    {
                        wanted.push(id.clone());
                    }
                }
            }
        }
        let session_id = self.session.id.clone();
        for card_id in wanted {
            let request = bridge.action_card_describe(&session_id, &card_id);
            self.card_describe_requests.insert(request, card_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::actions::market_snapshot_stale;
    use super::super::types::MarketSearchSnapshot;

    fn market_stale(url: Option<&str>, query: &str, category: Option<&str>) -> bool {
        let snap = MarketSearchSnapshot::new(
            "https://example.com/index".to_string(),
            "foo",
            Some("tools".to_string()),
        );
        market_snapshot_stale(Some(&snap), url, query, category)
    }

    #[test]
    fn market_snapshot_stale_identical_is_fresh() {
        assert!(!market_stale(Some("https://example.com/index"), "foo", Some("tools")));
    }

    #[test]
    fn market_snapshot_stale_query_changed() {
        assert!(market_stale(Some("https://example.com/index"), "bar", Some("tools")));
    }

    #[test]
    fn market_snapshot_stale_url_changed() {
        assert!(market_stale(Some("https://example.com/other"), "foo", Some("tools")));
    }

    #[test]
    fn market_snapshot_stale_category_changed() {
        assert!(market_stale(Some("https://example.com/index"), "foo", Some("other")));
    }

    #[test]
    fn market_snapshot_stale_none_snapshot() {
        assert!(market_snapshot_stale(None, Some("https://example.com/index"), "foo", Some("tools")));
    }

    #[test]
    fn market_snapshot_stale_whitespace_only_difference_is_fresh() {
        assert!(!market_stale(Some("https://example.com/index"), "  foo  ", Some("tools")));
    }
}
