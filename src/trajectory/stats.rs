#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnStats {
    pub turn: u64,
    pub steps: u32,
    pub tools: u32,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub wall_ms: u64,
    pub tool_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Statistics {
    pub turns: Vec<TurnStats>,
    pub steps: u32,
    pub tools: u32,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub wall_ms: u64,
    pub tool_ms: u64,
}
