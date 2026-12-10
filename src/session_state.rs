//! Client-local session preferences: pins, archive, and read marks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One Host-shared reading record as the session-status wire returns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostReadRecord {
    /// Session identity.
    pub session_id: String,
    /// Latest turn completed on the Host; 0 when none did.
    pub completed_turn: u64,
    /// Latest turn confirmed read by any client.
    pub read_turn: u64,
    /// Whether a client explicitly marked the session unread.
    pub manual_unread: bool,
}

/// Persisted session preferences kept outside the Host stores.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionState {
    /// Pinned session ids.
    #[serde(default)]
    pub pinned: BTreeSet<String>,
    /// Locally archived session ids.
    #[serde(default)]
    pub archived: BTreeSet<String>,
    /// Last read log modification time in Unix epoch milliseconds.
    #[serde(default)]
    pub read_at: BTreeMap<String, u64>,
    /// Sessions the user manually marked unread, overriding the read time.
    #[serde(default)]
    pub manual_unread: BTreeSet<String>,
    /// Whether desktop notifications are enabled.
    #[serde(default = "enabled")]
    pub notifications: bool,
    /// Whether attention sounds play with notifications.
    #[serde(default = "enabled")]
    pub sounds: bool,
    /// Shell path for new terminals; empty uses the platform default.
    #[serde(default)]
    pub terminal_shell: String,
    /// Retained scrollback lines for new terminals.
    #[serde(default = "default_scrollback")]
    pub terminal_scrollback: usize,
    /// Whether the first-run onboarding card was dismissed.
    #[serde(default)]
    pub onboarding_done: bool,
    /// Inspector dock width in points.
    #[serde(default = "default_inspector_width")]
    pub inspector_width: f32,
    /// Unsent composer drafts by session id.
    #[serde(default)]
    pub drafts: std::collections::BTreeMap<String, String>,
    /// Accent preset index.
    #[serde(default)]
    pub accent: u8,
    /// Conversation text font size in points.
    #[serde(default = "default_text_font_size")]
    pub font_text_size: f32,
    /// Code font size in points.
    #[serde(default = "default_code_font_size")]
    pub font_code_size: f32,
    /// Sidebar terminal font size in points.
    #[serde(default = "default_terminal_font_size")]
    pub font_terminal_size: f32,
    /// Conversation text family choice; empty keeps the built-in sans.
    #[serde(default)]
    pub font_text_family: String,
    /// Code family choice; empty keeps the built-in mono.
    #[serde(default)]
    pub font_code_family: String,
    /// Sidebar terminal family choice; empty keeps the built-in mono.
    #[serde(default)]
    pub font_terminal_family: String,
    /// Interface language catalog id (for example `en` or `zh`);
    /// absent means detect from the system at startup.
    #[serde(default)]
    pub language: Option<String>,
    /// Shortcut overrides by command id, serialized bindings; an empty
    /// value means the command was cleared and has no binding.
    #[serde(default)]
    pub keymap: BTreeMap<String, String>,
    /// Favorite model keys; see the model picker key encoding.
    #[serde(default)]
    pub model_favorites: BTreeSet<String>,
    /// Recent model keys, most recent first, capped by the picker.
    #[serde(default)]
    pub model_recents: Vec<String>,
    /// Hidden model keys excluded from the picker until re-enabled.
    #[serde(default)]
    pub model_hidden: BTreeSet<String>,
    /// Stored reasoning level by model key; absent means no stored level.
    #[serde(default)]
    pub model_reasoning: BTreeMap<String, String>,
}

/// One configurable font role: conversation text, code, or the sidebar terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontRole {
    /// Conversation content text.
    Text,
    /// Code blocks, inline code, and tool output.
    Code,
    /// The sidebar terminal.
    Terminal,
}

impl FontRole {
    /// Accepted size range in points, mirroring the Web ui-theme ranges.
    pub fn range(self) -> (f32, f32) {
        match self {
            Self::Text => (10.0, 22.0),
            Self::Code => (10.0, 16.0),
            Self::Terminal => (10.0, 20.0),
        }
    }

    /// Default size: the Web text default, and the Rune code/terminal baselines.
    pub fn default_size(self) -> f32 {
        match self {
            Self::Text => 14.0,
            Self::Code => 13.0,
            Self::Terminal => 10.5,
        }
    }
}

/// Font family choices offered in settings, as (label, stored value) pairs.
///
/// Named families resolve only through this catalog because the framework
/// family type holds a static name; an unlisted stored value falls back to
/// the role default.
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

/// Default retained terminal scrollback.
fn default_scrollback() -> usize {
    5_000
}

/// Default inspector dock width.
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
            terminal_shell: String::new(),
            terminal_scrollback: default_scrollback(),
            onboarding_done: false,
            inspector_width: default_inspector_width(),
            drafts: std::collections::BTreeMap::new(),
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
        }
    }
}

impl SessionState {
    /// Load the state file, returning defaults when it is absent or unreadable.
    pub fn load() -> Self {
        let Some(path) = state_path() else {
            return Self::default();
        };
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Persist the state atomically, ignoring read-only homes and headless runs.
    pub fn save(&self) {
        if save_is_suppressed(crate::entry::is_headless_run()) {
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

    /// Mark one session read at its current modification time.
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

    /// Whether a session changed since it was last read, or was manually marked.
    pub fn is_unread(&self, id: &str, modified_at: u64) -> bool {
        self.manual_unread.contains(id)
            || (modified_at > 0 && modified_at > self.read_at.get(id).copied().unwrap_or(0))
    }

    /// Toggle the manual unread mark; returns the new marked state.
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

    /// Overlay Host-shared reading records onto the local read state.
    ///
    /// The manual mark follows the Host record exactly. A record read
    /// through its latest completed turn also advances the local read
    /// time to the session's current modification time, so the local
    /// unread derivation agrees until newer activity lands. Sessions
    /// absent from the records keep their local state untouched.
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

    /// Font size for one role, clamped to its accepted range.
    pub fn font_size(&self, role: FontRole) -> f32 {
        let (min, max) = role.range();
        let stored = match role {
            FontRole::Text => self.font_text_size,
            FontRole::Code => self.font_code_size,
            FontRole::Terminal => self.font_terminal_size,
        };
        stored.clamp(min, max)
    }

    /// Step one role font size by `delta` points, clamped, and persist.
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

    /// Stored family choice for one role.
    pub fn font_family(&self, role: FontRole) -> &str {
        match role {
            FontRole::Text => &self.font_text_family,
            FontRole::Code => &self.font_code_family,
            FontRole::Terminal => &self.font_terminal_family,
        }
    }

    /// Display label for one role family choice.
    pub fn font_family_label(&self, role: FontRole) -> &'static str {
        let stored = self.font_family(role);
        FONT_FAMILY_CHOICES.iter().find(|(_, value)| *value == stored).map(|(label, _)| *label).unwrap_or("Default")
    }

    /// Advance one role family to the next catalog choice, wrapping, and persist.
    pub fn cycle_font_family(&mut self, role: FontRole) {
        let stored = self.font_family(role).to_string();
        let index = FONT_FAMILY_CHOICES.iter().position(|(_, value)| *value == stored).unwrap_or(0);
        let next = FONT_FAMILY_CHOICES[(index + 1) % FONT_FAMILY_CHOICES.len()].1.to_string();
        match role {
            FontRole::Text => self.font_text_family = next,
            FontRole::Code => self.font_code_family = next,
            FontRole::Terminal => self.font_terminal_family = next,
        }
        self.save();
    }

    /// Effective shortcut binding for one catalog command.
    pub fn shortcut_binding(&self, id: &str) -> Option<crate::keymap::Binding> {
        crate::keymap::effective_binding(&self.keymap, id)
    }

    /// Assign a binding to one catalog command and persist it.
    ///
    /// Fails when the command is unknown or the binding conflicts with
    /// another effective binding or a fixed key.
    pub fn set_shortcut(&mut self, id: &str, binding: crate::keymap::Binding) -> Result<(), String> {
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

    /// Drop one command override, restoring its catalog default, and persist.
    pub fn reset_shortcut(&mut self, id: &str) {
        self.keymap.remove(id);
        self.save();
    }

    /// Clear one command binding entirely and persist.
    pub fn clear_shortcut(&mut self, id: &str) {
        self.keymap.insert(id.to_string(), String::new());
        self.save();
    }

    /// Toggle a pin and persist.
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

    /// Toggle archive state and persist.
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

    /// Toggle one model favorite and persist; returns the new state.
    pub fn toggle_model_favorite(&mut self, key: &str) -> bool {
        let favorite = crate::model_picker::toggle_key(&mut self.model_favorites, key);
        self.save();
        favorite
    }

    /// Record one model selection as most recent and persist.
    pub fn record_model_recent(&mut self, key: &str) {
        crate::model_picker::record_recent(&mut self.model_recents, key);
        self.save();
    }

    /// Toggle one model hidden mark and persist; returns the new state.
    pub fn toggle_model_hidden(&mut self, key: &str) -> bool {
        let hidden = crate::model_picker::toggle_key(&mut self.model_hidden, key);
        self.save();
        hidden
    }

    /// Stored reasoning level for one model key, normalized.
    pub fn model_reasoning_level(&self, key: &str) -> Option<String> {
        self.model_reasoning
            .get(key)
            .map(|level| crate::model_picker::normalize_level(level))
    }

    /// Store the reasoning level chosen for one model and persist.
    pub fn set_model_reasoning(&mut self, key: &str, level: &str) {
        self.model_reasoning
            .insert(key.to_string(), crate::model_picker::normalize_level(level));
        self.save();
    }
}

/// Whether persisting is suppressed for this run. Headless scene and script
/// runs render fixture state and must not write the real state file.
fn save_is_suppressed(headless: bool) -> bool { headless }

fn state_path() -> Option<PathBuf> {
    crate::history::home().map(|home| home.join("rune").join("session-state.json"))
}

/// Sidebar row dot kinds in priority order: failed, then running, then unread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowDot {
    /// The session runtime failed.
    Failed,
    /// The session is working or starting.
    Running,
    /// The session has unread activity and no higher-priority state.
    Unread,
    /// No dot.
    None,
}

/// Pick the one sidebar dot for a session row by priority.
pub fn row_dot(status: crate::model::RunStatus, unread: bool) -> RowDot {
    use crate::model::RunStatus;
    match status {
        RunStatus::Failed => RowDot::Failed,
        RunStatus::Running | RunStatus::Starting => RowDot::Running,
        RunStatus::Idle => if unread { RowDot::Unread } else { RowDot::None },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unread_compares_log_time_with_the_last_read_mark() {
        let mut state = SessionState::default();
        assert!(state.is_unread("session-a", 10));
        state.read_at.insert("session-a".into(), 10);
        assert!(!state.is_unread("session-a", 10));
        assert!(!state.is_unread("session-a", 9));
        assert!(state.is_unread("session-a", 11));
    }

    #[test]
    fn host_records_overlay_manual_mark_and_read_through() {
        let mut state = SessionState::default();
        state.manual_unread.insert("session-a".to_string());
        state.apply_host_read_records(
            &[
                HostReadRecord { session_id: "session-a".to_string(), completed_turn: 3, read_turn: 3, manual_unread: false },
                HostReadRecord { session_id: "session-b".to_string(), completed_turn: 2, read_turn: 1, manual_unread: true },
                HostReadRecord { session_id: "session-c".to_string(), completed_turn: 0, read_turn: 0, manual_unread: false },
            ],
            &|id| if id == "session-a" { 42 } else { 0 },
        );
        assert!(!state.manual_unread.contains("session-a"), "host read clears the local manual mark");
        assert!(!state.is_unread("session-a", 42), "read-through advances the local read time");
        assert!(state.manual_unread.contains("session-b"), "host manual unread lands locally");
        assert_eq!(state.read_at.get("session-c"), None, "no completed turn advances nothing");
    }

    #[test]
    fn manual_unread_overrides_the_read_mark_until_read_again() {
        let mut state = SessionState::default();
        state.read_at.insert("session-a".into(), 10);
        assert!(state.toggle_manual_unread("session-a"));
        assert!(state.is_unread("session-a", 10));
        assert!(state.is_unread("session-a", 0));
        state.mark_read("session-a", 10);
        assert!(!state.is_unread("session-a", 10));
        state.toggle_manual_unread("session-a");
        assert_eq!(state.manual_unread.len(), 1);
    }

    #[test]
    fn row_dot_prefers_failed_then_running_then_unread() {
        use crate::model::RunStatus;
        assert_eq!(row_dot(RunStatus::Failed, true), RowDot::Failed);
        assert_eq!(row_dot(RunStatus::Running, true), RowDot::Running);
        assert_eq!(row_dot(RunStatus::Starting, true), RowDot::Running);
        assert_eq!(row_dot(RunStatus::Idle, true), RowDot::Unread);
        assert_eq!(row_dot(RunStatus::Idle, false), RowDot::None);
    }

    #[test]
    fn font_roles_clamp_to_web_ranges_and_cycle_families() {
        let mut state = SessionState::default();
        assert_eq!(state.font_size(FontRole::Text), 14.0);
        assert_eq!(state.font_size(FontRole::Code), 13.0);
        assert_eq!(state.font_size(FontRole::Terminal), 10.5);
        state.font_code_size = 99.0;
        assert_eq!(state.font_size(FontRole::Code), 16.0);
        state.bump_font_size(FontRole::Code, 1.0);
        assert_eq!(state.font_code_size, 16.0);
        state.bump_font_size(FontRole::Text, -100.0);
        assert_eq!(state.font_size(FontRole::Text), 10.0);
        assert_eq!(state.font_family_label(FontRole::Terminal), "Default");
        state.cycle_font_family(FontRole::Terminal);
        assert_eq!(state.font_family(FontRole::Terminal), "sans");
        for _ in 0..FONT_FAMILY_CHOICES.len() - 1 {
            state.cycle_font_family(FontRole::Terminal);
        }
        assert_eq!(state.font_family(FontRole::Terminal), "");
        // Persisted bumps above wrote the real state file; restore defaults.
        state.font_text_size = FontRole::Text.default_size();
        state.font_code_size = FontRole::Code.default_size();
        state.font_terminal_size = FontRole::Terminal.default_size();
        state.font_text_family.clear();
        state.font_code_family.clear();
        state.font_terminal_family.clear();
        state.save();
    }

    #[test]
    fn state_without_font_fields_loads_role_defaults() {
        let state: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
        assert_eq!(state.font_text_size, 14.0);
        assert_eq!(state.font_code_size, 13.0);
        assert_eq!(state.font_terminal_size, 10.5);
        assert!(state.font_text_family.is_empty());
    }

    #[test]
    fn language_round_trips_and_absent_field_means_detect() {
        let mut state = SessionState::default();
        assert_eq!(state.language, None);
        state.language = Some("zh".into());
        let text = serde_json::to_string(&state).expect("serialize");
        let loaded: SessionState = serde_json::from_str(&text).expect("round trip");
        assert_eq!(loaded.language.as_deref(), Some("zh"));
        let legacy: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
        assert_eq!(legacy.language, None);
    }

    #[test]
    fn state_without_manual_unread_field_still_loads() {
        let state: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
        assert!(state.manual_unread.is_empty());
        assert!(state.pinned.contains("s"));
    }

    #[test]
    fn legacy_state_without_model_picker_fields_loads_defaults() {
        let state: SessionState = serde_json::from_str("{\"pinned\":[\"s\"]}").expect("legacy state");
        assert!(state.model_favorites.is_empty());
        assert!(state.model_recents.is_empty());
        assert!(state.model_hidden.is_empty());
        assert!(state.model_reasoning.is_empty());
    }

    #[test]
    fn model_picker_state_survives_a_temp_file_round_trip() {
        let mut state = SessionState::default();
        let favorite = crate::model_picker::model_key("deepseek-official", "deepseek-v4-pro");
        let recent = crate::model_picker::model_key("acme", "acme-fast");
        state.model_favorites.insert(favorite.clone());
        state.model_recents = vec![recent.clone(), favorite.clone()];
        state.model_hidden.insert(recent.clone());
        state.model_reasoning.insert(favorite.clone(), "high".into());
        let path = std::env::temp_dir().join(format!("dsh-rune-session-state-{}.json", std::process::id()));
        std::fs::write(&path, serde_json::to_string_pretty(&state).unwrap()).unwrap();
        let loaded: SessionState = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(loaded.model_favorites.contains(&favorite));
        assert_eq!(loaded.model_recents, vec![recent, favorite.clone()]);
        assert!(!loaded.model_hidden.is_empty());
        assert_eq!(loaded.model_reasoning_level(&favorite), Some("high".to_string()));
    }

    #[test]
    fn model_picker_methods_toggle_record_and_normalize() {
        let mut state = SessionState::default();
        let key = crate::model_picker::model_key("deepseek-official", "deepseek-flash");
        assert!(state.toggle_model_favorite(&key));
        assert!(!state.toggle_model_favorite(&key));
        state.record_model_recent(&key);
        state.record_model_recent(&key);
        assert_eq!(state.model_recents, vec![key.clone()], "recents dedup on record");
        assert!(state.toggle_model_hidden(&key));
        state.set_model_reasoning(&key, "off");
        assert_eq!(state.model_reasoning_level(&key), Some("default".to_string()));
        state.set_model_reasoning(&key, "MAX");
        assert_eq!(state.model_reasoning_level(&key), Some("max".to_string()));
        // Methods above persisted to the real state file; restore defaults.
        state.model_favorites.clear();
        state.model_recents.clear();
        state.model_hidden.clear();
        state.model_reasoning.clear();
        state.save();
    }

    #[test]
    fn headless_runs_suppress_saves_but_gui_runs_do_not() {
        assert!(save_is_suppressed(true));
        assert!(!save_is_suppressed(false));
    }
}
