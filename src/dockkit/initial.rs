use crate::dockkit::types::{
    DockMode, LayoutNode, LayoutState, NodeId, PaneHost, PaneId, PaneKindTag, PaneNode, SplitId,
    TabId, TabRecord,
};

#[derive(Clone, Debug)]
pub struct IdMinter {
    counter: u64,
}

impl IdMinter {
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

    pub fn next_tab(&mut self) -> TabId {
        TabId(self.next_raw("tab"))
    }

    pub fn next_pane(&mut self) -> PaneId {
        PaneId(self.next_raw("pane"))
    }

    pub fn next_float(&mut self) -> PaneId {
        PaneId(self.next_raw("float"))
    }

    pub fn next_split(&mut self) -> SplitId {
        SplitId(self.next_raw("split"))
    }

    pub fn next(&mut self, prefix: &str) -> String {
        self.next_raw(prefix)
    }
}

impl Default for IdMinter {
    fn default() -> Self {
        Self::new(0)
    }
}

pub type TabFactory = fn(TabId) -> TabRecord;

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

pub fn create_initial_state_push(
    minter: &mut IdMinter,
    make_initial_tab: Option<TabFactory>,
) -> LayoutState {
    create_initial_state(minter, make_initial_tab, DockMode::Push)
}
