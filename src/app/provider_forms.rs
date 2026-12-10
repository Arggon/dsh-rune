//! Provider form actions: the integrations add form, the Settings >
//! Models provider detail page, and their profile patch jobs. Spec
//! building and validation stay in `profile_config::provider`; this
//! module only moves form state in and out and spawns the job.

use std::sync::mpsc;

use rune::{TextEdit, Tx};

use super::App;
use super::types::{
    EditableProvider, ModelDetectionState, Overlay, ProfileEvent, ProviderLoad, ProviderJob,
    ProviderPending,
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
        self.provider_form_base_url = TextEdit::new(template.base_url.unwrap_or_default().to_string());
        self.provider_form_api_key_env = TextEdit::new(template.api_key_env.to_string());
        self.provider_form_api_key = TextEdit::new("");
        self.provider_form_models = TextEdit::new(template.model.unwrap_or_default().to_string());
        self.provider_form_api = template.api.map(str::to_string);
        self.integrations_template = Some(template.id.to_string());
        self.integrations_error = None;
        self.reset_model_detection();
        self.provider_form_enable_zen_proxy = true;
    }

    /// Leave the add form for the template catalog, staying in the dialog.
    pub fn close_integrations_template(&mut self) {
        self.integrations_template = None;
        self.integrations_error = None;
        self.reset_model_detection();
    }

    pub(super) fn reset_model_detection(&mut self) {
        self.provider_form_detection = ModelDetectionState::Idle;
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
        if matches!(self.provider_form_detection, ModelDetectionState::Detecting) {
            return false;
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
                self.provider_form_detection_selection = ids.iter().cloned().collect();
                self.provider_form_detection = ModelDetectionState::Done(ids);
                self.provider_form_detection_rx = None;
                true
            }
            Ok(Err(error)) => {
                self.provider_form_detection = ModelDetectionState::Failed(error);
                self.provider_form_detection_rx = None;
                true
            }
            Err(mpsc::TryRecvError::Disconnected)
                if matches!(self.provider_form_detection, ModelDetectionState::Detecting) =>
            {
                self.provider_form_detection =
                    ModelDetectionState::Failed(crate::model_detection::ModelDetectionError::Network);
                self.provider_form_detection_rx = None;
                true
            }
            Err(_) => false,
        }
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
            self.provider_form_detection_selection.insert(id.to_string());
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
        self.provider_form_detection_selection.extend(self.visible_detected_models());
    }

    pub fn select_none_detected(&mut self) {
        for id in self.visible_detected_models() {
            self.provider_form_detection_selection.remove(&id);
        }
    }

    pub(super) fn effective_form_models(&self) -> Vec<String> {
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
        parse_model_ids(&self.provider_form_models.text)
    }

    pub fn detection_error_text(&self, error: &crate::model_detection::ModelDetectionError) -> String {
        use crate::model_detection::ModelDetectionError as E;
        if self.provider_form_detection_auto_zen
            && self.integrations_template.as_deref() == Some(ZEN_PROXY_TEMPLATE)
        {
            return crate::t!("dialogs.integrations.detect_zen_not_running").to_string();
        }
        match error {
            E::InsecureBaseUrl => crate::t!("dialogs.integrations.detect_failed_insecure").to_string(),
            E::InvalidBaseUrl => crate::t!("dialogs.integrations.detect_failed_invalid_url").to_string(),
            E::UnsupportedProtocol(_) => {
                crate::t!("dialogs.integrations.detect_failed_unsupported").to_string()
            }
            E::Timeout => crate::t!("dialogs.integrations.detect_failed_timeout").to_string(),
            E::Network => crate::t!("dialogs.integrations.detect_failed_network").to_string(),
            E::HttpStatus(status) => {
                crate::t!("dialogs.integrations.detect_failed_http_status", status = status).to_string()
            }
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
            self.integrations_error = Some(crate::t!("dialogs.integrations.protocol_required").to_string());
            return;
        }
        match crate::profile_config::resolve_route_api(&spec, None) {
            Ok(Some(api)) => spec.api = Some(api),
            Ok(None) => {}
            Err(refusal) => {
                self.integrations_error = Some(
                    crate::t!("settings.models.provider_needs_api", provider = refusal.provider, model = refusal.model)
                        .to_string(),
                );
                return;
            }
        }
        if crate::provider_templates::already_configured(&self.model_picker_routes(), template) {
            self.integrations_error = Some(
                crate::t!("dialogs.integrations.already_configured", provider = spec.provider)
                    .to_string(),
            );
            return;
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
        self.spawn_provider_job(
            ProviderJob::Add {
                spec,
                enable_zen_proxy,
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
            self.provider_error =
                Some(crate::t!("settings.models.provider_not_ready").to_string());
            return;
        };
        let mut spec = match self.provider_form_spec() {
            Ok(spec) => spec,
            Err(error) => {
                self.provider_error = Some(error);
                return;
            }
        };
        match crate::profile_config::resolve_route_api(&spec, Some(&existing)) {
            Ok(Some(api)) => spec.api = Some(api),
            Ok(None) => {}
            Err(refusal) => {
                self.provider_error = Some(
                    crate::t!("settings.models.provider_needs_api", provider = refusal.provider, model = refusal.model)
                        .to_string(),
                );
                return;
            }
        }
        self.provider_error = None;
        self.provider_pending = Some(ProviderPending::Edit);
        self.provider_pending_spec = Some(spec.clone());
        self.spawn_provider_job(
            ProviderJob::Edit {
                original,
                spec,
            },
            tx,
        );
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
                crate::t!("settings.models.provider_remove_current", provider = provider)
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
        self.spawn_provider_job(
            ProviderJob::Remove { provider },
            tx,
        );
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
                    let (text, enable_zen_proxy) = match job {
                        ProviderJob::Add {
                            spec,
                            enable_zen_proxy,
                        } => (
                            crate::profile_config::append_provider(&patch.text, &spec)?,
                            enable_zen_proxy,
                        ),
                        ProviderJob::Edit { original, spec } => (
                            crate::profile_config::replace_provider(&patch.text, &original, &spec)?,
                            false,
                        ),
                        ProviderJob::Remove { provider } => {
                            (crate::profile_config::remove_provider(&patch.text, &provider)?, false)
                        }
                    };
                    let applied = crate::profile_config::apply(&repo_root, &home, "sdk", &text)?;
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
                    Ok(applied)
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
mod tests {
    use super::*;

    fn app_with_template(template: &str) -> App {
        let mut app = App::default();
        app.open_integrations_from_picker();
        app.open_integrations_template(template);
        app
    }

    #[test]
    fn template_form_seeds_from_the_template_facts() {
        let app = app_with_template("moonshotai");
        assert_eq!(app.provider_form_provider.text, "moonshotai");
        assert_eq!(app.provider_form_api_key_env.text, "MOONSHOT_API_KEY");
        assert_eq!(app.provider_form_models.text, "kimi-k3");
        assert_eq!(app.provider_form_api, None);
    }

    #[test]
    fn form_spec_parses_model_ids_and_validates() {
        let mut app = app_with_template("openai");
        app.provider_form_models = TextEdit::new("gpt-a, gpt-b  gpt-c\n");
        let spec = app.provider_form_spec().expect("valid form");
        assert_eq!(spec.models, ["gpt-a", "gpt-b", "gpt-c"]);
        assert_eq!(spec.provider, "openai");
    }

    #[test]
    fn invalid_form_writes_nothing() {
        let mut app = app_with_template("openai");
        app.provider_form_models = TextEdit::new("");
        app.submit_provider_form(&mut rune::Tx::default());
        assert!(app.integrations_error.is_some(), "error stays in the dialog");
        assert_eq!(app.provider_pending, None, "no profile job started");
        assert!(matches!(app.overlay, Overlay::Integrations), "dialog stays open");
    }

    #[test]
    fn duplicate_template_writes_nothing() {
        let app = app_with_template("deepseek");
        assert_eq!(app.integrations_template, None, "deepseek pi-ai is not listed");
    }

    #[test]
    fn configured_template_is_refused_before_writing() {
        let mut app = app_with_template("moonshotai");
        app.profile = Some(crate::dsh_state::ProfileInventory {
            sections: vec![],
            plugins: vec![],
            routes: vec![crate::dsh_state::ProviderRoute {
                provider: "moonshotai".into(),
                label: "Moonshot AI".into(),
                models: vec!["kimi-k3".into()],
                model_efforts: std::collections::BTreeMap::new(),
            }],
            default_provider: None,
            default_model: None,
        });
        app.submit_provider_form(&mut rune::Tx::default());
        assert!(app.integrations_error.is_some());
        assert_eq!(app.provider_pending, None);
    }

    #[test]
    fn removing_the_current_provider_is_refused() {
        let mut app = App::default();
        app.config.provider = "moonshotai".into();
        app.provider_detail = Some("moonshotai".into());
        app.request_remove_provider(&mut rune::Tx::default());
        assert!(app.provider_error.is_some(), "refusal is reported in place");
        assert!(!app.provider_confirm_remove, "refusal never arms removal");
        assert_eq!(app.provider_pending, None, "no profile job started");
    }


    #[test]
    fn detected_selection_submits_kept_ids_in_listing_order() {
        let mut app = app_with_template("opencode-zen-proxy");
        app.provider_form_detection =
            ModelDetectionState::Done(vec!["muse-ember-1.1-free".into(), "big-pickle".into(), "gpt-x".into()]);
        app.provider_form_detection_selection = ["muse-ember-1.1-free".into(), "gpt-x".into()].into_iter().collect();
        app.toggle_detected_model("big-pickle");
        let models = app.effective_form_models();
        assert_eq!(models, ["muse-ember-1.1-free", "big-pickle", "gpt-x"]);
        let template = crate::provider_templates::template_by_id("opencode-zen-proxy").expect("template");
        let spec = crate::provider_templates::template_spec(
            template,
            &app.provider_form_provider.text,
            &app.provider_form_display_name.text,
            Some(app.provider_form_base_url.text.as_str()),
            app.provider_form_api.as_deref(),
            &app.provider_form_api_key_env.text,
            &models,
        );
        let text = crate::profile_config::append_provider("[]\n", &spec).expect("append provider");
        let parsed = crate::profile_config::parse_provider_block(&text, "opencode-zen-proxy").expect("parse back");
        assert_eq!(parsed.models, models);
    }

    #[test]
    fn select_none_falls_back_to_manual_model_ids() {
        let mut app = app_with_template("moonshotai");
        app.provider_form_models = TextEdit::new("manual-1, manual-2");
        app.provider_form_detection = ModelDetectionState::Done(vec!["a".into(), "b".into()]);
        app.provider_form_detection_selection = ["a".into(), "b".into()].into_iter().collect();
        app.select_none_detected();
        assert!(app.provider_form_detection_selection.is_empty());
        assert_eq!(app.effective_form_models(), ["manual-1", "manual-2"]);
    }

    #[test]
    fn detecting_state_blocks_a_second_detection_start() {
        let mut app = app_with_template("moonshotai");
        app.provider_form_detection = ModelDetectionState::Detecting;
        assert!(!app.start_model_detection(false), "no second request while detecting");
        assert!(matches!(app.provider_form_detection, ModelDetectionState::Detecting));
    }

    #[test]
    fn failed_detection_keeps_manual_models_and_typed_error() {
        let mut app = app_with_template("moonshotai");
        app.provider_form_models = TextEdit::new("kimi-k3");
        app.provider_form_base_url = TextEdit::new("");
        assert!(app.start_model_detection(false));
        let mut drained = false;
        for _ in 0..200 {
            if app.drain_model_detection() {
                drained = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(drained, "worker settled");
        assert_eq!(
            app.provider_form_detection,
            ModelDetectionState::Failed(crate::model_detection::ModelDetectionError::InvalidBaseUrl)
        );
        assert_eq!(app.effective_form_models(), ["kimi-k3"], "manual field still submits");
        let ModelDetectionState::Failed(error) = &app.provider_form_detection else {
            panic!("failed state retained")
        };
        assert!(!app.detection_error_text(error).is_empty());
    }

    #[test]
    fn zen_auto_failure_reads_as_proxy_not_running() {
        let mut app = app_with_template("opencode-zen-proxy");
        app.provider_form_detection_auto_zen = true;
        let text = app.detection_error_text(&crate::model_detection::ModelDetectionError::Network);
        assert!(text.contains("Zen proxy"), "auto-run failure names the proxy: {text}");
        app.provider_form_detection_auto_zen = false;
        let manual = app.detection_error_text(&crate::model_detection::ModelDetectionError::Network);
        assert_ne!(manual, text, "manual failure keeps the generic typed message");
    }


    #[test]
    fn zen_proxy_checkbox_gates_plugin_enablement_on_submit() {
        let mut app = app_with_template("opencode-zen-proxy");
        assert!(app.zen_proxy_enable_on_submit(), "checked by default");
        app.provider_form_enable_zen_proxy = false;
        assert!(!app.zen_proxy_enable_on_submit(), "unchecked leaves the plugin disabled");
        let direct = app_with_template("opencode-zen");
        assert!(!direct.zen_proxy_enable_on_submit(), "direct Zen template never enables the proxy");
    }

    fn go_spec(models: &[&str]) -> crate::profile_config::ProviderSpec {
        crate::profile_config::ProviderSpec {
            provider: "opencode-go".to_owned(),
            display_name: "OpenCode Go".to_owned(),
            api: None,
            base_url: Some("https://opencode.ai/zen/go/v1".to_owned()),
            api_key_env: "OPENCODE_API_KEY".to_owned(),
            models: models.iter().map(|model| model.to_string()).collect(),
        }
    }

    #[test]
    fn integrations_open_clears_detail_identity_and_shared_form() {
        let mut app = App {
            provider_detail: Some("opencode-go".into()),
            provider_detail_spec: Some(go_spec(&["deepseek-v4.1-flash"])),
            provider_form_provider: TextEdit::new("opencode-go-direct"),
            ..App::default()
        };
        app.open_integrations_from_picker();
        assert_eq!(app.provider_detail, None);
        assert!(app.provider_detail_spec.is_none());
        assert_eq!(app.provider_form_provider.text, "", "stale fields never survive");
    }

    #[test]
    fn save_with_a_mismatched_spec_writes_nothing() {
        let mut other = go_spec(&["deepseek-v4.1-flash"]);
        other.provider = "moonshotai".into();
        let mut app = App {
            provider_detail: Some("opencode-go".into()),
            provider_detail_spec: Some(other),
            ..App::default()
        };
        app.save_provider_detail(&mut rune::Tx::default());
        assert!(app.provider_error.is_some(), "identity mismatch is reported in place");
        assert_eq!(app.provider_pending, None, "no profile job started");
    }

    #[test]
    fn save_refuses_a_go_model_the_entry_cannot_serve() {
        let mut app = App::default();
        let existing = go_spec(&["deepseek-v4.1-flash", "claude-haiku-5-5"]);
        app.provider_detail = Some("opencode-go".into());
        app.seed_provider_form(&existing);
        app.provider_detail_spec = Some(existing);
        app.provider_form_models =
            TextEdit::new("deepseek-v4.1-flash, claude-haiku-5-5, muse-ember-1.1-free");
        app.save_provider_detail(&mut rune::Tx::default());
        let error = app.provider_error.expect("refusal stays in the detail page");
        assert!(error.contains("muse-ember-1.1-free"), "{error}");
        assert_eq!(app.provider_pending, None, "no broken entry is written");
    }

    #[test]
    fn stale_provider_load_never_seeds_another_provider() {
        use crate::app::types::{EditableProvider, ProfileEvent, ProviderLoad};
        let mut app = App::default();
        let (tx, rx) = mpsc::channel();
        app.profile_rx = Some(rx);
        app.provider_detail = Some("moonshotai".into());
        app.provider_form_provider = TextEdit::new("untouched");
        let go = ProviderLoad {
            provider: "opencode-go".into(),
            result: Ok(EditableProvider { spec: go_spec(&["deepseek-v4.1-flash"]) }),
        };
        tx.send(ProfileEvent::ProviderLoaded(go)).expect("send stale load");
        app.poll(0.0, &mut rune::Tx::default());
        assert!(app.provider_detail_spec.is_none(), "stale spec dropped");
        assert_eq!(app.provider_form_provider.text, "untouched", "stale form dropped");
        let mut moon_spec = go_spec(&["kimi-k3"]);
        moon_spec.provider = "moonshotai".into();
        let moon = ProviderLoad {
            provider: "moonshotai".into(),
            result: Ok(EditableProvider { spec: moon_spec }),
        };
        tx.send(ProfileEvent::ProviderLoaded(moon)).expect("send current load");
        app.poll(0.1, &mut rune::Tx::default());
        assert_eq!(app.provider_detail_spec.as_ref().map(|spec| spec.provider.as_str()), Some("moonshotai"));
        assert_eq!(app.provider_form_provider.text, "moonshotai", "current load seeds the form");
    }
    #[test]
    fn parse_model_ids_splits_commas_and_whitespace() {
        assert_eq!(parse_model_ids("a, b  c\nd,,e"), ["a", "b", "c", "d", "e"]);
        assert!(parse_model_ids(" , ").is_empty());
    }
}
