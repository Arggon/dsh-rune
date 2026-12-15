pub(crate) mod fragments;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rune::Tx;
use serde_json::Value;

use super::App;
pub(crate) use fragments::{Fragment, reasoning_fragments};

pub(crate) const DEFAULT_MAX_TEXT_CHARS: u64 = 4_000;

fn text_hash(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CotBlock {
    pub fragments: Vec<Fragment>,
    pub source: String,
    pub running: bool,
    pub pending: bool,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CotState {
    Loading,
    Ready(String),
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CotPending {
    pub key: CotKey,
    pub fragment_text: String,
}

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

#[derive(Clone, Debug, Default)]
pub(crate) struct CotTranslationState {
    pub limits: CotLimits,
    pub limits_request: Option<u64>,
    pub shown: BTreeSet<String>,
    pub cache: BTreeMap<CotKey, CotState>,
    pub blocks: BTreeMap<CotKey, CotBlock>,
    pub fragment_cache: HashMap<String, String>,
    pub pending: HashMap<u64, CotPending>,
    pub latest: HashMap<CotKey, u64>,
}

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

pub(crate) fn parse_cot_translation(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string)
}

impl App {
    pub(crate) fn cot_view_key(session_id: &str, turn_index: u32, text: &str) -> String {
        format!("{session_id}:{turn_index}:{}", text_hash(text))
    }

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
            self.update_cot_block(key, text, running, tx);
            tx.instant();
            return;
        }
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
        if self.cot.limits.provider.is_empty() {
            self.request_cot_limits(tx);
            if self.cot.limits_request.is_some() {
                tx.instant();
                return;
            }
        }
        self.drive_cot_block(key, tx);
    }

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

    pub(crate) fn retry_cot_translation(
        &mut self,
        session_id: &str,
        turn_index: u32,
        text: &str,
        running: bool,
        tx: &mut Tx,
    ) {
        let key = CotKey::new(session_id, turn_index, text);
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
