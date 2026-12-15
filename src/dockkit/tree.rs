use crate::dockkit::types::{
    FloatRect, LayoutNode, LayoutState, NodeId, PaneId, PaneNode, SplitAxis, SplitNode, TabId,
    TabRecord,
};

#[derive(Clone, Debug, PartialEq)]
pub enum LayoutError {
    UnknownNode(String),
    UnknownTab(String),
    NotAPane(String),
    NotASplit(String),
    NotFloating(String),
    NotInZOrder(String),
    NotExactlyOneTab(String),
    TabHasNoPane(String),
    SizesSumToZero,
    NeitherRootedNorParented(String),
    SplitHasNoChildren(String),
    Unhandled(String, String),
    Message(String),
}

impl std::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownNode(id) => write!(f, "layout: unknown node {id}"),
            Self::UnknownTab(id) => write!(f, "layout: unknown tab {id}"),
            Self::NotAPane(id) => write!(f, "layout: {id} is not a pane"),
            Self::NotASplit(id) => write!(f, "layout: {id} is not a split"),
            Self::NotFloating(id) => write!(f, "layout: {id} is not floating"),
            Self::NotInZOrder(id) => write!(f, "layout: floating pane {id} is not in the z order"),
            Self::NotExactlyOneTab(id) => {
                write!(f, "layout: {id} does not hold exactly one tab")
            }
            Self::TabHasNoPane(id) => write!(f, "layout: tab {id} has no pane"),
            Self::SizesSumToZero => write!(f, "layout: sizes must sum above zero"),
            Self::NeitherRootedNorParented(id) => {
                write!(f, "layout: {id} is neither rooted nor parented")
            }
            Self::SplitHasNoChildren(id) => write!(f, "layout: split {id} has no children"),
            Self::Unhandled(what, value) => write!(f, "{what}: unhandled {value}"),
            Self::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for LayoutError {}

pub type LayoutResult<T> = Result<T, LayoutError>;

pub fn msg(text: impl Into<String>) -> LayoutError {
    LayoutError::Message(text.into())
}

pub fn get_node<'a>(state: &'a LayoutState, id: &NodeId) -> LayoutResult<&'a LayoutNode> {
    state
        .nodes
        .get(id)
        .ok_or_else(|| LayoutError::UnknownNode(id.to_string()))
}

pub fn get_pane(state: &LayoutState, id: &NodeId) -> LayoutResult<PaneNode> {
    match get_node(state, id)? {
        LayoutNode::Pane(pane) => Ok((**pane).clone()),
        LayoutNode::Split(_) => Err(LayoutError::NotAPane(id.to_string())),
    }
}

pub fn get_pane_by_id(state: &LayoutState, id: &PaneId) -> LayoutResult<PaneNode> {
    get_pane(state, &NodeId::pane(id.clone()))
}

pub fn get_split(state: &LayoutState, id: &NodeId) -> LayoutResult<SplitNode> {
    match get_node(state, id)? {
        LayoutNode::Split(split) => Ok((**split).clone()),
        LayoutNode::Pane(_) => Err(LayoutError::NotASplit(id.to_string())),
    }
}

pub fn get_split_by_id(
    state: &LayoutState,
    id: &crate::dockkit::types::SplitId,
) -> LayoutResult<SplitNode> {
    get_split(state, &NodeId::split(id.clone()))
}

pub fn get_tab(state: &LayoutState, id: &TabId) -> LayoutResult<TabRecord> {
    state
        .tabs
        .get(id)
        .cloned()
        .ok_or_else(|| LayoutError::UnknownTab(id.to_string()))
}

pub fn float_rect(pane: &PaneNode) -> LayoutResult<FloatRect> {
    match (pane.host.is_float(), pane.rect) {
        (true, Some(rect)) => Ok(rect),
        _ => Err(LayoutError::NotFloating(pane.id.to_string())),
    }
}

pub fn float_index(state: &LayoutState, id: &PaneId) -> LayoutResult<usize> {
    state
        .floats
        .iter()
        .position(|entry| entry == id)
        .ok_or_else(|| LayoutError::NotInZOrder(id.to_string()))
}

pub fn only_tab_id(pane: &PaneNode) -> LayoutResult<TabId> {
    if pane.tabs.len() == 1
        && let Some(tab) = pane.tabs.first()
    {
        return Ok(tab.clone());
    }
    Err(LayoutError::NotExactlyOneTab(pane.id.to_string()))
}

pub fn find_parent(state: &LayoutState, id: &NodeId) -> Option<SplitNode> {
    for node in state.nodes.values() {
        if let LayoutNode::Split(split) = node
            && split.children.contains(id)
        {
            return Some((**split).clone());
        }
    }
    None
}

pub fn find_tab_pane(state: &LayoutState, tab_id: &TabId) -> LayoutResult<PaneNode> {
    for node in state.nodes.values() {
        if let LayoutNode::Pane(pane) = node
            && pane.tabs.contains(tab_id)
        {
            return Ok((**pane).clone());
        }
    }
    Err(LayoutError::TabHasNoPane(tab_id.to_string()))
}

pub fn dock_pane_ids(state: &LayoutState) -> LayoutResult<Vec<PaneId>> {
    let mut out = Vec::new();
    fn walk(state: &LayoutState, id: &NodeId, out: &mut Vec<PaneId>) -> LayoutResult<()> {
        match get_node(state, id)? {
            LayoutNode::Pane(pane) => {
                out.push(pane.id.clone());
                Ok(())
            }
            LayoutNode::Split(split) => {
                for child in &split.children {
                    walk(state, child, out)?;
                }
                Ok(())
            }
        }
    }
    walk(state, &state.root_id, &mut out)?;
    Ok(out)
}

pub fn normalize_sizes(sizes: &[f64]) -> LayoutResult<Vec<f64>> {
    let total: f64 = sizes.iter().sum();
    if total.is_nan() || total <= 0.0 {
        return Err(LayoutError::SizesSumToZero);
    }
    if (total - 1.0).abs() < 1e-12 {
        return Ok(sizes.to_vec());
    }
    Ok(sizes.iter().map(|size| size / total).collect())
}

pub fn insert_at<T: Clone>(items: &[T], index: usize, value: T) -> Vec<T> {
    let at = index.min(items.len());
    let mut out = Vec::with_capacity(items.len() + 1);
    out.extend_from_slice(&items[..at]);
    out.push(value);
    out.extend_from_slice(&items[at..]);
    out
}

pub fn remove_at<T: Clone>(items: &[T], index: usize) -> Vec<T> {
    let mut out = Vec::with_capacity(items.len().saturating_sub(1));
    out.extend_from_slice(&items[..index]);
    if index + 1 < items.len() {
        out.extend_from_slice(&items[index + 1..]);
    }
    out
}

pub fn neighbour_tab_id(tabs: &[TabId], removed_index: usize) -> Option<TabId> {
    let remaining = remove_at(tabs, removed_index);
    if remaining.is_empty() {
        return None;
    }
    let at = removed_index.saturating_sub(1);
    remaining.get(at).cloned()
}

pub fn pane_with_tabs(pane: &PaneNode, tabs: Vec<TabId>, active_tab_id: Option<TabId>) -> PaneNode {
    PaneNode {
        tabs,
        active_tab_id,
        ..pane.clone()
    }
}

pub fn replace_in_parent(
    state: &LayoutState,
    target_id: &NodeId,
    replacement_id: &NodeId,
) -> LayoutResult<LayoutState> {
    let parent = find_parent(state, target_id);
    match parent {
        None => {
            if state.root_id != *target_id {
                return Err(LayoutError::NeitherRootedNorParented(target_id.to_string()));
            }
            let mut next = state.clone();
            next.root_id = replacement_id.clone();
            Ok(next)
        }
        Some(parent) => {
            let children: Vec<NodeId> = parent
                .children
                .iter()
                .map(|child| {
                    if child == target_id {
                        replacement_id.clone()
                    } else {
                        child.clone()
                    }
                })
                .collect();
            let mut updated = parent.clone();
            updated.children = children;
            let updates = vec![(
                NodeId::split(parent.id.clone()),
                LayoutNode::Split(Box::new(updated)),
            )];
            Ok(with_node_updates(state, updates))
        }
    }
}

fn descend(
    state: &LayoutState,
    choose: impl Fn(&SplitNode) -> Option<NodeId>,
) -> LayoutResult<PaneId> {
    let mut node = get_node(state, &state.root_id)?.clone();
    loop {
        match node {
            LayoutNode::Pane(pane) => return Ok(pane.id.clone()),
            LayoutNode::Split(split) => {
                let next = choose(&split)
                    .ok_or_else(|| LayoutError::SplitHasNoChildren(split.id.to_string()))?;
                node = get_node(state, &next)?.clone();
            }
        }
    }
}

pub fn first_dock_pane_id(state: &LayoutState) -> LayoutResult<PaneId> {
    descend(state, |split| split.children.first().cloned())
}

pub fn top_right_pane_id(state: &LayoutState) -> LayoutResult<PaneId> {
    descend(state, |split| match split.axis {
        SplitAxis::Row => split.children.last().cloned(),
        SplitAxis::Column => split.children.first().cloned(),
    })
}

pub fn with_node_updates(state: &LayoutState, updates: Vec<(NodeId, LayoutNode)>) -> LayoutState {
    let mut next = state.clone();
    for (id, node) in updates {
        next.nodes.insert(id, node);
    }
    next
}

pub fn with_nodes(state: &LayoutState, updates: Vec<(NodeId, Option<LayoutNode>)>) -> LayoutState {
    let mut next = state.clone();
    for (id, update) in updates {
        match update {
            Some(node) => {
                next.nodes.insert(id, node);
            }
            None => {
                next.nodes.remove(&id);
            }
        }
    }
    next
}

pub fn with_tabs(state: &LayoutState, updates: Vec<(TabId, Option<TabRecord>)>) -> LayoutState {
    let mut next = state.clone();
    for (id, update) in updates {
        match update {
            Some(tab) => {
                next.tabs.insert(id, tab);
            }
            None => {
                next.tabs.remove(&id);
            }
        }
    }
    next
}
