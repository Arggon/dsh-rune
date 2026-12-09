//! Client-local session preferences: pins, archive, and read marks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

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
            notifications: true,
            sounds: true,
            terminal_shell: String::new(),
            terminal_scrollback: default_scrollback(),
            onboarding_done: false,
            inspector_width: default_inspector_width(),
            drafts: std::collections::BTreeMap::new(),
            accent: 0,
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

    /// Persist the state atomically, ignoring read-only homes.
    pub fn save(&self) {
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
        if modified_at == 0 {
            return;
        }
        let previous = self.read_at.get(id).copied().unwrap_or(0);
        if modified_at > previous {
            self.read_at.insert(id.to_string(), modified_at);
            self.save();
        }
    }

    /// Whether a session changed since it was last read.
    pub fn is_unread(&self, id: &str, modified_at: u64) -> bool {
        modified_at > 0 && modified_at > self.read_at.get(id).copied().unwrap_or(0)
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
}

fn state_path() -> Option<PathBuf> {
    crate::history::home().map(|home| home.join("rune").join("session-state.json"))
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
}
