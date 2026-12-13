//! Expanded-reasoning (CoT) translation: limits-gated fragments and folds.
//!
//! Port of Web `ReasoningTranslation` (`client/translation.ts`): reasoning
//! is split into paragraph fragments, translated sequentially one request
//! at a time, and published progressively — translated fragments appear in
//! place while the rest (and the original block above) stays original.
//! Rune keeps the always-visible original above the translation append.

pub(crate) mod fragments;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rune::Tx;
use serde_json::Value;

use super::App;
pub(crate) use fragments::{Fragment, reasoning_fragments};

/// Default UTF-16 limit used until a limits snapshot lands (Host default).
pub(crate) const DEFAULT_MAX_TEXT_CHARS: u64 = 4_000;

fn text_hash(text: &str) -> u64 {
    // FNV-1a 64: stable across runs, enough to key the block cache.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Cache key: session, turn, and a hash of the exact reasoning text.
#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CotKey {
    pub session_id: String,
    pub turn_index: u32,
    pub text_hash: u64,
}

impl CotKey {
    pub fn new(session_id: &str, turn_index: u32, text: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            turn_index,
            text_hash: text_hash(text),
        }
    }
}

/// Per-block run state (Web `ReasoningTranslation` fields).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CotBlock {
    /// Fragments of the snapshot this run translates.
    pub fragments: Vec<Fragment>,
    /// Original text of that snapshot (identity guard on fold).
    pub source: String,
    /// Whether the source tail may still grow (running reasoning).
    pub running: bool,
    /// A fragment request for this block is in flight.
    pub pending: bool,
    /// The last request failed; `retry` resumes the loop.
    pub failed: bool,
}

impl CotBlock {
    pub fn new(source: &str, running: bool, max_text_chars: u64) -> Self {
        Self {
            fragments: reasoning_fragments(source, running, max_text_chars),
            source: source.to_string(),
            running,
            pending: false,
            failed: false,
        }
    }
}

/// Per-block translation outcome shown under the original reasoning.
/// `Ready` carries the Web emit text (cached fragments substituted,
/// the rest original), rebuilt after every fragment lands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CotState {
    Loading,
    Ready(String),
    Failed,
}

/// Which block one in-flight translate request belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CotPending {
    pub key: CotKey,
    pub fragment_text: String,
}

/// Parsed `cotTranslation/limits` snapshot (Host preferences + limit).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CotLimits {
    pub provider: String,
    pub target_language: String,
    pub max_text_chars: u64,
    pub available_providers: Vec<String>,
}

impl Default for CotLimits {
    fn default() -> Self {
        Self {
            provider: String::new(),
            target_language: "auto".to_string(),
            max_text_chars: DEFAULT_MAX_TEXT_CHARS,
            available_providers: Vec::new(),
        }
    }
}

/// Translate-state owned by the App: limits, caches, pending, view toggles.
#[derive(Clone, Debug, Default)]
pub(crate) struct CotTranslationState {
    pub limits: CotLimits,
    pub limits_request: Option<u64>,
    /// Blocks opted into translation view (rendering key includes text hash).
    pub shown: BTreeSet<String>,
    pub cache: BTreeMap<CotKey, CotState>,
    /// Per-block sequential-run state.
    pub blocks: BTreeMap<CotKey, CotBlock>,
    /// Translation by exact fragment text, shared across blocks (Web cache).
    pub fragment_cache: HashMap<String, String>,
    /// Request id -> the fragment it was issued for.
    pub pending: HashMap<u64, CotPending>,
    /// Newest request id per block; older ids are dropped on arrival.
    pub latest: HashMap<CotKey, u64>,
}

/// Parse the Host limits snapshot; `None` on any missing required field.
pub(crate) fn parse_cot_limits(value: &Value) -> Option<CotLimits> {
    let preferences = value.get("preferences")?;
    let provider = preferences.get("provider")?.as_str()?.to_string();
    let target_language = preferences
        .get("targetLanguage")
        .and_then(Value::as_str)
        .unwrap_or("auto")
        .to_string();
    let max_text_chars = value.get("maxTextChars")?.as_u64()?;
    let available_providers = value
        .get("availableProviders")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    Some(CotLimits {
        provider,
        target_language,
        max_text_chars,
        available_providers,
    })
}

/// Parse a translate result: the Host returns the translated string bare.
pub(crate) fn parse_cot_translation(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

impl App {
    /// View key for one block; embeds the text hash so edited reasoning
    /// never shows a stale translation or toggle.
    pub(crate) fn cot_view_key(session_id: &str, turn_index: u32, text: &str) -> String {
        format!("{session_id}:{turn_index}:{}", text_hash(text))
    }

    /// Fetch limits once per toggle when none is in flight (refresh-based
    /// invalidation, no subscription — mirrors the row-8 precedent).
    pub(crate) fn request_cot_limits(&mut self, tx: &mut Tx) {
        if self.cot.limits_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.cot.limits_request = Some(bridge.cot_translation_limits());
        tx.instant();
    }

    /// Web `invalidate()` minimal mirror: mark limits stale by clearing
    /// them, then refetch once when an expanded or pending block needs
    /// them. An in-flight limits request is left alone — its fold lands
    /// fresh limits and drives waiting blocks. Returns true when limits
    /// were cleared or a refetch is (now) in flight.
    pub(crate) fn invalidate_cot_limits(&mut self, tx: &mut Tx) -> bool {
        let had_limits = self.cot.limits != CotLimits::default();
        let in_flight = self.cot.limits_request.is_some();
        self.cot.limits = CotLimits::default();
        let wants = !self.cot.shown.is_empty() || self.cot.blocks.values().any(|b| b.pending);
        let mut dispatched = false;
        if wants && !in_flight {
            self.request_cot_limits(tx);
            dispatched = self.cot.limits_request.is_some();
        }
        had_limits || dispatched || (in_flight && wants)
    }

    /// The `sessionId` rides every fragment translate (Host durable reuse
    /// + paid routes require it); empty session ids refuse before dispatch.
    ///   `running` marks a still-streaming turn: its last paragraph stays
    ///   incomplete and is never sent (Web `running` semantics).
    pub(crate) fn toggle_cot_translation(
        &mut self,
        session_id: &str,
        turn_index: u32,
        text: &str,
        running: bool,
        tx: &mut Tx,
    ) {
        let key = CotKey::new(session_id, turn_index, text);
        let view = Self::cot_view_key(session_id, turn_index, text);
        if self.cot.shown.contains(&view) {
            self.cot.shown.remove(&view);
            tx.instant();
            return;
        }
        self.cot.shown.insert(view);
        if self.cot.cache.contains_key(&key) {
            // Settle adoption: the text is identical, but `running` may
            // have flipped since the snapshot (no-op when unchanged).
            self.update_cot_block(key, text, running, tx);
            tx.instant();
            return;
        }
        // Growth adoption: an older snapshot of this turn's reasoning is
        // a strict prefix of the current text (append-only streaming).
        // Adopt it instead of starting a fresh block so an in-flight
        // fragment and the failed state survive the toggle.
        let adoptable = self
            .cot
            .blocks
            .iter()
            .filter(|(other, block)| {
                other.session_id == key.session_id
                    && other.turn_index == key.turn_index
                    && !block.source.is_empty()
                    && block.source != text
                    && text.starts_with(&block.source)
            })
            .max_by_key(|(_, block)| block.source.len())
            .map(|(other, _)| other.clone());
        if let Some(old) = adoptable {
            self.update_cot_block(old, text, running, tx);
            return;
        }
        self.cot.cache.insert(key.clone(), CotState::Loading);
        self.cot.blocks.insert(
            key.clone(),
            CotBlock::new(text, running, self.cot.limits.max_text_chars),
        );
        // Toggle on: refresh limits first; the fold dispatches the first
        // fragment once limits land (same shape as the speech catalog).
        if self.cot.limits.provider.is_empty() {
            self.request_cot_limits(tx);
            if self.cot.limits_request.is_some() {
                tx.instant();
                return;
            }
        }
        self.drive_cot_block(key, tx);
    }

    /// Web `ReasoningTranslation.update`: re-adopt the current source for
    /// a block whose text grew or whose turn settled since its snapshot.
    /// Fragments are rebuilt at the current limits; the fragment-text
    /// cache is shared, so completed fragments keep their translations
    /// and only newly completed ones dispatch. An unchanged
    /// `(source, running)` is a no-op. A failed block stays failed (Web
    /// `run` early-returns on `failed`) until `retry_cot_translation`;
    /// newly completed fragments meanwhile stay original. A fragment
    /// already in flight keeps its request: its pending entry is
    /// re-keyed so the fold lands on the adopted block (Web caches the
    /// awaited translation by text and re-scans the new fragments).
    pub(crate) fn update_cot_block(
        &mut self,
        key: CotKey,
        source: &str,
        running: bool,
        tx: &mut Tx,
    ) {
        let Some(block) = self.cot.blocks.get(&key) else {
            return;
        };
        if block.source == source && block.running == running {
            return;
        }
        let (failed, pending) = (block.failed, block.pending);
        let old_view = Self::cot_view_key(&key.session_id, key.turn_index, &block.source);
        let was_shown = self.cot.shown.remove(&old_view);
        let mut block = self.cot.blocks.remove(&key).expect("checked above");
        block.fragments = reasoning_fragments(source, running, self.cot.limits.max_text_chars);
        block.source = source.to_string();
        block.running = running;
        let adopted = CotKey::new(&key.session_id, key.turn_index, source);
        if let Some(id) = self.cot.latest.remove(&key) {
            self.cot.latest.insert(adopted.clone(), id);
        }
        for entry in self.cot.pending.values_mut() {
            if entry.key == key {
                entry.key = adopted.clone();
            }
        }
        self.cot.cache.remove(&key);
        if was_shown {
            self.cot.shown.insert(Self::cot_view_key(
                &adopted.session_id,
                adopted.turn_index,
                source,
            ));
        }
        self.cot.blocks.insert(adopted.clone(), block);
        if failed {
            self.cot.cache.insert(adopted, CotState::Failed);
            tx.instant();
            return;
        }
        if self.cot.limits.provider.is_empty() {
            self.cot.cache.insert(adopted.clone(), CotState::Loading);
            self.request_cot_limits(tx);
            tx.instant();
            return;
        }
        if pending {
            // Publish the adopted emit now; the fold drives the next
            // fragment when the in-flight request lands.
            if self.cot.fragment_cache.is_empty() {
                self.cot.cache.insert(adopted, CotState::Loading);
            } else {
                let text = self.cot_emit_text(&adopted);
                self.cot.cache.insert(adopted, CotState::Ready(text));
            }
            tx.instant();
            return;
        }
        self.drive_cot_block(adopted, tx);
    }

    /// Poll-time adoption sweep (Web `useEffect(update)` analogue): for
    /// every toggled block whose turn still exists, re-adopt when the
    /// reasoning text or running flag moved since the snapshot. While the
    /// turn streams, the current source is the provisional (uncommitted)
    /// reasoning with `running = true` — only completed fragments dispatch
    /// and the tail stays incomplete (Web `update` semantics); at settle
    /// the committed item takes over with `running = false` and the tail
    /// completes exactly once. Unchanged text is a no-op.
    pub(crate) fn sync_cot_live_blocks(&mut self, tx: &mut Tx) -> bool {
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            return false;
        }
        let mut changed = false;
        let keys: Vec<CotKey> = self
            .cot
            .blocks
            .keys()
            .filter(|key| key.session_id == session_id)
            .cloned()
            .collect();
        for key in keys {
            let Some(block) = self.cot.blocks.get(&key) else {
                continue;
            };
            if !self.cot.shown.contains(&Self::cot_view_key(
                &key.session_id,
                key.turn_index,
                &block.source,
            )) {
                continue;
            }
            let Some(turn) = self
                .session
                .turns
                .iter()
                .find(|turn| turn.index == key.turn_index)
            else {
                continue;
            };
            // Provisional streaming reasoning is the current source while
            // it runs; the committed item takes over at settle.
            let provisional = self
                .session
                .provisional
                .live_for_turn(key.turn_index)
                .map(|live| live.reasoning())
                .filter(|text| !text.is_empty());
            let (current, running) = if let Some(text) = provisional {
                (text, true)
            } else {
                let Some(text) = turn.items.iter().rev().find_map(|item| match item {
                    crate::model::Item::Assistant {
                        reasoning: Some(text),
                        ..
                    } => Some(text.clone()),
                    _ => None,
                }) else {
                    continue;
                };
                (text, turn.is_running())
            };
            let block = self.cot.blocks.get(&key).expect("checked above");
            if block.source == current && block.running == running {
                continue;
            }
            let before = self.cot.blocks.len();
            self.update_cot_block(key, &current, running, tx);
            changed = true;
            let _ = before;
        }
        changed
    }

    /// Web `run` loop step: dispatch the first complete, non-blank,
    /// uncached fragment of `key`, or settle its cache state when none
    /// remain. One request in flight per block (`pending` guard).
    fn drive_cot_block(&mut self, key: CotKey, tx: &mut Tx) {
        let Some(block) = self.cot.blocks.get(&key) else {
            return;
        };
        if block.pending {
            return;
        }
        if block.failed {
            self.cot.cache.insert(key, CotState::Failed);
            tx.instant();
            return;
        }
        let next = block
            .fragments
            .iter()
            .find(|fragment| {
                fragment.complete
                    && !fragment.text.trim().is_empty()
                    && !self.cot.fragment_cache.contains_key(&fragment.text)
            })
            .map(|fragment| fragment.text.clone());
        let Some(fragment_text) = next else {
            // Nothing left to send: publish the emit text (covers the
            // all-cached and no-eligible-fragment cases).
            let text = self.cot_emit_text(&key);
            self.cot.cache.insert(key, CotState::Ready(text));
            tx.instant();
            return;
        };
        let limits = self.cot.limits.clone();
        let ready = !limits.provider.is_empty()
            && limits
                .available_providers
                .iter()
                .any(|p| p == &limits.provider)
            && !key.session_id.is_empty();
        if !ready {
            self.mark_cot_failed(&key);
            tx.instant();
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.mark_cot_failed(&key);
            tx.instant();
            return;
        };
        let target = if limits.target_language == "auto" {
            crate::i18n::current_locale_id().to_string()
        } else {
            limits.target_language.clone()
        };
        let request = serde_json::json!({
            "text": fragment_text,
            "targetLanguage": target,
            "provider": limits.provider,
            "sessionId": key.session_id,
        });
        let id = bridge.cot_translation_translate(&request);
        self.cot.pending.insert(
            id,
            CotPending {
                key: key.clone(),
                fragment_text,
            },
        );
        self.cot.latest.insert(key.clone(), id);
        if let Some(block) = self.cot.blocks.get_mut(&key) {
            block.pending = true;
        }
        // Progressive publish only once something is cached: before the
        // first fragment lands the block stays Loading (Web publishes
        // `pending: true` with the original text in that window; Rune's
        // Loading slot carries the same "Translating…" copy).
        if !self.cot.fragment_cache.is_empty() {
            let text = self.cot_emit_text(&key);
            self.cot.cache.insert(key.clone(), CotState::Ready(text));
        } else {
            self.cot.cache.insert(key.clone(), CotState::Loading);
        }
        tx.instant();
    }

    fn mark_cot_failed(&mut self, key: &CotKey) {
        if let Some(block) = self.cot.blocks.get_mut(key) {
            block.pending = false;
            block.failed = true;
        }
        self.cot.cache.insert(key.clone(), CotState::Failed);
    }

    fn cot_emit_text(&self, key: &CotKey) -> String {
        match self.cot.blocks.get(key) {
            Some(block) => fragments::emit_text(&block.fragments, &self.cot.fragment_cache),
            None => String::new(),
        }
    }

    /// Retry one failed block (Web `retry`): clears `failed` and resumes
    /// the sequential loop from the first uncached fragment. `running`
    /// re-fragments the block when the turn settled since the failure.
    pub(crate) fn retry_cot_translation(
        &mut self,
        session_id: &str,
        turn_index: u32,
        text: &str,
        running: bool,
        tx: &mut Tx,
    ) {
        let key = CotKey::new(session_id, turn_index, text);
        // Growth/settle adoption first: a block that failed on an older
        // snapshot of this turn's reasoning still governs the current
        // text, so adopt it (keeping `failed`) and let the retry clear
        // the flag below under the adopted key.
        let adoptable = self
            .cot
            .blocks
            .iter()
            .filter(|(other, block)| {
                other.session_id == session_id
                    && other.turn_index == turn_index
                    && **other != key
                    && self.cot.cache.get(other) == Some(&CotState::Failed)
                    && (text.starts_with(&block.source) || block.source == text)
            })
            .max_by_key(|(_, block)| block.source.len())
            .map(|(other, _)| other.clone());
        if let Some(old) = adoptable {
            self.update_cot_block(old, text, running, tx);
        }
        if self.cot.cache.get(&key) != Some(&CotState::Failed) {
            return;
        }
        let stale = self
            .cot
            .blocks
            .get(&key)
            .is_none_or(|block| block.source != text || block.running != running);
        if stale {
            self.cot.blocks.insert(
                key.clone(),
                CotBlock::new(text, running, self.cot.limits.max_text_chars),
            );
        }
        self.cot.cache.insert(key.clone(), CotState::Loading);
        if let Some(block) = self.cot.blocks.get_mut(&key) {
            block.failed = false;
        }
        if self.cot.limits.provider.is_empty() {
            self.request_cot_limits(tx);
            if self.cot.limits_request.is_some() {
                tx.instant();
                return;
            }
        }
        self.drive_cot_block(key, tx);
    }

    /// Fold one `cotTranslation/*` response. Returns `Err(result)`
    /// untouched when the id belongs to neither limits nor translate.
    pub(crate) fn fold_cot_translation_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.cot.limits_request {
            self.cot.limits_request = None;
            match result {
                Ok(value) => match parse_cot_limits(&value) {
                    Some(limits) => {
                        self.cot.limits = limits;
                        // Re-fragment waiting blocks at the landed limit,
                        // then dispatch every block that has nothing in
                        // flight (Loading with no pending fragment).
                        let waiting: Vec<CotKey> = self
                            .cot
                            .cache
                            .iter()
                            .filter(|(key, state)| {
                                **state == CotState::Loading && !self.cot.latest.contains_key(*key)
                            })
                            .map(|(key, _)| key.clone())
                            .collect();
                        for key in &waiting {
                            if let Some(block) = self.cot.blocks.get_mut(key) {
                                let source = block.source.clone();
                                let running = block.running;
                                *block =
                                    CotBlock::new(&source, running, self.cot.limits.max_text_chars);
                            }
                        }
                        for key in waiting {
                            self.drive_cot_block(key, tx);
                        }
                    }
                    None => {
                        for state in self.cot.cache.values_mut() {
                            if *state == CotState::Loading {
                                *state = CotState::Failed;
                            }
                        }
                        for block in self.cot.blocks.values_mut() {
                            block.failed = true;
                        }
                    }
                },
                Err(_) => {
                    for state in self.cot.cache.values_mut() {
                        if *state == CotState::Loading {
                            *state = CotState::Failed;
                        }
                    }
                    for block in self.cot.blocks.values_mut() {
                        block.failed = true;
                    }
                }
            }
            tx.instant();
            return Ok(());
        }
        let Some(pending) = self.cot.pending.remove(&id) else {
            return Err(result);
        };
        let key = pending.key.clone();
        if self.cot.latest.get(&key) != Some(&id) {
            // Stale id (a newer request superseded it): drop silently.
            // The response still ends that request, so clear the block's
            // in-flight flag like a disposed Web controller would.
            if let Some(block) = self.cot.blocks.get_mut(&key) {
                block.pending = false;
            }
            tx.instant();
            return Ok(());
        }
        self.cot.latest.remove(&key);
        if let Some(block) = self.cot.blocks.get_mut(&key) {
            block.pending = false;
        }
        match result {
            Ok(value) => match parse_cot_translation(&value) {
                Some(translated) => {
                    self.cot
                        .fragment_cache
                        .insert(pending.fragment_text, translated);
                    // Publish progress, then dispatch the next fragment.
                    let text = self.cot_emit_text(&key);
                    self.cot.cache.insert(key.clone(), CotState::Ready(text));
                    self.drive_cot_block(key, tx);
                }
                None => {
                    self.mark_cot_failed(&key);
                }
            },
            Err(_) => {
                self.mark_cot_failed(&key);
            }
        }
        tx.instant();
        Ok(())
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "cot_translation/provisional_tests.rs"]
mod provisional_tests;
