//! Initial state and the identity mint (port of `engine/initial.ts`).
//!
//! Ids are minted outside `apply_op` so a recorded sequence replays to the
//! exact same tree. In Rust the mint is a small struct instead of a closure;
//! `next_pane`/`next_split`/`next_tab`/`next_float` keep the TS kinds typed so
//! a pane id can never be minted where a split id belongs.

use crate::dockkit::types::{
    DockMode, LayoutNode, LayoutState, NodeId, PaneHost, PaneId, PaneKindTag, PaneNode, SplitId,
    TabId, TabRecord,
};

/// Monotonic id source; one instance belongs to one surface's sequence.
#[derive(Clone, Debug)]
pub struct IdMinter {
    counter: u64,
}

impl IdMinter {
    /// Create an id source. `seed` is the number the first id counts from.
    pub fn new(seed: u64) -> Self {
        Self { counter: seed }
    }

    pub fn default_seed() -> Self {
        Self::new(0)
    }

    fn next_raw(&mut self, prefix: &str) -> String {
        self.counter += 1;
        format!("{prefix}{}", self.counter)
    }

    /// Next tab id (`tab<n>`).
    pub fn next_tab(&mut self) -> TabId {
        TabId(self.next_raw("tab"))
    }

    /// Next pane id (`pane<n>`).
    pub fn next_pane(&mut self) -> PaneId {
        PaneId(self.next_raw("pane"))
    }

    /// Next float pane id (`float<n>`).
    pub fn next_float(&mut self) -> PaneId {
        PaneId(self.next_raw("float"))
    }

    /// Next split id (`split<n>`).
    pub fn next_split(&mut self) -> SplitId {
        SplitId(self.next_raw("split"))
    }

    /// Mint with a prefix, for callers that carry the TS call shape.
    pub fn next(&mut self, prefix: &str) -> String {
        self.next_raw(prefix)
    }
}

impl Default for IdMinter {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Builds the tab record a newly seeded pane should hold.
pub type TabFactory = fn(TabId) -> TabRecord;

/// The state a surface starts in: collapsed, one docked pane, and whatever
/// tab the factory supplies (`None` for an empty pane).
pub fn create_initial_state(
    minter: &mut IdMinter,
    make_initial_tab: Option<TabFactory>,
    mode: DockMode,
) -> LayoutState {
    let pane_id = minter.next_pane();
    let initial = make_initial_tab.map(|factory| {
        let tab_id = minter.next_tab();
        factory(tab_id)
    });
    let (tabs_in_pane, active, tabs_map) = match &initial {
        Some(tab) => (
            vec![tab.id.clone()],
            Some(tab.id.clone()),
            std::iter::once((tab.id.clone(), tab.clone())).collect(),
        ),
        None => (Vec::new(), None, std::collections::BTreeMap::new()),
    };
    let pane = PaneNode {
        kind: PaneKindTag::Pane,
        id: pane_id.clone(),
        host: PaneHost::Dock,
        tabs: tabs_in_pane,
        active_tab_id: active,
        rect: None,
    };
    let mut nodes = std::collections::BTreeMap::new();
    nodes.insert(
        NodeId::pane(pane_id.clone()),
        LayoutNode::Pane(Box::new(pane)),
    );
    LayoutState {
        nodes,
        tabs: tabs_map,
        root_id: NodeId::pane(pane_id.clone()),
        floats: Vec::new(),
        active_pane_id: pane_id,
        expanded: false,
        mode,
    }
}

/// Convenience: initial state with the default `push` mode.
pub fn create_initial_state_push(
    minter: &mut IdMinter,
    make_initial_tab: Option<TabFactory>,
) -> LayoutState {
    create_initial_state(minter, make_initial_tab, DockMode::Push)
}
