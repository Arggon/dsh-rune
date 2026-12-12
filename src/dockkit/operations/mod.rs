//! The operation engine: one pure `apply_op` returning the next state plus the
//! operations that undo it (port of `engine/operations.ts`).
//!
//! Purity: `apply_op` clones-on-write. The whole `LayoutState` is not cloned per
//! op; only the maps/vecs the op touches are cloned and replaced, mirroring
//! TS's replace-don't-mutate. State scale is a handful of panes, so this is
//! cheap and keeps the inverse contract exact.
//!
//! Split into submodules by op family; all share the helpers below.

pub(crate) mod focus;
pub(crate) mod structure;
pub(crate) mod tabs;

use std::collections::BTreeMap;

use crate::dockkit::tree::{LayoutError, LayoutResult, get_pane, get_pane_by_id};
use crate::dockkit::types::{ApplyResult, LayoutOp, LayoutState, PaneId, PaneNode, TabId};

/// Capture the focus facts of `pane_ids` plus global focus.
pub(crate) fn focus_snapshot(state: &LayoutState, pane_ids: &[PaneId]) -> LayoutResult<LayoutOp> {
    let mut pane_active_tabs: BTreeMap<PaneId, Option<TabId>> = BTreeMap::new();
    for id in pane_ids {
        let pane = get_pane_by_id(state, id)?;
        pane_active_tabs.insert(id.clone(), pane.active_tab_id.clone());
    }
    let _ = get_pane(
        state,
        &crate::dockkit::types::NodeId::pane(state.active_pane_id.clone()),
    );
    Ok(LayoutOp::RestoreFocus {
        active_pane_id: state.active_pane_id.clone(),
        floats: state.floats.clone(),
        pane_active_tabs,
    })
}

/// Move `pane_id` to the top of the floating z order.
pub(crate) fn raise(floats: &[PaneId], pane_id: &PaneId) -> Vec<PaneId> {
    let mut out: Vec<PaneId> = floats.iter().filter(|id| *id != pane_id).cloned().collect();
    out.push(pane_id.clone());
    out
}

/// Keep `active_pane_id` on a live pane after `state` lost the focused one.
pub(crate) fn reseat_focus(
    mut state: LayoutState,
    removed_pane_id: &PaneId,
) -> LayoutResult<LayoutState> {
    if state.active_pane_id != *removed_pane_id {
        return Ok(state);
    }
    let first = crate::dockkit::tree::first_dock_pane_id(&state)?;
    state.active_pane_id = first;
    Ok(state)
}

/// A fresh empty docked pane.
pub(crate) fn empty_dock_pane(id: PaneId) -> PaneNode {
    PaneNode {
        kind: crate::dockkit::types::PaneKindTag::Pane,
        id,
        host: crate::dockkit::types::PaneHost::Dock,
        tabs: Vec::new(),
        active_tab_id: None,
        rect: None,
    }
}

/// Reject an id that a creating operation expects to be free.
pub(crate) fn assert_free_node(
    state: &LayoutState,
    id: &crate::dockkit::types::NodeId,
) -> LayoutResult<()> {
    if state.nodes.contains_key(id) {
        return Err(LayoutError::Message(format!(
            "layout: node {id} already exists"
        )));
    }
    Ok(())
}

/// Reject a tab id that an opening operation expects to be free.
pub(crate) fn assert_free_tab(state: &LayoutState, id: &TabId) -> LayoutResult<()> {
    if state.tabs.contains_key(id) {
        return Err(LayoutError::Message(format!(
            "layout: tab {id} already exists"
        )));
    }
    Ok(())
}

pub(crate) fn pane_node(pane: PaneNode) -> crate::dockkit::types::LayoutNode {
    crate::dockkit::types::LayoutNode::Pane(Box::new(pane))
}

pub(crate) fn split_node(
    split: crate::dockkit::types::SplitNode,
) -> crate::dockkit::types::LayoutNode {
    crate::dockkit::types::LayoutNode::Split(Box::new(split))
}

/// Apply one operation. When the operation addresses missing nodes or breaks a
/// model rule, returns the TS-equivalent `"layout: ..."` error.
pub fn apply_op(state: &LayoutState, op: &LayoutOp) -> LayoutResult<ApplyResult> {
    match op {
        LayoutOp::Split {
            pane_id,
            axis,
            direction,
            new_pane_id,
            new_split_id,
        } => structure::apply_split(state, pane_id, *axis, *direction, new_pane_id, new_split_id),
        LayoutOp::Merge { pane_id } => structure::apply_merge(state, pane_id),
        LayoutOp::OpenTab {
            pane_id,
            tab,
            index,
        } => tabs::apply_open_tab(state, pane_id, tab, *index),
        LayoutOp::InsertTab {
            pane_id,
            tab,
            index,
        } => tabs::apply_insert_tab(state, pane_id, tab, *index),
        LayoutOp::CloseTab { tab_id } => tabs::apply_close_tab(state, tab_id),
        LayoutOp::InsertPane { pane, tabs, attach } => {
            structure::apply_insert_pane(state, pane, tabs, attach)
        }
        LayoutOp::MoveTab {
            tab_id,
            to_pane_id,
            index,
        } => tabs::apply_move_tab(state, tab_id, to_pane_id, *index),
        LayoutOp::ReorderTab { tab_id, index } => tabs::apply_reorder_tab(state, tab_id, *index),
        LayoutOp::FocusTab { tab_id } => focus::apply_focus_tab(state, tab_id),
        LayoutOp::FocusPane { pane_id } => focus::apply_focus_pane(state, pane_id),
        LayoutOp::Resize { split_id, sizes } => structure::apply_resize(state, split_id, sizes),
        LayoutOp::Float {
            tab_id,
            new_pane_id,
            rect,
        } => focus::apply_float(state, tab_id, new_pane_id, *rect),
        LayoutOp::Unfloat {
            pane_id,
            to_pane_id,
            index,
        } => focus::apply_unfloat(state, pane_id, to_pane_id, *index),
        LayoutOp::MoveFloat { pane_id, x, y } => focus::apply_move_float(state, pane_id, *x, *y),
        LayoutOp::ResizeFloat { pane_id, rect } => focus::apply_resize_float(state, pane_id, *rect),
        LayoutOp::SetExpanded { expanded } => Ok(ApplyResult {
            state: LayoutState {
                expanded: *expanded,
                ..state.clone()
            },
            inverse: vec![LayoutOp::SetExpanded {
                expanded: state.expanded,
            }],
        }),
        LayoutOp::SetMode { mode } => Ok(ApplyResult {
            state: LayoutState {
                mode: *mode,
                ..state.clone()
            },
            inverse: vec![LayoutOp::SetMode { mode: state.mode }],
        }),
        LayoutOp::RestoreFocus {
            active_pane_id,
            floats,
            pane_active_tabs,
        } => focus::apply_restore_focus(state, active_pane_id, floats, pane_active_tabs),
    }
}

/// Fold operations forward, discarding inverses.
pub fn replay(state: &LayoutState, ops: &[LayoutOp]) -> LayoutResult<LayoutState> {
    let mut current = state.clone();
    for op in ops {
        current = apply_op(&current, op)?.state;
    }
    Ok(current)
}

#[cfg(test)]
mod tests;
