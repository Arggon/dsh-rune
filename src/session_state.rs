use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostReadRecord {
    pub session_id: String,
    pub completed_turn: u64,
    pub read_turn: u64,
    pub manual_unread: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedWorktree {
    pub path: PathBuf,
    pub branch: String,
    pub head: String,
    pub repo_root: PathBuf,
}

pub const MAX_REMOVED_WORKTREES: usize = 20;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionState {
    #[serde(default)]
    pub pinned: BTreeSet<String>,
    #[serde(default)]
    pub archived: BTreeSet<String>,
    #[serde(default)]
    pub read_at: BTreeMap<String, u64>,
    #[serde(default)]
    pub manual_unread: BTreeSet<String>,
    #[serde(default = "enabled")]
    pub notifications: bool,
    #[serde(default)]
    pub mic_device_id: Option<String>,
    #[serde(default = "enabled")]
    pub sounds: bool,
    #[serde(default)]
    pub terminal_shell: String,
    #[serde(default = "default_scrollback")]
    pub terminal_scrollback: usize,
    #[serde(default)]
    pub onboarding_done: bool,
    #[serde(default = "default_inspector_width")]
    pub inspector_width: f32,
    #[serde(default)]
    pub drafts: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub draft_quotes: BTreeMap<String, Vec<crate::model::DraftQuote>>,
    #[serde(default)]
    pub accent: u8,
    #[serde(default = "default_text_font_size")]
    pub font_text_size: f32,
    #[serde(default = "default_code_font_size")]
    pub font_code_size: f32,
    #[serde(default = "default_terminal_font_size")]
    pub font_terminal_size: f32,
    #[serde(default)]
    pub font_text_family: String,
    #[serde(default)]
    pub font_code_family: String,
    #[serde(default)]
    pub font_terminal_family: String,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub keymap: BTreeMap<String, String>,
    #[serde(default)]
    pub model_favorites: BTreeSet<String>,
    #[serde(default)]
    pub model_recents: Vec<String>,
    #[serde(default)]
    pub model_hidden: BTreeSet<String>,
    #[serde(default)]
    pub model_reasoning: BTreeMap<String, String>,
    #[serde(default)]
    pub sidebar_width: Option<f32>,
    #[serde(default)]
    pub dock_by_session: BTreeMap<String, crate::dockkit::LayoutState>,
    #[serde(skip)]
    pub dock_history: BTreeMap<String, crate::dockkit::sequence::History>,
    #[serde(default)]
    pub removed_worktrees: Vec<RemovedWorktree>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontRole {
    Text,
    Code,
    Terminal,
}

impl FontRole {
    pub fn range(self) -> (f32, f32) {
        match self {
            Self::Text => (10.0, 22.0),
            Self::Code => (10.0, 16.0),
            Self::Terminal => (10.0, 20.0),
        }
    }

    pub fn default_size(self) -> f32 {
        match self {
            Self::Text => 14.0,
            Self::Code => 13.0,
            Self::Terminal => 10.5,
        }
    }
}

pub const FONT_FAMILY_CHOICES: &[(&str, &str)] = &[
    ("Default", ""),
    ("Sans", "sans"),
    ("Mono", "mono"),
    ("System mono", "system-mono"),
    ("Inter", "Inter"),
    ("IBM Plex Mono", "IBM Plex Mono"),
    ("JetBrains Mono", "JetBrains Mono"),
];

fn default_text_font_size() -> f32 {
    FontRole::Text.default_size()
}

fn default_code_font_size() -> f32 {
    FontRole::Code.default_size()
}

fn default_terminal_font_size() -> f32 {
    FontRole::Terminal.default_size()
}

fn enabled() -> bool {
    true
}

fn default_scrollback() -> usize {
    5_000
}

fn default_inspector_width() -> f32 {
    348.0
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            pinned: BTreeSet::new(),
            archived: BTreeSet::new(),
            read_at: BTreeMap::new(),
            manual_unread: BTreeSet::new(),
            notifications: true,
            sounds: true,
            mic_device_id: None,
            terminal_shell: String::new(),
            terminal_scrollback: default_scrollback(),
            onboarding_done: false,
            inspector_width: default_inspector_width(),
            drafts: std::collections::BTreeMap::new(),
            draft_quotes: BTreeMap::new(),
            accent: 0,
            font_text_size: default_text_font_size(),
            font_code_size: default_code_font_size(),
            font_terminal_size: default_terminal_font_size(),
            font_text_family: String::new(),
            font_code_family: String::new(),
            font_terminal_family: String::new(),
            language: None,
            keymap: BTreeMap::new(),
            model_favorites: BTreeSet::new(),
            model_recents: Vec::new(),
            model_hidden: BTreeSet::new(),
            model_reasoning: BTreeMap::new(),
            sidebar_width: None,
            dock_by_session: BTreeMap::new(),
            dock_history: BTreeMap::new(),
            removed_worktrees: Vec::new(),
        }
    }
}

impl SessionState {
    pub fn load() -> Self {
        let Some(path) = state_path() else {
            return Self::default();
        };
        let mut state: Self = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        crate::ui::dock_surface::sanitized_dock_by_session(&mut state.dock_by_session);
        state
    }

    pub fn sidebar_width(&self) -> f32 {
        self.sidebar_width
            .map(|w| w.clamp(200.0, 420.0))
            .unwrap_or(crate::theme::SIDEBAR_W)
    }

    pub fn save(&self) {
        if crate::entry::is_headless_run() {
            return;
        }
        let Some(path) = state_path() else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let temp = parent.join(format!(".session-state-{}", std::process::id()));
        if std::fs::write(&temp, text).is_ok() {
            let _ = std::fs::rename(temp, path);
        }
    }

    pub fn mark_read(&mut self, id: &str, modified_at: u64) {
        self.manual_unread.remove(id);
        if modified_at == 0 {
            self.save();
            return;
        }
        let previous = self.read_at.get(id).copied().unwrap_or(0);
        if modified_at > previous {
            self.read_at.insert(id.to_string(), modified_at);
            self.save();
        }
    }

    pub fn is_unread(&self, id: &str, modified_at: u64) -> bool {
        self.manual_unread.contains(id)
            || (modified_at > 0 && modified_at > self.read_at.get(id).copied().unwrap_or(0))
    }

    pub fn toggle_manual_unread(&mut self, id: &str) -> bool {
        let marked = if self.manual_unread.remove(id) {
            false
        } else {
            self.manual_unread.insert(id.to_string());
            true
        };
        self.save();
        marked
    }

    pub fn apply_host_read_records(
        &mut self,
        items: &[HostReadRecord],
        modified_at: &dyn Fn(&str) -> u64,
    ) {
        for item in items {
            if item.manual_unread {
                self.manual_unread.insert(item.session_id.clone());
            } else {
                self.manual_unread.remove(&item.session_id);
            }
            if item.completed_turn > 0 && item.read_turn >= item.completed_turn {
                let modified = modified_at(&item.session_id);
                if modified > 0 {
                    let previous = self.read_at.get(&item.session_id).copied().unwrap_or(0);
                    if modified > previous {
                        self.read_at.insert(item.session_id.clone(), modified);
                    }
                }
            }
        }
        self.save();
    }

    pub fn font_size(&self, role: FontRole) -> f32 {
        let (min, max) = role.range();
        let stored = match role {
            FontRole::Text => self.font_text_size,
            FontRole::Code => self.font_code_size,
            FontRole::Terminal => self.font_terminal_size,
        };
        stored.clamp(min, max)
    }

    pub fn bump_font_size(&mut self, role: FontRole, delta: f32) {
        let (min, max) = role.range();
        let next = (self.font_size(role) + delta).clamp(min, max);
        match role {
            FontRole::Text => self.font_text_size = next,
            FontRole::Code => self.font_code_size = next,
            FontRole::Terminal => self.font_terminal_size = next,
        }
        self.save();
    }

    pub fn font_family(&self, role: FontRole) -> &str {
        match role {
            FontRole::Text => &self.font_text_family,
            FontRole::Code => &self.font_code_family,
            FontRole::Terminal => &self.font_terminal_family,
        }
    }

    pub fn font_family_label(&self, role: FontRole) -> &'static str {
        let stored = self.font_family(role);
        FONT_FAMILY_CHOICES
            .iter()
            .find(|(_, value)| *value == stored)
            .map(|(label, _)| *label)
            .unwrap_or("Default")
    }

    pub fn cycle_font_family(&mut self, role: FontRole) {
        let stored = self.font_family(role).to_string();
        let index = FONT_FAMILY_CHOICES
            .iter()
            .position(|(_, value)| *value == stored)
            .unwrap_or(0);
        let next = FONT_FAMILY_CHOICES[(index + 1) % FONT_FAMILY_CHOICES.len()]
            .1
            .to_string();
        match role {
            FontRole::Text => self.font_text_family = next,
            FontRole::Code => self.font_code_family = next,
            FontRole::Terminal => self.font_terminal_family = next,
        }
        self.save();
    }

    pub fn shortcut_binding(&self, id: &str) -> Option<crate::keymap::Binding> {
        crate::keymap::effective_binding(&self.keymap, id)
    }

    pub fn set_shortcut(
        &mut self,
        id: &str,
        binding: crate::keymap::Binding,
    ) -> Result<(), String> {
        if crate::keymap::spec(id).is_none() {
            return Err(format!("Unknown shortcut command {id}"));
        }
        if let Some(holder) = crate::keymap::binding_conflict(&self.keymap, id, binding) {
            return Err(format!("{} already uses {}", holder, binding.display()));
        }
        self.keymap.insert(id.to_string(), binding.format());
        self.save();
        Ok(())
    }

    pub fn reset_shortcut(&mut self, id: &str) {
        self.keymap.remove(id);
        self.save();
    }

    pub fn clear_shortcut(&mut self, id: &str) {
        self.keymap.insert(id.to_string(), String::new());
        self.save();
    }

    pub fn toggle_pin(&mut self, id: &str) -> bool {
        let pinned = if self.pinned.remove(id) {
            false
        } else {
            self.pinned.insert(id.to_string());
            true
        };
        self.save();
        pinned
    }

    pub fn toggle_archive(&mut self, id: &str) -> bool {
        let archived = if self.archived.remove(id) {
            false
        } else {
            self.archived.insert(id.to_string());
            true
        };
        self.save();
        archived
    }

    pub fn record_removed_worktree(&mut self, record: RemovedWorktree) {
        self.removed_worktrees
            .retain(|existing| existing.path != record.path);
        self.removed_worktrees.push(record);
        let excess = self
            .removed_worktrees
            .len()
            .saturating_sub(MAX_REMOVED_WORKTREES);
        if excess > 0 {
            self.removed_worktrees.drain(..excess);
        }
    }

    pub fn forget_removed_worktree(&mut self, path: &Path) {
        self.removed_worktrees
            .retain(|existing| existing.path != path);
    }

    pub fn toggle_model_favorite(&mut self, key: &str) -> bool {
        let favorite = crate::model_picker::toggle_key(&mut self.model_favorites, key);
        self.save();
        favorite
    }

    pub fn record_model_recent(&mut self, key: &str) {
        crate::model_picker::record_recent(&mut self.model_recents, key);
        self.save();
    }

    pub fn toggle_model_hidden(&mut self, key: &str) -> bool {
        let hidden = crate::model_picker::toggle_key(&mut self.model_hidden, key);
        self.save();
        hidden
    }

    pub fn model_reasoning_level(&self, key: &str) -> Option<String> {
        self.model_reasoning
            .get(key)
            .map(|level| crate::model_picker::normalize_level(level))
    }

    pub fn set_model_reasoning(&mut self, key: &str, level: &str) {
        self.model_reasoning
            .insert(key.to_string(), crate::model_picker::normalize_level(level));
        self.save();
    }
}

fn state_path() -> Option<PathBuf> {
    crate::history::home().map(|home| home.join("rune").join("session-state.json"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowDot {
    Failed,
    Running,
    Unread,
    None,
}

pub fn row_dot(status: crate::model::RunStatus, unread: bool) -> RowDot {
    use crate::model::RunStatus;
    match status {
        RunStatus::Failed => RowDot::Failed,
        RunStatus::Running | RunStatus::Starting => RowDot::Running,
        RunStatus::Idle => {
            if unread {
                RowDot::Unread
            } else {
                RowDot::None
            }
        }
    }
}

#[cfg(test)]
mod tests;
