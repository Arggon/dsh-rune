//! Intent planning: each interaction as a pure function from the current
//! state to the operations that carry it out (port of `engine/planner.ts`).
//!
//! Planners mint the ids their operations create and enforce the interaction
//! limits, but they hold no state and apply nothing. A planner returning no
//! operations means the intent changes nothing.
//!
//! TS factories are closures `(id) => TabRecord`; Rust ports take
//! `Option<TabFactory>` (a plain `fn` pointer), so callers that need captured
//! state pre-build the record or pass a stateless factory. The fixtures'
//! `seedTab`/`fileTab` are stateless and port directly.

pub(crate) mod intents;
pub(crate) mod settle;

pub use intents::{plan_float_tab, plan_resize_split, plan_split_pane, plan_unfloat_pane};
pub use settle::plan_settle;

use crate::dockkit::tree::LayoutResult;
use crate::dockkit::types::{LayoutState, PaneId, PaneNode, TabId};

/// Where a new tab should go and what it should say.
#[derive(Clone, Debug)]
pub struct OpenContentInput {
    pub content_id: String,
    pub title: String,
    pub kind: String,
    pub pane_id: Option<PaneId>,
    pub index: Option<usize>,
    pub reveal_if_opened: bool,
}

impl OpenContentInput {
    pub fn new(
        content_id: impl Into<String>,
        title: impl Into<String>,
        kind: impl Into<String>,
    ) -> Self {
        Self {
            content_id: content_id.into(),
            title: title.into(),
            kind: kind.into(),
            pane_id: None,
            index: None,
            reveal_if_opened: true,
        }
    }
}

/// An intent that both acts and names the tab it settled on.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedTab {
    pub ops: Vec<crate::dockkit::types::LayoutOp>,
    pub tab_id: TabId,
}

/// First tab in one pane carrying `content_id`, in strip order.
pub fn find_pane_content_tab(
    state: &LayoutState,
    pane_id: &PaneId,
    content_id: &str,
    kind: Option<&str>,
) -> LayoutResult<Option<TabId>> {
    let pane = crate::dockkit::tree::get_pane_by_id(state, pane_id)?;
    for tab_id in &pane.tabs {
        if let Some(tab) = state.tabs.get(tab_id)
            && tab.content_id == content_id
            && kind.is_none_or(|k| tab.kind == k)
        {
            return Ok(Some(tab_id.clone()));
        }
    }
    Ok(None)
}

/// First tab carrying `content_id`, docked panes first, in visual order.
pub fn find_content_tab(
    state: &LayoutState,
    content_id: &str,
    kind: Option<&str>,
) -> LayoutResult<Option<TabId>> {
    let mut search: Vec<PaneId> = crate::dockkit::tree::dock_pane_ids(state)?;
    search.extend(state.floats.iter().cloned());
    for pane_id in &search {
        if let Some(found) = find_pane_content_tab(state, pane_id, content_id, kind)? {
            return Ok(Some(found));
        }
    }
    Ok(None)
}

/// The pane a new tab lands in: the active pane when docked, else the first docked pane.
pub fn active_dock_pane_id(state: &LayoutState) -> LayoutResult<PaneId> {
    let active = crate::dockkit::tree::get_pane_by_id(state, &state.active_pane_id)?;
    if active.host.is_dock() {
        Ok(active.id)
    } else {
        crate::dockkit::tree::first_dock_pane_id(state)
    }
}

pub(crate) fn tab_into(
    source: &PaneNode,
    tab_id: &TabId,
    to_pane_id: &PaneId,
    index: usize,
) -> crate::dockkit::types::LayoutOp {
    if source.host.is_float() {
        crate::dockkit::types::LayoutOp::Unfloat {
            pane_id: source.id.clone(),
            to_pane_id: to_pane_id.clone(),
            index,
        }
    } else {
        crate::dockkit::types::LayoutOp::MoveTab {
            tab_id: tab_id.clone(),
            to_pane_id: to_pane_id.clone(),
            index,
        }
    }
}
