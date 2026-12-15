use std::collections::BTreeMap;

pub const MAX_PROVISIONAL_BYTES: usize = 1024 * 1024;

pub const MAX_PROVISIONAL_BLOCKS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantStreamFrame {
    Start {
        attempt_id: String,
        revision: u64,
        started_after_seq: i64,
        turn: u32,
        step: u32,
    },
    Chunk {
        attempt_id: String,
        revision: u64,
        index: u64,
        chunk: AssistantChunk,
    },
    End {
        attempt_id: String,
        revision: u64,
        index: u64,
        outcome: AssistantStreamOutcome,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantStreamOutcome {
    Committed { event_type: String, seq: u64 },
    Abandoned,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantChunk {
    BlockStart {
        block_index: u32,
        block_type: String,
    },
    TextDelta {
        block_index: u32,
        text: String,
    },
    ReasoningDelta {
        block_index: u32,
        text: String,
    },
    ToolCallDelta {
        block_index: u32,
        arguments_delta: String,
    },
    BlockEnd {
        block_index: u32,
        block_type: Option<String>,
    },
    Usage,
    Finish,
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ProvisionalBlock {
    Text(String),
    Reasoning(String),
    ToolArguments(String),
    #[default]
    Ignored,
}

impl ProvisionalBlock {
    fn for_block_type(block_type: &str) -> Self {
        match block_type {
            "text" => Self::Text(String::new()),
            "reasoning" => Self::Reasoning(String::new()),
            "tool-call" => Self::ToolArguments(String::new()),
            _ => Self::Ignored,
        }
    }

    fn same_kind(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Text(_), Self::Text(_))
                | (Self::Reasoning(_), Self::Reasoning(_))
                | (Self::ToolArguments(_), Self::ToolArguments(_))
                | (Self::Ignored, Self::Ignored)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppressionReason {
    Settled,
    Gap,
    Abandoned,
    Overflow,
}

impl SuppressionReason {
    fn allows_restart(self) -> bool {
        self == Self::Gap
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveAttempt {
    pub attempt_id: String,
    pub turn: u32,
    pub step: u32,
    pub last_revision: u64,
    pub next_index: u64,
    pub blocks: BTreeMap<u32, ProvisionalBlock>,
    pub retained_bytes: usize,
}

impl LiveAttempt {
    pub fn text(&self) -> String {
        self.blocks
            .values()
            .filter_map(|block| match block {
                ProvisionalBlock::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn reasoning(&self) -> String {
        self.blocks
            .values()
            .filter_map(|block| match block {
                ProvisionalBlock::Reasoning(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn has_visible_content(&self) -> bool {
        self.blocks.values().any(|block| match block {
            ProvisionalBlock::Text(text) | ProvisionalBlock::Reasoning(text) => {
                !text.trim().is_empty()
            }
            _ => false,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ProvisionalAttempt {
    #[default]
    None,
    Live(LiveAttempt),
    Suppressed {
        attempt_id: String,
        turn: u32,
        step: u32,
        reason: SuppressionReason,
    },
}

impl ProvisionalAttempt {
    pub fn live(&self) -> Option<&LiveAttempt> {
        match self {
            Self::Live(live) => Some(live),
            _ => None,
        }
    }

    pub fn live_for_turn(&self, turn: u32) -> Option<&LiveAttempt> {
        self.live().filter(|live| live.turn == turn)
    }

    pub fn clear(&mut self) {
        *self = Self::None;
    }

    pub fn settle_step(&mut self, turn: u32, step: u32) -> bool {
        let target = match self {
            Self::Live(live) if live.turn == turn && live.step == step => {
                Some((live.attempt_id.clone(), live.turn, live.step))
            }
            Self::Suppressed {
                attempt_id,
                turn: held_turn,
                step: held_step,
                reason: SuppressionReason::Gap,
            } if *held_turn == turn && *held_step == step => {
                Some((attempt_id.clone(), *held_turn, *held_step))
            }
            _ => None,
        };
        match target {
            Some((attempt_id, turn, step)) => {
                *self = Self::Suppressed {
                    attempt_id,
                    turn,
                    step,
                    reason: SuppressionReason::Settled,
                };
                true
            }
            None => false,
        }
    }

    pub fn settle_turn(&mut self, turn: u32) -> bool {
        let target = match self {
            Self::Live(live) if live.turn == turn => {
                Some((live.attempt_id.clone(), live.turn, live.step))
            }
            Self::Suppressed {
                attempt_id,
                turn: held_turn,
                step,
                reason: SuppressionReason::Gap,
            } if *held_turn == turn => Some((attempt_id.clone(), *held_turn, *step)),
            _ => None,
        };
        match target {
            Some((attempt_id, turn, step)) => {
                *self = Self::Suppressed {
                    attempt_id,
                    turn,
                    step,
                    reason: SuppressionReason::Settled,
                };
                true
            }
            None => false,
        }
    }
}

pub fn apply_frame(state: &mut ProvisionalAttempt, frame: &AssistantStreamFrame) -> bool {
    match frame {
        AssistantStreamFrame::Start {
            attempt_id,
            revision,
            turn,
            step,
            ..
        } => {
            let blocked = match state {
                ProvisionalAttempt::Live(live) => live.attempt_id == *attempt_id,
                ProvisionalAttempt::Suppressed {
                    attempt_id: held,
                    reason,
                    ..
                } => held == attempt_id && !reason.allows_restart(),
                ProvisionalAttempt::None => false,
            };
            if blocked {
                return false;
            }
            *state = ProvisionalAttempt::Live(LiveAttempt {
                attempt_id: attempt_id.clone(),
                turn: *turn,
                step: *step,
                last_revision: *revision,
                next_index: 0,
                blocks: BTreeMap::new(),
                retained_bytes: 0,
            });
            true
        }
        AssistantStreamFrame::Chunk {
            attempt_id,
            revision,
            index,
            chunk,
        } => {
            let ProvisionalAttempt::Live(live) = state else {
                return false;
            };
            if live.attempt_id != *attempt_id {
                return false;
            }
            if *index < live.next_index {
                return false;
            }
            if *index > live.next_index || *revision != live.last_revision + 1 {
                suppress_live(state, SuppressionReason::Gap);
                return true;
            }
            live.last_revision = *revision;
            live.next_index += 1;
            match apply_chunk(live, chunk) {
                Ok(()) => true,
                Err(reason) => {
                    suppress_live(state, reason);
                    true
                }
            }
        }
        AssistantStreamFrame::End {
            attempt_id,
            outcome,
            ..
        } => {
            let reason = match outcome {
                AssistantStreamOutcome::Committed { .. } => SuppressionReason::Settled,
                AssistantStreamOutcome::Abandoned => SuppressionReason::Abandoned,
            };
            let is_live_match =
                matches!(state, ProvisionalAttempt::Live(live) if live.attempt_id == *attempt_id);
            if is_live_match {
                suppress_live(state, reason);
                return true;
            }
            if matches!(outcome, AssistantStreamOutcome::Committed { .. })
                && let ProvisionalAttempt::Suppressed {
                    attempt_id: held,
                    reason: held_reason,
                    ..
                } = state
                && held == attempt_id
                && *held_reason == SuppressionReason::Gap
            {
                *held_reason = SuppressionReason::Settled;
            }
            false
        }
    }
}

fn suppress_live(state: &mut ProvisionalAttempt, reason: SuppressionReason) {
    if let ProvisionalAttempt::Live(live) = state {
        let suppressed = ProvisionalAttempt::Suppressed {
            attempt_id: live.attempt_id.clone(),
            turn: live.turn,
            step: live.step,
            reason,
        };
        *state = suppressed;
    }
}

fn apply_chunk(live: &mut LiveAttempt, chunk: &AssistantChunk) -> Result<(), SuppressionReason> {
    match chunk {
        AssistantChunk::BlockStart {
            block_index,
            block_type,
        } => register_block(
            live,
            *block_index,
            ProvisionalBlock::for_block_type(block_type),
        ),
        AssistantChunk::TextDelta { block_index, text } => append_delta(
            live,
            *block_index,
            ProvisionalBlock::Text(String::new()),
            text,
        ),
        AssistantChunk::ReasoningDelta { block_index, text } => append_delta(
            live,
            *block_index,
            ProvisionalBlock::Reasoning(String::new()),
            text,
        ),
        AssistantChunk::ToolCallDelta {
            block_index,
            arguments_delta,
        } => append_delta(
            live,
            *block_index,
            ProvisionalBlock::ToolArguments(String::new()),
            arguments_delta,
        ),
        AssistantChunk::BlockEnd {
            block_index,
            block_type,
        } => {
            let kind = block_type
                .as_deref()
                .map_or(ProvisionalBlock::Ignored, ProvisionalBlock::for_block_type);
            register_block(live, *block_index, kind)
        }
        AssistantChunk::Usage | AssistantChunk::Finish | AssistantChunk::Unknown => Ok(()),
    }
}

fn register_block(
    live: &mut LiveAttempt,
    block_index: u32,
    kind: ProvisionalBlock,
) -> Result<(), SuppressionReason> {
    match live.blocks.get(&block_index) {
        Some(existing) => {
            if existing.same_kind(&kind) {
                Ok(())
            } else {
                Err(SuppressionReason::Gap)
            }
        }
        None => {
            if live.blocks.len() >= MAX_PROVISIONAL_BLOCKS {
                return Err(SuppressionReason::Overflow);
            }
            live.blocks.insert(block_index, kind);
            Ok(())
        }
    }
}

fn append_delta(
    live: &mut LiveAttempt,
    block_index: u32,
    kind: ProvisionalBlock,
    delta: &str,
) -> Result<(), SuppressionReason> {
    if live.retained_bytes + delta.len() > MAX_PROVISIONAL_BYTES {
        return Err(SuppressionReason::Overflow);
    }
    let at_block_cap = live.blocks.len() >= MAX_PROVISIONAL_BLOCKS;
    match live.blocks.entry(block_index) {
        std::collections::btree_map::Entry::Occupied(entry) => {
            let buffer = entry.into_mut();
            if !buffer.same_kind(&kind) {
                return Err(SuppressionReason::Gap);
            }
            match buffer {
                ProvisionalBlock::Text(text)
                | ProvisionalBlock::Reasoning(text)
                | ProvisionalBlock::ToolArguments(text) => text.push_str(delta),
                ProvisionalBlock::Ignored => return Err(SuppressionReason::Gap),
            }
        }
        std::collections::btree_map::Entry::Vacant(entry) => {
            if at_block_cap {
                return Err(SuppressionReason::Overflow);
            }
            let buffer = match kind {
                ProvisionalBlock::Text(_) => ProvisionalBlock::Text(delta.to_string()),
                ProvisionalBlock::Reasoning(_) => ProvisionalBlock::Reasoning(delta.to_string()),
                ProvisionalBlock::ToolArguments(_) => {
                    ProvisionalBlock::ToolArguments(delta.to_string())
                }
                ProvisionalBlock::Ignored => return Err(SuppressionReason::Gap),
            };
            entry.insert(buffer);
        }
    }
    live.retained_bytes += delta.len();
    Ok(())
}

#[cfg(test)]
mod tests;
