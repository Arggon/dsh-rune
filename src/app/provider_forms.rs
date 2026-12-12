//! Provider form actions: the integrations add form, the Settings >
//! Models provider detail page, and their profile patch jobs. Spec
//! building and validation stay in `profile_config::provider`; this
//! module only moves form state in and out and spawns the job.

use std::sync::mpsc;

use rune::{TextEdit, Tx};

use super::App;
use super::types::{
    EditableProvider, ModelDetectionState, Overlay, ProfileEvent, ProviderApplyOutcome,
    ProviderJob, ProviderLoad, ProviderPending,
};

pub(crate) const ZEN_PROXY_TEMPLATE: &str = "opencode-zen-proxy";
pub(super) const ZEN_PROXY_PLUGIN_ID: &str = "llm-zen-proxy";
pub(super) const ZEN_PROXY_PACKAGE: &str = "@deepseek-ai/dsh-llm-zen-proxy";

impl App {
    /// Open the integrations dialog from the model picker.
    pub fn open_integrations_from_picker(&mut self) {
        self.close_provider_detail();
        self.integrations_from_settings = false;
        self.integrations_template = None;
        self.integrations_error = None;
        self.overlay = Overlay::Integrations;
    }

    /// Open the integrations dialog from Settings > Models; Back and a
    /// successful add return to Settings instead of the picker.
    pub fn open_integrations_from_settings(&mut self) {
        self.close_provider_detail();
        self.integrations_from_settings = true;
        self.integrations_template = None;
        self.integrations_error = None;
        self.overlay = Overlay::Integrations;
    }

    /// Open one template's add form, seeded from the template facts.
    pub fn open_integrations_template(&mut self, template_id: &str) {
        let Some(template) = crate::provider_templates::template_by_id(template_id) else {
            return;
        };
        self.provider_form_provider = TextEdit::new(template.provider.to_string());
        self.provider_form_display_name = TextEdit::new(template.display_name.to_string());
        self.provider_form_base_url =
            TextEdit::new(template.base_url.unwrap_or_default().to_string());
        self.provider_form_api_key_env = TextEdit::new(template.api_key_env.to_string());
        self.provider_form_api_key = TextEdit::new("");
        let catalog_template = crate::provider_templates::is_catalog_template(template);
        self.provider_form_models = TextEdit::new(if catalog_template {
            String::new()
        } else {
            template.model.unwrap_or_default().to_string()
        });
        self.provider_form_api = template.api.map(str::to_string);
        self.integrations_template = Some(template.id.to_string());
        self.integrations_error = None;
        self.reset_model_detection();
        if catalog_template {
            self.provider_form_detection = ModelDetectionState::Done(
                crate::provider_templates::catalog_model_ids(template.provider)
                    .iter()
                    .map(|id| id.to_string())
                    .collect(),
            );
            if let Some(model) = template.model {
                self.provider_form_detection_selection = [model.to_string()].into_iter().collect();
            }
            if crate::provider_templates::has_live_model_list(template) {
                let _ = self.start_model_detection(false);
            }
        }
        self.provider_form_enable_zen_proxy = true;
    }

    /// Leave the add form for the template catalog, staying in the dialog.
    pub fn close_integrations_template(&mut self) {
        self.integrations_template = None;
        self.integrations_error = None;
        self.reset_model_detection();
    }

    /// Whether the open integrations template takes its model list
    /// from the installed provider catalog instead of endpoint detection.
    pub(crate) fn is_catalog_form_template(&self) -> bool {
        self.integrations_template
            .as_deref()
            .and_then(crate::provider_templates::template_by_id)
            .is_some_and(crate::provider_templates::is_catalog_template)
    }

    /// Whether the open catalog template also refreshes its model
    /// list from the live listing endpoint (OpenCode Go).
    pub(crate) fn is_live_catalog_form_template(&self) -> bool {
        self.integrations_template
            .as_deref()
            .and_then(crate::provider_templates::template_by_id)
            .is_some_and(crate::provider_templates::has_live_model_list)
    }

    /// Whether a live listing request is in flight for the Go form.
    /// The catalog checklist stays visible meanwhile, unlike endpoint
    /// detection which replaces the offered list only on completion.
    pub(crate) fn live_detection_pending(&self) -> bool {
        self.provider_form_detection_rx.is_some()
    }

    pub(super) fn reset_model_detection(&mut self) {
        self.provider_form_detection = ModelDetectionState::Idle;
        self.provider_form_live_warning = None;
        self.provider_form_detection_selection.clear();
        self.provider_form_detect_filter = TextEdit::new("");
        self.provider_form_detection_rx = None;
        self.provider_form_detection_auto_zen = false;
    }

    pub fn auto_detect_zen_proxy(&mut self) {
        if self.integrations_template.as_deref() == Some(ZEN_PROXY_TEMPLATE) {
            self.start_model_detection(true);
        }
    }

    /// Start one detection against the current form values, unless one
    /// is already in flight. Returns whether a request started. The
    /// credential snapshot is the typed key when present, else the
    /// process environment value named by the credential reference;
    /// it travels only into the request, never into app state.
    pub fn start_model_detection(&mut self, zen_auto: bool) -> bool {
        if matches!(self.provider_form_detection, ModelDetectionState::Detecting)
            || self.provider_form_detection_rx.is_some()
        {
            return false;
        }
        if self.is_catalog_form_template() {
            if !self.is_live_catalog_form_template() {
                return false;
            }
            // Live Go listing against the canonical Go models endpoint.
            // The catalog checklist stays offered while it runs; the
            // drain unions the live ids into it or keeps it beside a
            // warning. The credential is the typed key when present,
            // else the environment value named by the credential
            // reference (the stored-ref path detection_key resolves).
            let request = crate::model_detection::ModelDetectionRequest {
                protocol: "openai-completions".to_string(),
                base_url: crate::provider_templates::GO_LIVE_MODELS_URL.to_string(),
                api_key: self.detection_key(),
            };
            let wake = self.wake.clone();
            let wake_fn: Box<dyn Fn() + Send> = match wake {
                Some(wake) => Box::new(move || wake()),
                None => Box::new(|| {}),
            };
            self.provider_form_detection_rx = Some(crate::model_detection::spawn_model_detection(
                request, wake_fn,
            ));
            self.provider_form_detection_auto_zen = false;
            return true;
        }
        let request = crate::model_detection::ModelDetectionRequest {
            protocol: self.detection_protocol(),
            base_url: self.provider_form_base_url.text.trim().to_string(),
            api_key: self.detection_key(),
        };
        let wake = self.wake.clone();
        let wake_fn: Box<dyn Fn() + Send> = match wake {
            Some(wake) => Box::new(move || wake()),
            None => Box::new(|| {}),
        };
        self.provider_form_detection_rx = Some(crate::model_detection::spawn_model_detection(
            request, wake_fn,
        ));
        self.provider_form_detection_auto_zen = zen_auto;
        self.provider_form_detection = ModelDetectionState::Detecting;
        true
    }

    pub(super) fn drain_model_detection(&mut self) -> bool {
        let Some(rx) = &self.provider_form_detection_rx else {
            return false;
        };
        match rx.try_recv() {
            Ok(Ok(ids)) => {
                if self.is_live_catalog_form_template() {
                    let current = match &self.provider_form_detection {
                        ModelDetectionState::Done(current) => current.clone(),
                        _ => self.live_catalog_ids(),
                    };
                    let merged = crate::provider_templates::merge_live_model_ids(&current, &ids);
                    self.provider_form_detection_selection
                        .retain(|id| merged.contains(id));
                    if self.provider_form_detection_selection.is_empty()
                        && let Some(template) = self
                            .integrations_template
                            .as_deref()
                            .and_then(crate::provider_templates::template_by_id)
                        && let Some(model) = template.model
                        && merged.iter().any(|id| id == model)
                    {
                        self.provider_form_detection_selection
                            .insert(model.to_string());
                    }
                    self.provider_form_detection = ModelDetectionState::Done(merged);
                    self.provider_form_live_warning = None;
                } else {
                    self.provider_form_detection_selection = ids.iter().cloned().collect();
                    self.provider_form_detection = ModelDetectionState::Done(ids);
                }
                self.provider_form_detection_rx = None;
                true
            }
            Ok(Err(error)) => {
                if self.is_live_catalog_form_template() {
                    if !matches!(self.provider_form_detection, ModelDetectionState::Done(_)) {
                        self.provider_form_detection =
                            ModelDetectionState::Done(self.live_catalog_ids());
                    }
                    if self.provider_form_detection_selection.is_empty()
                        && let Some(template) = self
                            .integrations_template
                            .as_deref()
                            .and_then(crate::provider_templates::template_by_id)
                        && let Some(model) = template.model
                    {
                        self.provider_form_detection_selection
                            .insert(model.to_string());
                    }
                    self.provider_form_live_warning = Some(error);
                } else {
                    self.provider_form_detection = ModelDetectionState::Failed(error);
                }
                self.provider_form_detection_rx = None;
                true
            }
            Err(mpsc::TryRecvError::Disconnected)
                if matches!(self.provider_form_detection, ModelDetectionState::Detecting)
                    || self.is_live_catalog_form_template() =>
            {
                if self.is_live_catalog_form_template() {
                    if !matches!(self.provider_form_detection, ModelDetectionState::Done(_)) {
                        self.provider_form_detection =
                            ModelDetectionState::Done(self.live_catalog_ids());
                    }
                    if self.provider_form_detection_selection.is_empty()
                        && let Some(template) = self
                            .integrations_template
                            .as_deref()
                            .and_then(crate::provider_templates::template_by_id)
                        && let Some(model) = template.model
                    {
                        self.provider_form_detection_selection
                            .insert(model.to_string());
                    }
                    self.provider_form_live_warning =
                        Some(crate::model_detection::ModelDetectionError::Network);
                } else {
                    self.provider_form_detection = ModelDetectionState::Failed(
                        crate::model_detection::ModelDetectionError::Network,
                    );
                }
                self.provider_form_detection_rx = None;
                true
            }
            Err(_) => false,
        }
    }

    fn live_catalog_ids(&self) -> Vec<String> {
        self.integrations_template
            .as_deref()
            .and_then(crate::provider_templates::template_by_id)
            .map(|template| {
                crate::provider_templates::catalog_model_ids(template.provider)
                    .iter()
                    .map(|id| id.to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn detection_protocol(&self) -> String {
        if let Some(protocol) = self.provider_form_api.clone() {
            return protocol;
        }
        match self.integrations_template.as_deref() {
            Some("anthropic") => "anthropic-messages".to_string(),
            Some("google") => "google-generative-ai".to_string(),
            Some("custom") => "custom".to_string(),
            _ => "openai-completions".to_string(),
        }
    }

    fn detection_key(&self) -> Option<String> {
        let typed = self.provider_form_api_key.text.trim();
        if !typed.is_empty() {
            return Some(typed.to_string());
        }
        let reference = self.provider_form_api_key_env.text.trim();
        if reference.is_empty() {
            return None;
        }
        std::env::var(reference)
            .ok()
            .filter(|value| !value.trim().is_empty())
    }

    pub fn toggle_detected_model(&mut self, id: &str) {
        if !self.provider_form_detection_selection.remove(id) {
            self.provider_form_detection_selection
                .insert(id.to_string());
        }
    }

    pub fn visible_detected_models(&self) -> Vec<String> {
        let ModelDetectionState::Done(ids) = &self.provider_form_detection else {
            return Vec::new();
        };
        let filter = self.provider_form_detect_filter.text.trim().to_lowercase();
        ids.iter()
            .filter(|id| filter.is_empty() || id.to_lowercase().contains(&filter))
            .cloned()
            .collect()
    }

    pub fn select_all_detected(&mut self) {
        self.provider_form_detection_selection
            .extend(self.visible_detected_models());
    }

    pub fn select_none_detected(&mut self) {
        for id in self.visible_detected_models() {
            self.provider_form_detection_selection.remove(&id);
        }
    }

    pub(super) fn effective_form_models(&self) -> Vec<String> {
        let manual = parse_model_ids(&self.provider_form_models.text);
        if self.is_catalog_form_template() {
            let mut models: Vec<String> = Vec::new();
            if let ModelDetectionState::Done(ids) = &self.provider_form_detection {
                models.extend(
                    ids.iter()
                        .filter(|id| self.provider_form_detection_selection.contains(*id))
                        .cloned(),
                );
            }
            for model in manual {
                if !models.contains(&model) {
                    models.push(model);
                }
            }
            return models;
        }
        if let ModelDetectionState::Done(ids) = &self.provider_form_detection {
            let selected: Vec<String> = ids
                .iter()
                .filter(|id| self.provider_form_detection_selection.contains(*id))
                .cloned()
                .collect();
            if !selected.is_empty() {
                return selected;
            }
        }
        manual
    }

    pub fn detection_error_text(
        &self,
        error: &crate::model_detection::ModelDetectionError,
    ) -> String {
        use crate::model_detection::ModelDetectionError as E;
        if self.provider_form_detection_auto_zen
            && self.integrations_template.as_deref() == Some(ZEN_PROXY_TEMPLATE)
        {
            return crate::t!("dialogs.integrations.detect_zen_not_running").to_string();
        }
        match error {
            E::InsecureBaseUrl => {
                crate::t!("dialogs.integrations.detect_failed_insecure").to_string()
            }
            E::InvalidBaseUrl => {
                crate::t!("dialogs.integrations.detect_failed_invalid_url").to_string()
            }
            E::UnsupportedProtocol(_) => {
                crate::t!("dialogs.integrations.detect_failed_unsupported").to_string()
            }
            E::Timeout => crate::t!("dialogs.integrations.detect_failed_timeout").to_string(),
            E::Network => crate::t!("dialogs.integrations.detect_failed_network").to_string(),
            E::HttpStatus(status, path) => crate::t!(
                "dialogs.integrations.detect_failed_http_status",
                status = status,
                path = path
            )
            .to_string(),
            E::TooLarge => crate::t!("dialogs.integrations.detect_failed_too_large").to_string(),
            E::Parse => crate::t!("dialogs.integrations.detect_failed_parse").to_string(),
        }
    }

    /// The spec described by the provider form fields.
    ///
    /// # Errors
    ///
    /// Returns the builder validation message when the form is invalid;
    /// callers show it in place and write nothing.
    pub fn provider_form_spec(&self) -> Result<crate::profile_config::ProviderSpec, String> {
        let models = parse_model_ids(&self.provider_form_models.text);
        let spec = crate::profile_config::ProviderSpec {
            provider: self.provider_form_provider.text.trim().to_string(),
            display_name: self.provider_form_display_name.text.trim().to_string(),
            api: self.provider_form_api.clone(),
            base_url: Some(self.provider_form_base_url.text.trim().to_string())
                .filter(|url| !url.is_empty()),
            api_key_env: self.provider_form_api_key_env.text.trim().to_string(),
            models,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub(super) fn zen_proxy_enable_on_submit(&self) -> bool {
        self.integrations_template.as_deref() == Some(ZEN_PROXY_TEMPLATE)
            && self.provider_form_enable_zen_proxy
    }

    /// Validate and submit the integrations add form. An invalid form
    /// writes nothing: the error stays in the dialog and no profile job
    /// or credential write starts.
    pub fn submit_provider_form(&mut self, tx: &mut Tx) {
        let Some(template_id) = self.integrations_template.clone() else {
            return;
        };
        let Some(template) = crate::provider_templates::template_by_id(&template_id) else {
            return;
        };
        let mut spec = crate::provider_templates::template_spec(
            template,
            &self.provider_form_provider.text,
            &self.provider_form_display_name.text,
            Some(self.provider_form_base_url.text.as_str()),
            self.provider_form_api.as_deref(),
            &self.provider_form_api_key_env.text,
            &self.effective_form_models(),
        );
        if template.custom && spec.api_key_env.is_empty() {
            spec.api_key_env = crate::provider_templates::derive_key_ref(&spec.provider);
        }
        if let Err(error) = spec.validate() {
            self.integrations_error = Some(error);
            return;
        }
        if template.custom && spec.api.is_none() {
            self.integrations_error =
                Some(crate::t!("dialogs.integrations.protocol_required").to_string());
            return;
        }
        if crate::provider_templates::submit_refused_as_configured(
            &self.model_picker_routes(),
            template,
        ) {
            self.integrations_error = Some(
                crate::t!(
                    "dialogs.integrations.already_configured",
                    provider = spec.provider
                )
                .to_string(),
            );
            return;
        }
        match crate::profile_config::resolve_route(&spec, None) {
            Ok(resolution) => {
                if resolution.api.is_some() {
                    spec.api = resolution.api;
                }
                if resolution.base_url.is_some() {
                    spec.base_url = resolution.base_url;
                }
            }
            Err(refusal) => {
                self.integrations_error = Some(
                    crate::t!(
                        "settings.models.provider_needs_api",
                        provider = refusal.provider,
                        model = refusal.model
                    )
                    .to_string(),
                );
                return;
            }
        }
        let key_value = self.provider_form_api_key.text.trim().to_string();
        if !key_value.is_empty() {
            if spec.api_key_env.is_empty() {
                self.integrations_error =
                    Some(crate::t!("dialogs.integrations.key_ref_required").to_string());
                return;
            }
            if let Some(bridge) = &self.bridge {
                self.credential_write_request =
                    Some(bridge.credential_set(&spec.api_key_env, &key_value));
            }
        }
        self.integrations_error = None;
        self.provider_pending = Some(ProviderPending::Add);
        self.provider_pending_spec = None;
        let enable_zen_proxy = self.zen_proxy_enable_on_submit();
        let merge = crate::provider_templates::is_catalog_template(template);
        self.spawn_provider_job(
            ProviderJob::Add {
                spec,
                enable_zen_proxy,
                merge,
            },
            tx,
        );
    }

    /// Open one provider's detail page inside Settings > Models. For a
    /// pi-ai route the edit form is seeded from the patch block on a
    /// worker thread; shipped DeepSeek routes open read-only.
    pub fn open_provider_detail(&mut self, provider: &str) {
        self.provider_detail = Some(provider.to_string());
        self.provider_detail_spec = None;
        self.reset_provider_form();
        self.provider_confirm_remove = false;
        self.provider_error = None;
        if is_shipped_provider(provider) {
            return;
        }
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.provider_error = Some("Profile channel is not ready".into());
            return;
        };
        let Some(home) = crate::history::home() else {
            self.provider_error = Some("DSH home is unavailable".into());
            return;
        };
        let provider = provider.to_string();
        self.profile_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-provider-read".into())
            .spawn(move || {
                let result = crate::profile_config::read_patch(&home, "sdk").and_then(|patch| {
                    crate::profile_config::parse_provider_block(&patch.text, &provider)
                        .map(|spec| EditableProvider { spec })
                });
                let load = ProviderLoad { provider, result };
                let _ = tx.send(ProfileEvent::ProviderLoaded(load));
                wake();
            });
    }

    /// Close the provider detail page, returning to the provider list.
    /// The shared provider form fields reset with it, so a later
    /// surface never shows this provider's fields under another header.
    pub fn close_provider_detail(&mut self) {
        self.provider_detail = None;
        self.provider_detail_spec = None;
        self.reset_provider_form();
        self.provider_confirm_remove = false;
        self.provider_error = None;
    }

    /// Clear every shared provider form field. The integrations add
    /// form and the detail edit form share these fields, so leaving a
    /// provider's values behind mixes that provider's header with
    /// another provider's edit fields.
    pub(super) fn reset_provider_form(&mut self) {
        self.provider_form_provider = TextEdit::new("");
        self.provider_form_display_name = TextEdit::new("");
        self.provider_form_base_url = TextEdit::new("");
        self.provider_form_api_key_env = TextEdit::new("");
        self.provider_form_api_key = TextEdit::new("");
        self.provider_form_models = TextEdit::new("");
        self.provider_form_api = None;
    }

    /// Save the provider detail edit form through the profile patch.
    /// An invalid form writes nothing and reports in place.
    pub fn save_provider_detail(&mut self, tx: &mut Tx) {
        let Some(original) = self.provider_detail.clone() else {
            return;
        };
        let Some(existing) = self
            .provider_detail_spec
            .clone()
            .filter(|spec| spec.provider == original)
        else {
            self.provider_error = Some(crate::t!("settings.models.provider_not_ready").to_string());
            return;
        };
        let mut spec = match self.provider_form_spec() {
            Ok(spec) => spec,
            Err(error) => {
                self.provider_error = Some(error);
                return;
            }
        };
        match crate::profile_config::resolve_route(&spec, Some(&existing)) {
            Ok(resolution) => {
                if resolution.api.is_some() {
                    spec.api = resolution.api;
                }
                if resolution.base_url.is_some() {
                    spec.base_url = resolution.base_url;
                }
            }
            Err(refusal) => {
                self.provider_error = Some(
                    crate::t!(
                        "settings.models.provider_needs_api",
                        provider = refusal.provider,
                        model = refusal.model
                    )
                    .to_string(),
                );
                return;
            }
        }
        self.provider_error = None;
        self.provider_pending = Some(ProviderPending::Edit);
        self.provider_pending_spec = Some(spec.clone());
        self.spawn_provider_job(ProviderJob::Edit { original, spec }, tx);
    }

    /// Remove the detail provider: the first click arms confirmation,
    /// the second removes it. Removing the current route's provider is
    /// refused with a message to switch models first.
    pub fn request_remove_provider(&mut self, tx: &mut Tx) {
        let Some(provider) = self.provider_detail.clone() else {
            return;
        };
        if crate::profile_config::removal_refused(&self.config.provider, &provider) {
            self.provider_error = Some(
                crate::t!(
                    "settings.models.provider_remove_current",
                    provider = provider
                )
                .to_string(),
            );
            self.provider_confirm_remove = false;
            return;
        }
        if !self.provider_confirm_remove {
            self.provider_confirm_remove = true;
            return;
        }
        self.provider_confirm_remove = false;
        self.provider_error = None;
        self.provider_pending = Some(ProviderPending::Remove);
        self.provider_pending_spec = None;
        self.spawn_provider_job(ProviderJob::Remove { provider }, tx);
    }

    /// Seed the shared provider form fields from a parsed patch spec.
    pub(super) fn seed_provider_form(&mut self, spec: &crate::profile_config::ProviderSpec) {
        self.provider_form_provider = TextEdit::new(spec.provider.clone());
        self.provider_form_display_name = TextEdit::new(spec.display_name.clone());
        self.provider_form_base_url = TextEdit::new(spec.base_url.clone().unwrap_or_default());
        self.provider_form_api_key_env = TextEdit::new(spec.api_key_env.clone());
        self.provider_form_api_key = TextEdit::new("");
        self.provider_form_models = TextEdit::new(spec.models.join(", "));
        self.provider_form_api = spec.api.clone();
    }

    /// Run one provider patch job on a worker through the profile
    /// apply path (backup, dump validation, rollback on failure).
    pub(super) fn spawn_provider_job(&mut self, job: ProviderJob, _tx: &mut Tx) {
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.provider_error = Some("Profile channel is not ready".into());
            return;
        };
        let Some(home) = crate::history::home() else {
            self.provider_error = Some("DSH home is unavailable".into());
            return;
        };
        let repo_root = self.config.repo_root.clone();
        self.profile_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-provider-apply".into())
            .spawn(move || {
                let result = (|| {
                    let patch = crate::profile_config::read_patch(&home, "sdk")?;
                    match job {
                        ProviderJob::Add {
                            spec,
                            enable_zen_proxy,
                            merge,
                        } => {
                            if merge {
                                let (text, outcome) =
                                    crate::profile_config::merge_provider(&patch.text, &spec)?;
                                if let crate::profile_config::ProviderMergeOutcome::AlreadyConnected {
                                    provider,
                                } = outcome
                                {
                                    return Ok(ProviderApplyOutcome::AlreadyConnected(provider));
                                }
                                let _applied =
                                    crate::profile_config::apply(&repo_root, &home, "sdk", &text)?;
                                if enable_zen_proxy {
                                    crate::profile_config::apply_rune_override(
                                        &repo_root,
                                        &home,
                                        "sdk",
                                        ZEN_PROXY_PLUGIN_ID,
                                        ZEN_PROXY_PACKAGE,
                                        true,
                                    )?;
                                }
                                return Ok(ProviderApplyOutcome::Applied);
                            }
                            let text = crate::profile_config::append_provider(&patch.text, &spec)?;
                            let _applied =
                                crate::profile_config::apply(&repo_root, &home, "sdk", &text)?;
                            if enable_zen_proxy {
                                crate::profile_config::apply_rune_override(
                                    &repo_root,
                                    &home,
                                    "sdk",
                                    ZEN_PROXY_PLUGIN_ID,
                                    ZEN_PROXY_PACKAGE,
                                    true,
                                )?;
                            }
                            Ok(ProviderApplyOutcome::Applied)
                        }
                        ProviderJob::Edit { original, spec } => {
                            let text =
                                crate::profile_config::replace_provider(&patch.text, &original, &spec)?;
                            let _applied =
                                crate::profile_config::apply(&repo_root, &home, "sdk", &text)?;
                            Ok(ProviderApplyOutcome::Applied)
                        }
                        ProviderJob::Remove { provider } => {
                            let text = crate::profile_config::remove_provider(&patch.text, &provider)?;
                            let _applied =
                                crate::profile_config::apply(&repo_root, &home, "sdk", &text)?;
                            Ok(ProviderApplyOutcome::Applied)
                        }
                    }
                })();
                let _ = tx.send(ProfileEvent::ProviderApplied(result));
                wake();
            });
    }
}

/// Whether `provider` is a shipped DeepSeek route the base profile
/// mounts, as opposed to a patch-managed pi-ai route.
pub(crate) fn is_shipped_provider(provider: &str) -> bool {
    matches!(provider, "deepseek-official" | "deepseek-account")
}

/// Model ids from the form field: comma- and whitespace-separated.
pub(super) fn parse_model_ids(text: &str) -> Vec<String> {
    text.split(|ch: char| ch == ',' || ch.is_whitespace())
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests;
