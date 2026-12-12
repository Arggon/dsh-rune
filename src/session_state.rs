//! Client-local session preferences: pins, archive, and read marks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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

/// One locally removed worktree, recorded so it can be restored at
/// the same directory: its branch when the branch still exists,
/// otherwise a new branch of the same name at `head`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedWorktree {
    /// Recorded checkout directory (inside the repo worktree pool).
    pub path: PathBuf,
    /// Branch the checkout was on at removal.
    pub branch: String,
    /// Commit the checkout was at (`HEAD` from `git worktree list`);
    /// empty when unknown.
    pub head: String,
    /// Repository top level the checkout belonged to.
    pub repo_root: PathBuf,
}

/// Maximum locally removed worktrees kept for restore; the newest
/// records win.
pub const MAX_REMOVED_WORKTREES: usize = 20;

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
    /// Selected microphone device id for capture; `None` is the system
    /// default input (Web `selected.id ''`), and an id no longer present
    /// falls back to the default row on read, never an error.
    #[serde(default)]
    pub mic_device_id: Option<String>,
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
    /// Atomic quote spans per session draft, in UTF-16 coordinates
    /// (Web `DraftQuote` mirror; see `model::DraftQuote`). Spans are
    /// re-validated against the draft text on restore; mismatches drop.
    #[serde(default)]
    pub draft_quotes: BTreeMap<String, Vec<crate::model::DraftQuote>>,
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
    /// Persisted sidebar width in points; `None` keeps the theme default.
    #[serde(default)]
    pub sidebar_width: Option<f32>,
    /// Dockkit inspector layout by session id. Entries are validated on
    /// load (see `ui::dock_surface::layout_is_valid`); invalid entries are
    /// dropped, absent ones seed from the current inspector tabs.
    #[serde(default)]
    pub dock_by_session: BTreeMap<String, crate::dockkit::LayoutState>,
    /// Per-session dock undo history. Runtime-only (`#[serde(skip)]`):
    /// Web persists only the layout and mint, restoring with
    /// `EMPTY_HISTORY` (`ui-sidebar-right/persistence.ts`), so history
    /// lives beside `dock_by_session` but never serializes.
    #[serde(skip)]
    pub dock_history: BTreeMap<String, crate::dockkit::sequence::History>,
    /// Locally removed worktrees kept for restore (path, branch,
    /// head, repo root), oldest first; see `record_removed_worktree`.
    #[serde(default)]
    pub removed_worktrees: Vec<RemovedWorktree>,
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
    /// Load the state file, returning defaults when it is absent or unreadable.
    /// Persisted dock layouts that fail reference validation are dropped
    /// (per session), never panicking the whole load.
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

    /// Effective sidebar width: the persisted drag width, else the theme const.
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
        FONT_FAMILY_CHOICES
            .iter()
            .find(|(_, value)| *value == stored)
            .map(|(label, _)| *label)
            .unwrap_or("Default")
    }

    /// Advance one role family to the next catalog choice, wrapping, and persist.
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

    /// Effective shortcut binding for one catalog command.
    pub fn shortcut_binding(&self, id: &str) -> Option<crate::keymap::Binding> {
        crate::keymap::effective_binding(&self.keymap, id)
    }

    /// Assign a binding to one catalog command and persist it.
    ///
    /// Fails when the command is unknown or the binding conflicts with
    /// another effective binding or a fixed key.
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

    /// Record a removed worktree for later restore: dedups by path
    /// (the newest record wins) and keeps only the last
    /// `MAX_REMOVED_WORKTREES`. The caller persists with `save()`.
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

    /// Forget a removed-worktree record by path. The caller persists
    /// with `save()`.
    pub fn forget_removed_worktree(&mut self, path: &Path) {
        self.removed_worktrees
            .retain(|existing| existing.path != path);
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
