//! Tab ops: openTab / insertTab / closeTab / moveTab / reorderTab.

use crate::dockkit::operations::{assert_free_tab, focus_snapshot, pane_node, reseat_focus};
use crate::dockkit::tree::{
    LayoutResult, find_tab_pane, float_index, get_pane_by_id, get_tab, insert_at, msg,
    neighbour_tab_id, pane_with_tabs, remove_at, with_nodes, with_tabs,
};
use crate::dockkit::types::{
    ApplyResult, LayoutOp, LayoutState, NodeId, PaneAttachment, PaneId, TabId, TabRecord,
};

pub(crate) fn apply_open_tab(
    state: &LayoutState,
    pane_id: &PaneId,
    tab: &TabRecord,
    index: usize,
) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    if !pane.host.is_dock() {
        return Err(msg("layout: openTab requires a docked pane"));
    }
    assert_free_tab(state, &tab.id)?;
    let focus = focus_snapshot(state, std::slice::from_ref(&pane.id))?;
    let with_tab = with_tabs(state, vec![(tab.id.clone(), Some(tab.clone()))]);
    let seated_pane = pane_with_tabs(
        &pane,
        insert_at(&pane.tabs, index, tab.id.clone()),
        Some(tab.id.clone()),
    );
    let seated = with_nodes(
        &with_tab,
        vec![(NodeId::pane(pane_id.clone()), Some(pane_node(seated_pane)))],
    );
    Ok(ApplyResult {
        state: LayoutState {
            active_pane_id: pane_id.clone(),
            ..seated
        },
        inverse: vec![
            LayoutOp::CloseTab {
                tab_id: tab.id.clone(),
            },
            focus,
        ],
    })
}

pub(crate) fn apply_insert_tab(
    state: &LayoutState,
    pane_id: &PaneId,
    tab: &TabRecord,
    index: usize,
) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    if !pane.host.is_dock() {
        return Err(msg("layout: insertTab requires a docked pane"));
    }
    assert_free_tab(state, &tab.id)?;
    let focus = focus_snapshot(state, std::slice::from_ref(&pane.id))?;
    let tabs = insert_at(&pane.tabs, index, tab.id.clone());
    let active = pane.active_tab_id.clone().or_else(|| Some(tab.id.clone()));
    let with_tab = with_tabs(state, vec![(tab.id.clone(), Some(tab.clone()))]);
    let seated = with_nodes(
        &with_tab,
        vec![(
            NodeId::pane(pane_id.clone()),
            Some(pane_node(pane_with_tabs(&pane, tabs, active))),
        )],
    );
    Ok(ApplyResult {
        state: seated,
        inverse: vec![
            LayoutOp::CloseTab {
                tab_id: tab.id.clone(),
            },
            focus,
        ],
    })
}

pub(crate) fn apply_close_tab(state: &LayoutState, tab_id: &TabId) -> LayoutResult<ApplyResult> {
    let tab = get_tab(state, tab_id)?;
    let pane = find_tab_pane(state, tab_id)?;
    let index = pane
        .tabs
        .iter()
        .position(|entry| entry == tab_id)
        .unwrap_or(0);
    let focus = focus_snapshot(state, std::slice::from_ref(&pane.id))?;

    if pane.host.is_float() {
        let float_at = float_index(state, &pane.id)?;
        let base = LayoutState {
            floats: remove_at(&state.floats, float_at),
            ..state.clone()
        };
        let dropped = with_tabs(
            &with_nodes(&base, vec![(NodeId::pane(pane.id.clone()), None)]),
            vec![(tab_id.clone(), None)],
        );
        let next = reseat_focus(dropped, &pane.id)?;
        return Ok(ApplyResult {
            state: next,
            inverse: vec![
                LayoutOp::InsertPane {
                    pane: pane.clone(),
                    tabs: vec![tab],
                    attach: PaneAttachment::Float { index: float_at },
                },
                focus,
            ],
        });
    }

    let active = if pane.active_tab_id.as_ref() == Some(tab_id) {
        neighbour_tab_id(&pane.tabs, index)
    } else {
        pane.active_tab_id.clone()
    };
    let seated = pane_with_tabs(&pane, remove_at(&pane.tabs, index), active);
    let next = with_tabs(
        &with_nodes(
            state,
            vec![(NodeId::pane(pane.id.clone()), Some(pane_node(seated)))],
        ),
        vec![(tab_id.clone(), None)],
    );
    Ok(ApplyResult {
        state: next,
        inverse: vec![
            LayoutOp::InsertTab {
                pane_id: pane.id.clone(),
                tab,
                index,
            },
            focus,
        ],
    })
}

pub(crate) fn apply_move_tab(
    state: &LayoutState,
    tab_id: &TabId,
    to_pane_id: &PaneId,
    index: usize,
) -> LayoutResult<ApplyResult> {
    let from = find_tab_pane(state, tab_id)?;
    if !from.host.is_dock() {
        return Err(msg("layout: moveTab source must be docked; use unfloat"));
    }
    let to = get_pane_by_id(state, to_pane_id)?;
    if !to.host.is_dock() {
        return Err(msg("layout: moveTab target must be docked"));
    }
    if to.id == from.id {
        return Err(msg("layout: moveTab across one pane; use reorderTab"));
    }
    let index_from = from
        .tabs
        .iter()
        .position(|entry| entry == tab_id)
        .unwrap_or(0);
    let focus = focus_snapshot(state, &[from.id.clone(), to.id.clone()])?;
    let active = if from.active_tab_id.as_ref() == Some(tab_id) {
        neighbour_tab_id(&from.tabs, index_from)
    } else {
        from.active_tab_id.clone()
    };
    let moved = with_nodes(
        state,
        vec![
            (
                NodeId::pane(from.id.clone()),
                Some(pane_node(pane_with_tabs(
                    &from,
                    remove_at(&from.tabs, index_from),
                    active,
                ))),
            ),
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
            ..moved
        },
        inverse: vec![
            LayoutOp::MoveTab {
                tab_id: tab_id.clone(),
                to_pane_id: from.id.clone(),
                index: index_from,
            },
            focus,
        ],
    })
}

pub(crate) fn apply_reorder_tab(
    state: &LayoutState,
    tab_id: &TabId,
    index: usize,
) -> LayoutResult<ApplyResult> {
    let pane = find_tab_pane(state, tab_id)?;
    let from = pane
        .tabs
        .iter()
        .position(|entry| entry == tab_id)
        .unwrap_or(0);
    let tabs = insert_at(&remove_at(&pane.tabs, from), index, tab_id.clone());
    let mut updated = pane.clone();
    updated.tabs = tabs;
    let next = with_nodes(
        state,
        vec![(NodeId::pane(pane.id.clone()), Some(pane_node(updated)))],
    );
    Ok(ApplyResult {
        state: next,
        inverse: vec![LayoutOp::ReorderTab {
            tab_id: tab_id.clone(),
            index: from,
        }],
    })
}
