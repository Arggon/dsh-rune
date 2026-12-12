//! Focus and float ops: focusTab / focusPane / float / unfloat / moveFloat /
//! resizeFloat / restoreFocus.

use std::collections::BTreeMap;

use crate::dockkit::operations::{assert_free_node, focus_snapshot, pane_node, raise};
use crate::dockkit::tree::{
    LayoutResult, find_tab_pane, float_index, float_rect, get_pane_by_id, get_tab, insert_at, msg,
    neighbour_tab_id, only_tab_id, pane_with_tabs, remove_at, with_nodes,
};
use crate::dockkit::types::{ApplyResult, FloatRect, LayoutOp, LayoutState, NodeId, PaneId, TabId};

pub(crate) fn apply_focus_tab(state: &LayoutState, tab_id: &TabId) -> LayoutResult<ApplyResult> {
    let pane = find_tab_pane(state, tab_id)?;
    let focus = focus_snapshot(state, std::slice::from_ref(&pane.id))?;
    let mut updated = pane.clone();
    updated.active_tab_id = Some(tab_id.clone());
    let focused = with_nodes(
        state,
        vec![(NodeId::pane(pane.id.clone()), Some(pane_node(updated)))],
    );
    let floats = if pane.host.is_float() {
        raise(&focused.floats, &pane.id)
    } else {
        focused.floats.clone()
    };
    Ok(ApplyResult {
        state: LayoutState {
            active_pane_id: pane.id.clone(),
            floats,
            ..focused
        },
        inverse: vec![focus],
    })
}

pub(crate) fn apply_focus_pane(state: &LayoutState, pane_id: &PaneId) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    let focus = focus_snapshot(state, &[])?;
    let floats = if pane.host.is_float() {
        raise(&state.floats, &pane.id)
    } else {
        state.floats.clone()
    };
    Ok(ApplyResult {
        state: LayoutState {
            active_pane_id: pane_id.clone(),
            floats,
            ..state.clone()
        },
        inverse: vec![focus],
    })
}

pub(crate) fn apply_float(
    state: &LayoutState,
    tab_id: &TabId,
    new_pane_id: &PaneId,
    rect: FloatRect,
) -> LayoutResult<ApplyResult> {
    let _ = get_tab(state, tab_id)?;
    let from = find_tab_pane(state, tab_id)?;
    if !from.host.is_dock() {
        return Err(msg("layout: float requires a docked tab"));
    }
    assert_free_node(state, &NodeId::pane(new_pane_id.clone()))?;
    let index = from
        .tabs
        .iter()
        .position(|entry| entry == tab_id)
        .unwrap_or(0);
    let focus = focus_snapshot(state, std::slice::from_ref(&from.id))?;
    let active = if from.active_tab_id.as_ref() == Some(tab_id) {
        neighbour_tab_id(&from.tabs, index)
    } else {
        from.active_tab_id.clone()
    };
    let floated_pane = crate::dockkit::types::PaneNode {
        kind: crate::dockkit::types::PaneKindTag::Pane,
        id: new_pane_id.clone(),
        host: crate::dockkit::types::PaneHost::Float,
        tabs: vec![tab_id.clone()],
        active_tab_id: Some(tab_id.clone()),
        rect: Some(rect),
    };
    let floated = with_nodes(
        state,
        vec![
            (
                NodeId::pane(from.id.clone()),
                Some(pane_node(pane_with_tabs(
                    &from,
                    remove_at(&from.tabs, index),
                    active,
                ))),
            ),
            (
                NodeId::pane(new_pane_id.clone()),
                Some(pane_node(floated_pane)),
            ),
        ],
    );
    let mut floats = floated.floats.clone();
    floats.push(new_pane_id.clone());
    Ok(ApplyResult {
        state: LayoutState {
            floats,
            active_pane_id: new_pane_id.clone(),
            ..floated
        },
        inverse: vec![
            LayoutOp::Unfloat {
                pane_id: new_pane_id.clone(),
                to_pane_id: from.id.clone(),
                index,
            },
            focus,
        ],
    })
}

pub(crate) fn apply_unfloat(
    state: &LayoutState,
    pane_id: &PaneId,
    to_pane_id: &PaneId,
    index: usize,
) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    let rect = float_rect(&pane)?;
    let tab_id = only_tab_id(&pane)?;
    let to = get_pane_by_id(state, to_pane_id)?;
    if !to.host.is_dock() {
        return Err(msg("layout: unfloat target must be docked"));
    }
    let focus = focus_snapshot(state, std::slice::from_ref(&to.id))?;
    let at = float_index(state, pane_id)?;
    let base = LayoutState {
        floats: remove_at(&state.floats, at),
        ..state.clone()
    };
    let docked = with_nodes(
        &base,
        vec![
            (NodeId::pane(pane_id.clone()), None),
            (
                NodeId::pane(to.id.clone()),
                Some(pane_node(pane_with_tabs(
                    &to,
                    insert_at(&to.tabs, index, tab_id.clone()),
                    Some(tab_id.clone()),
                ))),
            ),
        ],
    );
    Ok(ApplyResult {
        state: LayoutState {
            active_pane_id: to.id.clone(),
            ..docked
        },
        inverse: vec![
            LayoutOp::Float {
                tab_id,
                new_pane_id: pane_id.clone(),
                rect,
            },
            focus,
        ],
    })
}

fn reshape_float(
    state: &LayoutState,
    pane: &crate::dockkit::types::PaneNode,
    rect: FloatRect,
) -> LayoutResult<LayoutState> {
    let mut updated = pane.clone();
    updated.rect = Some(rect);
    let reshaped = with_nodes(
        state,
        vec![(NodeId::pane(pane.id.clone()), Some(pane_node(updated)))],
    );
    Ok(LayoutState {
        active_pane_id: pane.id.clone(),
        floats: raise(&reshaped.floats, &pane.id),
        ..reshaped
    })
}

pub(crate) fn apply_move_float(
    state: &LayoutState,
    pane_id: &PaneId,
    x: f64,
    y: f64,
) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    let rect = float_rect(&pane)?;
    let next_rect = FloatRect { x, y, ..rect };
    Ok(ApplyResult {
        state: reshape_float(state, &pane, next_rect)?,
        inverse: vec![
            LayoutOp::MoveFloat {
                pane_id: pane_id.clone(),
                x: rect.x,
                y: rect.y,
            },
            focus_snapshot(state, &[])?,
        ],
    })
}

pub(crate) fn apply_resize_float(
    state: &LayoutState,
    pane_id: &PaneId,
    rect: FloatRect,
) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    let old = float_rect(&pane)?;
    if rect.width.is_nan() || rect.width <= 0.0 || rect.height.is_nan() || rect.height <= 0.0 {
        return Err(msg("layout: float size must be above zero"));
    }
    Ok(ApplyResult {
        state: reshape_float(state, &pane, rect)?,
        inverse: vec![
            LayoutOp::ResizeFloat {
                pane_id: pane_id.clone(),
                rect: old,
            },
            focus_snapshot(state, &[])?,
        ],
    })
}

pub(crate) fn apply_restore_focus(
    state: &LayoutState,
    active_pane_id: &PaneId,
    floats: &[PaneId],
    pane_active_tabs: &BTreeMap<PaneId, Option<TabId>>,
) -> LayoutResult<ApplyResult> {
    let ids: Vec<PaneId> = pane_active_tabs.keys().cloned().collect();
    let inverse = focus_snapshot(state, &ids)?;
    for pane_id in floats {
        let pane = get_pane_by_id(state, pane_id)?;
        if !pane.host.is_float() {
            return Err(msg(format!(
                "layout: restoreFocus lists docked pane {pane_id} as floating"
            )));
        }
    }
    let mut next = state.clone();
    for (pane_id, active_tab_id) in pane_active_tabs {
        let pane = get_pane_by_id(&next, pane_id)?;
        let mut updated = pane.clone();
        updated.active_tab_id = active_tab_id.clone();
        next = with_nodes(
            &next,
            vec![(NodeId::pane(pane_id.clone()), Some(pane_node(updated)))],
        );
    }
    let _ = get_pane_by_id(&next, active_pane_id)?;
    next.active_pane_id = active_pane_id.clone();
    next.floats = floats.to_vec();
    Ok(ApplyResult {
        state: next,
        inverse: vec![inverse],
    })
}
