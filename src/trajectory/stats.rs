
/// Per-turn aggregates consumed by the Activity overview.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnStats {
    /// Turn number.
    pub turn: u64,
    /// Steps recorded in the turn.
    pub steps: u32,
    /// Tools recorded across the turn's steps.
    pub tools: u32,
    /// Uncached input tokens over the turn.
    pub input: u64,
    /// Output tokens over the turn.
    pub output: u64,
    /// Cache-read tokens over the turn.
    pub cache_read: u64,
    /// Turn wall time, in milliseconds.
    pub wall_ms: u64,
    /// Summed settled tool durations, in milliseconds.
    pub tool_ms: u64,
}

/// Session-wide aggregates consumed by the Activity overview.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    /// One aggregate per recorded turn, in turn order.
    pub turns: Vec<TurnStats>,
    /// Steps across every turn.
    pub steps: u32,
    /// Tools across every turn.
    pub tools: u32,
    /// Uncached input tokens across the Session.
    pub input: u64,
    /// Output tokens across the Session.
    pub output: u64,
    /// Cache-read tokens across the Session.
    pub cache_read: u64,
    /// Summed turn wall time, in milliseconds.
    pub wall_ms: u64,
    /// Summed settled tool durations, in milliseconds.
    pub tool_ms: u64,
}
