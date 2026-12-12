//! Planner intents (port of the `plan*` functions in `engine/planner.ts`).

use crate::dockkit::constraints::{
    FLOAT_DEFAULT_SIZE, MIN_PANE_FRACTION, can_split, clamp_sizes, zone_split,
};
use crate::dockkit::initial::{IdMinter, TabFactory};
use crate::dockkit::planner::{
    OpenContentInput, PlannedTab, active_dock_pane_id, find_content_tab, tab_into,
};
use crate::dockkit::tree::{LayoutResult, find_tab_pane, get_pane_by_id, get_tab};
use crate::dockkit::types::{
    DockMode, DockZone, FloatRect, LayoutOp, LayoutState, PaneId, SplitDirection, TabId,
};

const FLOAT_CASCADE_STEP: f64 = 24.0;
const FLOAT_ORIGIN: (f64, f64) = (160.0, 120.0);

/// Expand or collapse the docked area.
pub fn plan_set_expanded(state: &LayoutState, expanded: bool) -> Vec<LayoutOp> {
    if state.expanded == expanded {
        Vec::new()
    } else {
        vec![LayoutOp::SetExpanded { expanded }]
    }
}

/// Switch the presentation.
pub fn plan_set_mode(state: &LayoutState, mode: DockMode) -> Vec<LayoutOp> {
    if state.mode == mode {
        Vec::new()
    } else {
        vec![LayoutOp::SetMode { mode }]
    }
}

/// Split a pane to its right and seed the new pane.
pub fn plan_split_pane(
    state: &LayoutState,
    mint: &mut IdMinter,
    pane_id: Option<PaneId>,
    make_pane_tab: Option<TabFactory>,
) -> LayoutResult<Vec<LayoutOp>> {
    if !can_split(state) {
        return Ok(Vec::new());
    }
    let target = match pane_id {
        Some(id) => id,
        None => active_dock_pane_id(state)?,
    };
    if !get_pane_by_id(state, &target)?.host.is_dock() {
        return Ok(Vec::new());
    }
    let new_pane_id = mint.next_pane();
    let new_split_id = mint.next_split();
    let mut ops = vec![LayoutOp::Split {
        pane_id: target,
        axis: crate::dockkit::types::SplitAxis::Row,
        direction: SplitDirection::After,
        new_pane_id: new_pane_id.clone(),
        new_split_id,
    }];
    if let Some(factory) = make_pane_tab {
        let seed = factory(mint.next_tab());
        ops.push(LayoutOp::OpenTab {
            pane_id: new_pane_id,
            tab: seed,
            index: 0,
        });
    }
    Ok(ops)
}

/// Seat the embedder's seeded tab at the end of a docked pane's strip.
pub fn plan_add_tab(
    state: &LayoutState,
    mint: &mut IdMinter,
    pane_id: &PaneId,
    make_tab: Option<TabFactory>,
) -> LayoutResult<Vec<LayoutOp>> {
    let Some(factory) = make_tab else {
        return Ok(Vec::new());
    };
    let pane = get_pane_by_id(state, pane_id)?;
    if !pane.host.is_dock() {
        return Ok(Vec::new());
    }
    let tab = factory(mint.next_tab());
    Ok(vec![LayoutOp::OpenTab {
        pane_id: pane_id.clone(),
        tab,
        index: pane.tabs.len(),
    }])
}

/// Open content, or focus the tab already showing it.
pub fn plan_open_content(
    state: &LayoutState,
    mint: &mut IdMinter,
    input: &OpenContentInput,
) -> LayoutResult<PlannedTab> {
    let existing = if !input.reveal_if_opened {
        None
    } else {
        find_content_tab(state, &input.content_id, Some(&input.kind))?
    };
    if let Some(existing) = existing {
        return Ok(PlannedTab {
            ops: vec![LayoutOp::FocusTab {
                tab_id: existing.clone(),
            }],
            tab_id: existing,
        });
    }
    let pane_id = match &input.pane_id {
        Some(id) => id.clone(),
        None => active_dock_pane_id(state)?,
    };
    let tab = crate::dockkit::types::TabRecord {
        id: mint.next_tab(),
        kind: input.kind.clone(),
        content_id: input.content_id.clone(),
        title: input.title.clone(),
    };
    let index = input.index.unwrap_or_else(|| {
        get_pane_by_id(state, &pane_id)
            .map(|pane| pane.tabs.len())
            .unwrap_or(0)
    });
    Ok(PlannedTab {
        ops: vec![LayoutOp::OpenTab {
            pane_id,
            tab: tab.clone(),
            index,
        }],
        tab_id: tab.id,
    })
}

/// Open a second, independent tab on the same content, beside the original.
pub fn plan_duplicate_tab(
    state: &LayoutState,
    mint: &mut IdMinter,
    tab_id: &TabId,
) -> LayoutResult<PlannedTab> {
    let source = get_tab(state, tab_id)?;
    let pane = find_tab_pane(state, tab_id)?;
    let (host, index) = if pane.host.is_dock() {
        let at = pane
            .tabs
            .iter()
            .position(|entry| entry == tab_id)
            .unwrap_or(0);
        (pane.id.clone(), at + 1)
    } else {
        let host = active_dock_pane_id(state)?;
        let len = get_pane_by_id(state, &host)?.tabs.len();
        (host, len)
    };
    let tab = crate::dockkit::types::TabRecord {
        id: mint.next_tab(),
        ..source
    };
    Ok(PlannedTab {
        ops: vec![LayoutOp::OpenTab {
            pane_id: host,
            tab: tab.clone(),
            index,
        }],
        tab_id: tab.id,
    })
}

/// Put a tab at an explicit strip slot.
pub fn plan_place_tab(
    state: &LayoutState,
    tab_id: &TabId,
    to_pane_id: &PaneId,
    index: usize,
) -> LayoutResult<Vec<LayoutOp>> {
    let source = find_tab_pane(state, tab_id)?;
    if !get_pane_by_id(state, to_pane_id)?.host.is_dock() {
        return Ok(Vec::new());
    }
    if source.id == *to_pane_id {
        let from = source
            .tabs
            .iter()
            .position(|entry| entry == tab_id)
            .unwrap_or(0);
        let to = if index > from { index - 1 } else { index };
        if to == from {
            return Ok(Vec::new());
        }
        return Ok(vec![LayoutOp::ReorderTab {
            tab_id: tab_id.clone(),
            index: to,
        }]);
    }
    Ok(vec![tab_into(&source, tab_id, to_pane_id, index)])
}

/// Resolve a tab release on a pane body.
pub fn plan_drop_tab(
    state: &LayoutState,
    mint: &mut IdMinter,
    tab_id: &TabId,
    target_pane_id: &PaneId,
    zone: DockZone,
    make_tab: Option<TabFactory>,
) -> LayoutResult<Vec<LayoutOp>> {
    let source = find_tab_pane(state, tab_id)?;
    let target = get_pane_by_id(state, target_pane_id)?;
    if !target.host.is_dock() {
        return Ok(Vec::new());
    }
    let split = zone_split(zone);

    let Some((axis, direction)) = split else {
        if source.id == *target_pane_id {
            return Ok(Vec::new());
        }
        return Ok(vec![tab_into(
            &source,
            tab_id,
            target_pane_id,
            target.tabs.len(),
        )]);
    };

    let vacates = source.id == *target_pane_id && source.tabs.len() == 1;
    if vacates && make_tab.is_none() {
        return Ok(Vec::new());
    }
    if !can_split(state) {
        return Ok(Vec::new());
    }
    let new_pane_id = mint.next_pane();
    let new_split_id = mint.next_split();
    let mut ops = vec![LayoutOp::Split {
        pane_id: target_pane_id.clone(),
        axis,
        direction,
        new_pane_id: new_pane_id.clone(),
        new_split_id,
    }];
    if vacates && let Some(factory) = make_tab {
        ops.push(LayoutOp::OpenTab {
            pane_id: target_pane_id.clone(),
            tab: factory(mint.next_tab()),
            index: source.tabs.len(),
        });
    }
    ops.push(tab_into(&source, tab_id, &new_pane_id, 0));
    Ok(ops)
}

/// Take a tab out into a floating panel.
pub fn plan_float_tab(
    state: &LayoutState,
    mint: &mut IdMinter,
    tab_id: &TabId,
    rect: Option<FloatRect>,
) -> LayoutResult<(Vec<LayoutOp>, PaneId)> {
    let step = state.floats.len() as f64 * FLOAT_CASCADE_STEP;
    let new_pane_id = mint.next_float();
    let resolved = rect.unwrap_or(FloatRect {
        x: FLOAT_ORIGIN.0 + step,
        y: FLOAT_ORIGIN.1 + step,
        width: FLOAT_DEFAULT_SIZE.0,
        height: FLOAT_DEFAULT_SIZE.1,
    });
    Ok((
        vec![LayoutOp::Float {
            tab_id: tab_id.clone(),
            new_pane_id: new_pane_id.clone(),
            rect: resolved,
        }],
        new_pane_id,
    ))
}

/// Send a floating panel's tab back into the docked tree.
pub fn plan_unfloat_pane(
    state: &LayoutState,
    pane_id: &PaneId,
    to_pane_id: Option<PaneId>,
) -> LayoutResult<Vec<LayoutOp>> {
    let destination = match to_pane_id {
        Some(id) => id,
        None => active_dock_pane_id(state)?,
    };
    let len = get_pane_by_id(state, &destination)?.tabs.len();
    Ok(vec![LayoutOp::Unfloat {
        pane_id: pane_id.clone(),
        to_pane_id: destination,
        index: len,
    }])
}

/// Record the net sizes of a divider drag, clamped to the pane minimum.
pub fn plan_resize_split(
    split_id: &crate::dockkit::types::SplitId,
    sizes: &[f64],
    minimum: Option<f64>,
) -> Vec<LayoutOp> {
    vec![LayoutOp::Resize {
        split_id: split_id.clone(),
        sizes: clamp_sizes(sizes, minimum.unwrap_or(MIN_PANE_FRACTION)),
    }]
}

#[cfg(test)]
mod tests;
