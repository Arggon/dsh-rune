//! Transient live assistant-stream state and its reducer.
//!
//! Frames folded here are presentational only: they never enter committed
//! turn items, history replay, export, or any model-visible path. The durable
//! settlement (`assistant/message` or `assistant/attempt`) remains the only
//! source of committed assistant items.

use std::collections::BTreeMap;

/// Deployment-invariant bound on retained provisional bytes across all blocks.
///
/// A single step that streams more than this degrades to settlement-only
/// display instead of growing memory without limit. This is a safety bound,
/// not a per-deployment tunable.
pub const MAX_PROVISIONAL_BYTES: usize = 1024 * 1024;

/// Bound on distinct provisional block buffers in one attempt.
///
/// Kept generous for steps with many tool calls while still stopping a
/// hostile or buggy stream from growing the block map without limit.
pub const MAX_PROVISIONAL_BLOCKS: usize = 512;

/// One transient live assistant frame, mirroring the SDK wire frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantStreamFrame {
    /// Opens one model attempt.
    Start {
        /// Identity of the model attempt, unique within its agent lifecycle.
        attempt_id: String,
        /// Dense revision within one attached agent lifecycle.
        revision: u64,
        /// Last durable seq before the attempt started, or -1 when none.
        started_after_seq: i64,
        /// Turn number owning the attempt.
        turn: u32,
        /// Step number within the turn.
        step: u32,
    },
    /// One raw model stream chunk of an attempt.
    Chunk {
        /// Identity of the model attempt.
        attempt_id: String,
        /// Dense revision within one attached agent lifecycle.
        revision: u64,
        /// Dense zero-based position of the chunk within the attempt.
        index: u64,
        /// Raw chunk, reduced to the part provisional display needs.
        chunk: AssistantChunk,
    },
    /// Closes one model attempt after its settlement, or abandons it.
    End {
        /// Identity of the model attempt.
        attempt_id: String,
        /// Dense revision within one attached agent lifecycle.
        revision: u64,
        /// Number of chunk frames emitted by the attempt.
        index: u64,
        /// Whether a durable settlement committed before this frame.
        outcome: AssistantStreamOutcome,
    },
}

/// Settlement outcome carried by an end frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantStreamOutcome {
    /// One durable settlement committed before the end frame.
    Committed {
        /// Durable event type of the settlement.
        event_type: String,
        /// Seq of the durable settlement event.
        seq: u64,
    },
    /// No durable settlement was committed for the attempt.
    Abandoned,
}

/// One raw stream chunk, reduced to provisional-display kinds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantChunk {
    /// Registers the kind of the block at `block_index`.
    BlockStart {
        /// Block index the deltas that follow belong to.
        block_index: u32,
        /// Content block type named by the adapter.
        block_type: String,
    },
    /// Appends text to the buffer at `block_index`.
    TextDelta {
        /// Block index the text belongs to.
        block_index: u32,
        /// Text fragment; one model token boundary, not a whole block.
        text: String,
    },
    /// Appends reasoning text to the buffer at `block_index`.
    ReasoningDelta {
        /// Block index the reasoning belongs to.
        block_index: u32,
        /// Reasoning fragment.
        text: String,
    },
    /// Appends raw tool-call arguments; never rendered as prose.
    ToolCallDelta {
        /// Block index the arguments belong to.
        block_index: u32,
        /// Raw JSON arguments fragment.
        arguments_delta: String,
    },
    /// Acknowledges the block at `block_index`; its assembled content is not
    /// appended, because the deltas already carried it.
    BlockEnd {
        /// Block index that ended.
        block_index: u32,
        /// Content block type of the assembled block, when reported.
        block_type: Option<String>,
    },
    /// Adapter-reported usage; the settlement carries authoritative usage.
    Usage,
    /// Terminal finish marker; the settlement carries the outcome that matters.
    Finish,
    /// A chunk variant this build does not know; it advances ordering
    /// counters and renders nothing.
    Unknown,
}

/// One per-block provisional buffer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ProvisionalBlock {
    /// Accumulated assistant text.
    Text(String),
    /// Accumulated reasoning text.
    Reasoning(String),
    /// Accumulated raw tool-call arguments; never rendered as prose here.
    ToolArguments(String),
    /// A block kind provisional display ignores (images, files, and future
    /// block types registered through block markers).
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

/// Why provisional buffers for an attempt were dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppressionReason {
    /// The durable settlement for the attempt arrived.
    Settled,
    /// A chunk index or revision gap broke the dense ordering.
    Gap,
    /// The attempt ended without a durable settlement.
    Abandoned,
    /// Retained provisional state would exceed a safety bound.
    Overflow,
}

/// One in-flight model attempt with its provisional buffers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveAttempt {
    /// Identity of the model attempt.
    pub attempt_id: String,
    /// Turn number owning the attempt.
    pub turn: u32,
    /// Step number within the turn.
    pub step: u32,
    /// Revision of the last applied frame.
    pub last_revision: u64,
    /// Dense index the next chunk frame must carry.
    pub next_index: u64,
    /// Per-block buffers keyed by block index, in block order.
    pub blocks: BTreeMap<u32, ProvisionalBlock>,
    /// Total bytes retained across all buffers.
    pub retained_bytes: usize,
}

impl LiveAttempt {
    /// Concatenated text buffers in block order.
    pub fn text(&self) -> String {
        self.blocks
            .values()
            .filter_map(|block| match block {
                ProvisionalBlock::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Concatenated reasoning buffers in block order.
    pub fn reasoning(&self) -> String {
        self.blocks
            .values()
            .filter_map(|block| match block {
                ProvisionalBlock::Reasoning(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// Whether any text or reasoning buffer holds non-whitespace content.
    pub fn has_visible_content(&self) -> bool {
        self.blocks.values().any(|block| match block {
            ProvisionalBlock::Text(text) | ProvisionalBlock::Reasoning(text) => {
                !text.trim().is_empty()
            }
            _ => false,
        })
    }
}

/// Provisional display state for one session: at most one live attempt, plus a
/// tombstone for the most recently settled or suppressed attempt so late or
/// replayed frames for that attempt cannot resurrect dropped text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ProvisionalAttempt {
    /// No attempt has streamed, or state was cleared on disconnect.
    #[default]
    None,
    /// An attempt is streaming and buffers are retained.
    Live(LiveAttempt),
    /// Buffers for this attempt were dropped; see `reason`.
    Suppressed {
        /// Identity of the dropped attempt.
        attempt_id: String,
        /// Turn the dropped attempt belonged to.
        turn: u32,
        /// Step the dropped attempt belonged to.
        step: u32,
        /// Why its buffers were dropped.
        reason: SuppressionReason,
    },
}

impl ProvisionalAttempt {
    /// The live attempt, when one is streaming.
    pub fn live(&self) -> Option<&LiveAttempt> {
        match self {
            Self::Live(live) => Some(live),
            _ => None,
        }
    }

    /// The live attempt owning `turn`, when one is streaming for that turn.
    pub fn live_for_turn(&self, turn: u32) -> Option<&LiveAttempt> {
        self.live().filter(|live| live.turn == turn)
    }

    /// Drop all provisional state, including any tombstone.
    ///
    /// The bridge calls this on disconnect or start failure, where no further
    /// frames for the attempt can arrive on this connection.
    pub fn clear(&mut self) {
        *self = Self::None;
    }

    /// Tombstone the live attempt settled by a durable `assistant/message` or
    /// `assistant/attempt` for (`turn`, `step`).
    ///
    /// Returns whether state changed. With no matching live attempt this is a
    /// no-op, so settlement without prior frames behaves exactly as before.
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

    /// Tombstone the live attempt owned by `turn`, as turn end does.
    ///
    /// Returns whether state changed.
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

/// Apply one live frame to provisional state; the single transition path.
///
/// Returns whether state changed. A chunk applies only when its attempt is
/// the live attempt, its index is the next expected index, and its revision
/// is the previous revision plus one. An exact replay (`index` below the next
/// expected index) is an ignore-only no-op; any other mismatch on the live
/// attempt suppresses it, because the dense ordering has been lost. Chunks
/// for a non-live attempt never disturb the live attempt. A same-attempt
/// start after a gap suppression restarts the attempt; after settlement,
/// abandonment, or overflow it cannot resurrect dropped buffers.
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
                } => held == attempt_id && *reason != SuppressionReason::Gap,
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
