//! Provider form actions: the integrations add form, the Settings >
//! Models provider detail page, and their profile patch jobs. Spec
//! building and validation stay in `profile_config::provider`; this
//! module only moves form state in and out and spawns the job.

use std::sync::mpsc;

use rune::{TextEdit, Tx};

use super::App;
use super::types::{EditableProvider, Overlay, ProfileEvent, ProviderJob, ProviderPending};

impl App {
    /// Open the integrations dialog from the model picker.
    pub fn open_integrations_from_picker(&mut self) {
        self.integrations_from_settings = false;
        self.integrations_template = None;
        self.integrations_error = None;
        self.overlay = Overlay::Integrations;
    }

    /// Open the integrations dialog from Settings > Models; Back and a
    /// successful add return to Settings instead of the picker.
    pub fn open_integrations_from_settings(&mut self) {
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
    }

    /// Leave the add form for the template catalog, staying in the dialog.
    pub fn close_integrations_template(&mut self) {
        self.integrations_template = None;
        self.integrations_error = None;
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
            &parse_model_ids(&self.provider_form_models.text),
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
        self.spawn_provider_job(ProviderJob::Add(spec), tx);
    }

    /// Open one provider's detail page inside Settings > Models. For a
    /// pi-ai route the edit form is seeded from the patch block on a
    /// worker thread; shipped DeepSeek routes open read-only.
    pub fn open_provider_detail(&mut self, provider: &str) {
        self.provider_detail = Some(provider.to_string());
        self.provider_detail_spec = None;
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
                let _ = tx.send(ProfileEvent::ProviderLoaded(result));
                wake();
            });
    }

    /// Close the provider detail page, returning to the provider list.
    pub fn close_provider_detail(&mut self) {
        self.provider_detail = None;
        self.provider_detail_spec = None;
        self.provider_confirm_remove = false;
        self.provider_error = None;
    }

    /// Save the provider detail edit form through the profile patch.
    /// An invalid form writes nothing and reports in place.
    pub fn save_provider_detail(&mut self, tx: &mut Tx) {
        let Some(original) = self.provider_detail.clone() else {
            return;
        };
        let spec = match self.provider_form_spec() {
            Ok(spec) => spec,
            Err(error) => {
                self.provider_error = Some(error);
                return;
            }
        };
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
                    let text = match job {
                        ProviderJob::Add(spec) => {
                            crate::profile_config::append_provider(&patch.text, &spec)?
                        }
                        ProviderJob::Edit { original, spec } => {
                            crate::profile_config::replace_provider(&patch.text, &original, &spec)?
                        }
                        ProviderJob::Remove { provider } => {
                            crate::profile_config::remove_provider(&patch.text, &provider)?
                        }
                    };
                    crate::profile_config::apply(&repo_root, &home, "sdk", &text)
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
            }],
            default_provider: None,
            default_model: None,
            efforts: vec![],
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
    fn parse_model_ids_splits_commas_and_whitespace() {
        assert_eq!(parse_model_ids("a, b  c\nd,,e"), ["a", "b", "c", "d", "e"]);
        assert!(parse_model_ids(" , ").is_empty());
    }
}