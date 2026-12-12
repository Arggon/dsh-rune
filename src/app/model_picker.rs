//! Model picker actions: route selection, favorites, visibility, and the
//! manage-models and integrations entry points.

use rune::Tx;

use crate::model_picker::{
    ModelEntry, PickerRow, effort_for_level, model_key, reasoning_levels, sanitize_effort,
    sanitize_level,
};

use super::App;
use super::types::Overlay;

impl App {
    /// Provider routes the picker lists, with the built-in DeepSeek
    /// fallback when no composed profile inventory is available.
    pub fn model_picker_routes(&self) -> Vec<crate::dsh_state::ProviderRoute> {
        match &self.profile {
            Some(profile) if !profile.routes.is_empty() => profile.routes.clone(),
            _ => vec![crate::dsh_state::ProviderRoute::with_model_efforts(
                "deepseek-official".into(),
                "DeepSeek API".into(),
                vec!["deepseek-flash".into(), "deepseek-v4-pro".into()],
                &crate::dsh_state::DEEPSEEK_EFFORTS,
            )],
        }
    }

    /// Reasoning efforts one listed model declares support for, in
    /// picker order. `None` when the route or model is not in the
    /// known inventory, so callers cannot prove support either way;
    /// a listed model with no declared efforts returns `Some(vec![])`.
    pub fn model_supported_efforts(&self, provider: &str, model: &str) -> Option<Vec<String>> {
        let routes = self.model_picker_routes();
        let route = routes.iter().find(|route| route.provider == provider)?;
        if !route.models.iter().any(|listed| listed == model) {
            return None;
        }
        Some(route.model_efforts.get(model).cloned().unwrap_or_default())
    }

    /// Reasoning levels offered for one model: Default plus every
    /// effort the model declares support for.
    pub fn model_reasoning_levels(&self, provider: &str, model: &str) -> Vec<String> {
        let efforts = self
            .model_supported_efforts(provider, model)
            .unwrap_or_default();
        reasoning_levels(&efforts)
    }

    /// Visible picker rows for the current search text and stored sets.
    pub fn model_picker_rows(&self) -> Vec<PickerRow> {
        crate::model_picker::display_rows(
            &self.model_picker_routes(),
            &self.session_state.model_favorites,
            &self.session_state.model_recents,
            &self.session_state.model_hidden,
            &self.model_query.text,
        )
    }

    /// Effort a plain row click applies: the model's stored reasoning
    /// level when one exists, else the current route effort (the
    /// pre-picker behavior), in either case dropped when the target
    /// model does not support it.
    pub fn model_row_effort(&self, provider: &str, model: &str) -> Option<String> {
        let key = model_key(provider, model);
        let intended = match self.session_state.model_reasoning_level(&key) {
            Some(level) => effort_for_level(&level),
            None => self.config.effort.clone(),
        };
        let supported = self.model_supported_efforts(provider, model);
        sanitize_effort(supported.as_deref(), intended.as_deref())
    }

    /// Drop every stored reasoning level the known inventory proves
    /// the target model does not support, persisting the removal.
    /// Entries for routes outside the inventory are left untouched:
    /// support cannot be proved either way for them. Returns whether
    /// any entry was dropped.
    pub fn sanitize_stored_reasoning(&mut self) -> bool {
        let routes = self.model_picker_routes();
        let keys: Vec<String> = self.session_state.model_reasoning.keys().cloned().collect();
        let mut changed = false;
        for key in keys {
            let Some((provider, model)) = key.split_once('\u{1f}') else {
                continue;
            };
            let Some(route) = routes.iter().find(|route| route.provider == provider) else {
                continue;
            };
            if !route.models.iter().any(|listed| listed == model) {
                continue;
            }
            let supported = route.model_efforts.get(model).cloned().unwrap_or_default();
            let stored = match self.session_state.model_reasoning.get(&key) {
                Some(level) => crate::model_picker::normalize_level(level),
                None => String::new(),
            };
            if sanitize_level(Some(&supported), &stored) != stored {
                self.session_state.model_reasoning.remove(&key);
                changed = true;
            }
        }
        if changed {
            self.session_state.save();
        }
        changed
    }

    /// Drop the current route's effort when the known inventory proves
    /// the current model does not support it, along with any stored
    /// level that proves unsupported. Returns whether the effort
    /// changed.
    pub fn sanitize_current_route_effort(&mut self) -> bool {
        let provider = self.config.provider.clone();
        let model = self.config.model.clone();
        let supported = self.model_supported_efforts(&provider, &model);
        let sanitized = sanitize_effort(supported.as_deref(), self.config.effort.as_deref());
        if sanitized == self.config.effort {
            return false;
        }
        self.config.effort = sanitized;
        self.sanitize_stored_reasoning();
        true
    }

    /// Select a model row: record the recent, then apply its route.
    pub fn apply_model_choice(&mut self, provider: String, model: String, tx: &mut Tx) {
        let effort = self.model_row_effort(&provider, &model);
        self.session_state
            .record_model_recent(&model_key(&provider, &model));
        self.model_submenu = None;
        self.apply_route(provider, model, effort, tx);
    }

    /// Select a model with an explicit reasoning level from its submenu:
    /// store the level for the model, record the recent, apply the route.
    pub fn apply_model_reasoning(
        &mut self,
        provider: String,
        model: String,
        level: &str,
        tx: &mut Tx,
    ) {
        let key = model_key(&provider, &model);
        let supported = self.model_supported_efforts(&provider, &model);
        let level = sanitize_level(supported.as_deref(), level);
        self.session_state.set_model_reasoning(&key, &level);
        self.session_state.record_model_recent(&key);
        self.model_submenu = None;
        self.apply_route(provider, model, effort_for_level(&level), tx);
    }

    /// Toggle one model favorite and persist it.
    pub fn toggle_model_favorite(&mut self, provider: &str, model: &str) {
        self.session_state
            .toggle_model_favorite(&model_key(provider, model));
    }

    /// Toggle one model hidden mark and persist it.
    pub fn toggle_model_hidden(&mut self, provider: &str, model: &str) {
        self.session_state
            .toggle_model_hidden(&model_key(provider, model));
    }

    /// Open the manage-models view over the picker; the search text is
    /// kept so Back restores the same filtered list.
    pub fn open_manage_models(&mut self) {
        self.model_submenu = None;
        self.overlay = Overlay::ManageModels;
    }

    /// Return from manage-models to the picker with its search intact.
    pub fn close_manage_models(&mut self) {
        self.overlay = Overlay::Model;
    }

    /// Open the integrations add-provider shell from the picker.
    pub fn open_integrations(&mut self) {
        self.model_submenu = None;
        self.open_integrations_from_picker();
    }

    /// Leave the integrations dialog: an open add form returns to the
    /// catalog, otherwise the dialog closes to wherever it opened from
    /// (the picker, or Settings > Models).
    pub fn close_integrations(&mut self) {
        if self.integrations_template.is_some() {
            self.close_integrations_template();
            return;
        }
        self.overlay = if self.integrations_from_settings {
            Overlay::Settings
        } else {
            Overlay::Model
        };
        self.integrations_from_settings = false;
    }

    /// Open or close the reasoning submenu for one model.
    pub fn toggle_model_submenu(&mut self, provider: &str, model: &str) {
        let key = model_key(provider, model);
        self.model_selection = Some(key.clone());
        self.model_submenu = if self.model_submenu.as_deref() == Some(key.as_str()) {
            None
        } else {
            Some(key)
        };
    }

    /// Close the reasoning submenu and return focus to its row button.
    pub fn close_model_submenu(&mut self, tx: &mut Tx) {
        let Some(key) = self.model_submenu.take() else {
            return;
        };
        if let Some(index) = self
            .model_picker_rows()
            .iter()
            .position(|row| row.entry.key() == key)
        {
            tx.focus(crate::model_picker::reasoning_key(index), true);
        }
    }

    /// Move the picker selection by `delta` rows over the visible rows,
    /// focusing the landed row. Returns whether a row was focused.
    pub fn move_model_selection(&mut self, delta: i32, tx: &mut Tx) -> bool {
        let rows = self.model_picker_rows();
        if rows.is_empty() {
            return false;
        }
        let current = self
            .model_selection
            .as_ref()
            .and_then(|key| rows.iter().position(|row| &row.entry.key() == key))
            .or_else(|| {
                let key = model_key(&self.config.provider, &self.config.model);
                rows.iter().position(|row| row.entry.key() == key)
            })
            .unwrap_or(0);
        let next = (current as i32 + delta).clamp(0, rows.len() as i32 - 1) as usize;
        self.model_selection = Some(rows[next].entry.key());
        tx.focus(crate::model_picker::row_key(next), true);
        true
    }

    /// Toggle the favorite for the submenu target, else the selected
    /// model, else the current model, else the first visible row.
    /// Returns whether a model was toggled.
    pub fn toggle_selected_model_favorite(&mut self, tx: &mut Tx) -> bool {
        let rows = self.model_picker_rows();
        if rows.is_empty() {
            return false;
        }
        let current = model_key(&self.config.provider, &self.config.model);
        let target = self
            .model_submenu
            .clone()
            .or_else(|| self.model_selection.clone())
            .filter(|key| rows.iter().any(|row| &row.entry.key() == key))
            .or_else(|| {
                rows.iter()
                    .find(|row| row.entry.key() == current)
                    .map(|row| row.entry.key())
            })
            .unwrap_or_else(|| rows[0].entry.key());
        let Some(entry) = rows
            .iter()
            .find(|row| row.entry.key() == target)
            .map(|row| row.entry.clone())
        else {
            return false;
        };
        self.model_selection = Some(target.clone());
        self.toggle_model_favorite(&entry.provider, &entry.model);
        if let Some(index) = self
            .model_picker_rows()
            .iter()
            .position(|row| row.entry.key() == target)
        {
            tx.focus(crate::model_picker::row_key(index), true);
        }
        true
    }

    /// Effective reasoning level to check in one entry's submenu: the
    /// stored or current level, dropped to Default when the model
    /// does not support it.
    pub fn model_effective_level(&self, entry: &ModelEntry) -> String {
        let is_current = self.config.provider == entry.provider && self.config.model == entry.model;
        let level = crate::model_picker::effective_level(
            self.session_state
                .model_reasoning_level(&entry.key())
                .as_deref(),
            is_current,
            self.config.effort.as_deref(),
        );
        let supported = self.model_supported_efforts(&entry.provider, &entry.model);
        sanitize_level(supported.as_deref(), &level)
    }
}
