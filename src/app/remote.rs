//! Remote connection profile actions: pair, re-pair, activate, remove.
//!
//! Pairing exchanges the launch token from a pasted dsh web URL on a worker
//! thread; the stored result is the signed cookie pair only. The token lives
//! just long enough for that one exchange and is never persisted.

use std::sync::mpsc::{Receiver, Sender, channel};

use rune::Tx;

use crate::remote_profile::{ProfileStore, RemoteProfile, parse_pasted_url};

use super::App;

/// Outcome of one background pairing exchange, landed by poll.
pub(super) enum RemoteExchange {
    /// New profile paired and stored (profile id minted by the handler).
    Added {
        /// Stored profile to upsert.
        profile: RemoteProfile,
    },
    /// Existing profile cookie refreshed after a host restart.
    Repaired {
        /// Profile whose cookie changed.
        profile_id: String,
        /// Fresh cookie pair for the same origin.
        cookie_pair: String,
    },
    /// Pairing failed; message is operator-readable and secret-free.
    Failed(String),
}

impl App {
    /// Origin serving this launch when it attached to a remote Host.
    /// Cross-checked against the active profile so a profile switch that
    /// has not landed yet (or a disconnect) reads as local, never stale.
    pub fn remote_origin(&self) -> Option<&str> {
        let attached = self.remote_origin.as_deref()?;
        match self.remote_doc.active() {
            Some(active) if active.origin == attached => Some(attached),
            _ => None,
        }
    }

    /// Open an installed personalized page in the embedded browser pane:
    /// the serving Host's Web UI at the active remote origin root (the
    /// create result carries no per-page path). Local mode has no Web
    /// origin, so it refuses with the typed unavailable notice instead of
    /// fabricating a localhost URL.
    pub fn view_installed_page(&mut self, tx: &mut Tx) {
        match crate::ui::action_card::page_view_url(self.remote_origin()) {
            Some(url) => self.open_browser_url(&url, tx),
            None => self.notify(crate::t!("notify.page_view_unavailable_local"), tx),
        }
    }

    /// The profile store for the local home, when a home resolves.
    pub(super) fn remote_store(&self) -> Option<ProfileStore> {
        ProfileStore::from_local_home()
    }

    /// Persist the in-memory profile document; notify on failure.
    pub(super) fn save_remote_doc(&mut self, tx: &mut Tx) -> bool {
        let Some(store) = self.remote_store() else {
            self.notify(crate::t!("notify.no_harness_home_profile"), tx);
            return false;
        };
        if self.remote_doc.version == 0 {
            self.remote_doc.version = 1;
        }
        match store.save(&self.remote_doc) {
            Ok(()) => true,
            Err(error) => {
                self.notify(
                    crate::t!(
                        "notify.error.could_not_save_connection_profiles",
                        error = error
                    ),
                    tx,
                );
                false
            }
        }
    }

    /// Pair a new profile from the pasted host URL draft (token included).
    pub fn add_remote_profile(&mut self, tx: &mut Tx) {
        let raw = self.remote_url_draft.text.clone();
        let (origin, token) = match parse_pasted_url(&raw) {
            Ok(pair) => pair,
            Err(error) => {
                self.notify(format!("{error}"), tx);
                return;
            }
        };
        let Some(token) = token else {
            self.notify(crate::t!("notify.paste_full_url"), tx);
            return;
        };
        let profile = RemoteProfile {
            id: uuid::Uuid::new_v4().to_string(),
            name: origin_name(&origin),
            origin: origin.clone(),
            cookie_pair: String::new(),
        };
        self.spawn_exchange(origin, token, ExchangeMode::Add(profile), tx);
    }

    /// Re-pair the active profile using a fresh token from the URL draft.
    /// Needed after a host restart: launch tokens and API peers are
    /// per-process, so the stored cookie stops authenticating.
    pub fn repair_remote_profile(&mut self, tx: &mut Tx) {
        let Some(active) = self.remote_doc.active().cloned() else {
            self.notify(crate::t!("notify.no_active_profile_repair"), tx);
            return;
        };
        let raw = self.remote_url_draft.text.clone();
        let (origin, token) = match parse_pasted_url(&raw) {
            Ok(pair) => pair,
            Err(error) => {
                self.notify(format!("{error}"), tx);
                return;
            }
        };
        if origin != active.origin {
            self.notify(crate::t!("notify.url_different_host"), tx);
            return;
        }
        let Some(token) = token else {
            self.notify(crate::t!("notify.paste_fresh_url"), tx);
            return;
        };
        self.spawn_exchange(origin, token, ExchangeMode::Repair(active.id), tx);
    }

    /// Make one stored profile active and restart onto it.
    pub fn set_active_remote(&mut self, id: &str, tx: &mut Tx) {
        if !self
            .remote_doc
            .profiles
            .iter()
            .any(|profile| profile.id == id)
        {
            return;
        }
        self.remote_doc.active_id = Some(id.to_owned());
        if self.save_remote_doc(tx) {
            self.restart_runtime(tx);
        }
    }

    /// Remove one stored profile; restart locally when it was serving.
    pub fn remove_remote(&mut self, id: &str, tx: &mut Tx) {
        let was_active = self.remote_doc.active_id.as_deref() == Some(id);
        self.remote_doc.remove(id);
        if !self.save_remote_doc(tx) {
            return;
        }
        self.notify(crate::t!("notify.connection_profile_removed"), tx);
        if was_active && self.remote_origin.is_some() {
            self.restart_runtime(tx);
        }
    }

    /// Disconnect the remote profile and restart on the local runtime.
    pub fn disconnect_remote(&mut self, tx: &mut Tx) {
        if self.remote_doc.active_id.is_none() && self.remote_origin.is_none() {
            self.notify(crate::t!("notify.no_remote_profile"), tx);
            return;
        }
        self.remote_doc.active_id = None;
        if !self.save_remote_doc(tx) {
            return;
        }
        self.restart_runtime(tx);
    }

    fn spawn_exchange(&mut self, origin: String, token: String, mode: ExchangeMode, tx: &mut Tx) {
        let (sender, receiver): (Sender<RemoteExchange>, Receiver<RemoteExchange>) = channel();
        self.remote_exchange_rx = Some(receiver);
        self.notify(crate::t!("notify.pairing_host"), tx);
        let _ = std::thread::Builder::new()
            .name("dsh-rune-pair".into())
            .spawn(move || {
                let outcome = match crate::runtime::remote_connect(&origin, &token) {
                    Ok(cookie_pair) => match mode {
                        ExchangeMode::Add(mut profile) => {
                            profile.cookie_pair = cookie_pair;
                            RemoteExchange::Added { profile }
                        }
                        ExchangeMode::Repair(profile_id) => RemoteExchange::Repaired {
                            profile_id,
                            cookie_pair,
                        },
                    },
                    Err(message) => {
                        RemoteExchange::Failed(format!("Pairing with {origin} failed · {message}"))
                    }
                };
                let _ = sender.send(outcome);
            });
    }

    /// Land one finished pairing exchange (called from poll).
    pub(super) fn apply_remote_exchange(&mut self, outcome: RemoteExchange, tx: &mut Tx) {
        match outcome {
            RemoteExchange::Added { profile } => {
                let origin = profile.origin.clone();
                self.remote_doc.upsert(profile);
                self.remote_doc.active_id = self
                    .remote_doc
                    .profiles
                    .iter()
                    .find(|stored| stored.origin == origin)
                    .map(|stored| stored.id.clone());
                if self.save_remote_doc(tx) {
                    self.notify(crate::t!("notify.host_paired"), tx);
                    self.restart_runtime(tx);
                }
            }
            RemoteExchange::Repaired {
                profile_id,
                cookie_pair,
            } => {
                if let Some(profile) = self
                    .remote_doc
                    .profiles
                    .iter_mut()
                    .find(|stored| stored.id == profile_id)
                {
                    profile.cookie_pair = cookie_pair;
                }
                if self.save_remote_doc(tx) {
                    self.notify(crate::t!("notify.host_repaired"), tx);
                    self.restart_runtime(tx);
                }
            }
            RemoteExchange::Failed(message) => self.notify(message, tx),
        }
    }
}

enum ExchangeMode {
    Add(RemoteProfile),
    Repair(String),
}

/// Display name for a new profile: its authority.
fn origin_name(origin: &str) -> String {
    origin.split("://").nth(1).unwrap_or(origin).to_owned()
}
