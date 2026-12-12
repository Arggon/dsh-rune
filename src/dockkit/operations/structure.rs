//! Structural ops: split / merge / resize / insertPane (port of the matching
//! sections of `engine/operations.ts`).

use crate::dockkit::operations::{
    assert_free_node, assert_free_tab, empty_dock_pane, focus_snapshot, pane_node, reseat_focus,
    split_node,
};
use crate::dockkit::tree::{
    LayoutResult, find_parent, float_index, get_pane_by_id, get_split_by_id, insert_at, msg,
    normalize_sizes, remove_at, replace_in_parent, with_nodes, with_tabs,
};
use crate::dockkit::types::{
    ApplyResult, LayoutOp, LayoutState, NodeId, PaneAttachment, PaneId, PaneNode, SplitAxis,
    SplitDirection, SplitId, SplitKindTag, TabRecord,
};

pub(crate) fn apply_split(
    state: &LayoutState,
    pane_id: &PaneId,
    axis: SplitAxis,
    direction: SplitDirection,
    new_pane_id: &PaneId,
    new_split_id: &SplitId,
) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    if !pane.host.is_dock() {
        return Err(msg("layout: split requires a docked pane"));
    }
    assert_free_node(state, &NodeId::pane(new_pane_id.clone()))?;
    assert_free_node(state, &NodeId::split(new_split_id.clone()))?;
    let new_pane = empty_dock_pane(new_pane_id.clone());
    let parent = find_parent(state, &NodeId::pane(pane_id.clone()));

    if let Some(parent) = parent
        && parent.axis == axis
    {
        let index = parent
            .children
            .iter()
            .position(|child| child == &NodeId::pane(pane_id.clone()))
            .unwrap_or(0);
        let at = if direction == SplitDirection::After {
            index + 1
        } else {
            index
        };
        let children = insert_at(&parent.children, at, NodeId::pane(new_pane_id.clone()));
        let mut sizes = Vec::with_capacity(parent.sizes.len() + 1);
        for (i, size) in parent.sizes.iter().enumerate() {
            if i == index {
                sizes.push(size / 2.0);
                sizes.push(size / 2.0);
            } else {
                sizes.push(*size);
            }
        }
        let parent_id = parent.id.clone();
        let mut updated = parent.clone();
        updated.children = children;
        updated.sizes = sizes;
        let next = with_nodes(
            state,
            vec![
                (NodeId::pane(new_pane_id.clone()), Some(pane_node(new_pane))),
                (NodeId::split(parent_id.clone()), Some(split_node(updated))),
            ],
        );
        return Ok(ApplyResult {
            state: next,
            inverse: vec![
                LayoutOp::Merge {
                    pane_id: new_pane_id.clone(),
                },
                LayoutOp::Resize {
                    split_id: parent_id,
                    sizes: {
                        let orig = get_split_by_id(state, &parent.id)?;
                        orig.sizes
                    },
                },
            ],
        });
    }

    // Wrap: the reference pane's slot takes the new split; compute that swap
    // before the split node exists, or `find_parent` would find the split itself.
    let rehomed = replace_in_parent(
        state,
        &NodeId::pane(pane_id.clone()),
        &NodeId::split(new_split_id.clone()),
    )?;
    let children = if direction == SplitDirection::After {
        vec![
            NodeId::pane(pane_id.clone()),
            NodeId::pane(new_pane_id.clone()),
        ]
    } else {
        vec![
            NodeId::pane(new_pane_id.clone()),
            NodeId::pane(pane_id.clone()),
        ]
    };
    let new_split = crate::dockkit::types::SplitNode {
        kind: SplitKindTag::Split,
        id: new_split_id.clone(),
        axis,
        children,
        sizes: vec![0.5, 0.5],
    };
    let next = with_nodes(
        &rehomed,
        vec![
            (NodeId::pane(new_pane_id.clone()), Some(pane_node(new_pane))),
            (
                NodeId::split(new_split_id.clone()),
                Some(split_node(new_split)),
            ),
        ],
    );
    Ok(ApplyResult {
        state: next,
        inverse: vec![LayoutOp::Merge {
            pane_id: new_pane_id.clone(),
        }],
    })
}

pub(crate) fn apply_merge(state: &LayoutState, pane_id: &PaneId) -> LayoutResult<ApplyResult> {
    let pane = get_pane_by_id(state, pane_id)?;
    if !pane.tabs.is_empty() {
        return Err(msg("layout: merge requires an empty pane"));
    }
    let focus = focus_snapshot(state, &[])?;

    if pane.host.is_float() {
        let index = float_index(state, pane_id)?;
        let dropped_base = LayoutState {
            floats: remove_at(&state.floats, index),
            ..state.clone()
        };
        let dropped = with_nodes(&dropped_base, vec![(NodeId::pane(pane_id.clone()), None)]);
        let next = reseat_focus(dropped, pane_id)?;
        return Ok(ApplyResult {
            state: next,
            inverse: vec![
                LayoutOp::InsertPane {
                    pane: pane.clone(),
                    tabs: Vec::new(),
                    attach: PaneAttachment::Float { index },
                },
                focus,
            ],
        });
    }

    let parent = find_parent(state, &NodeId::pane(pane_id.clone()))
        .ok_or_else(|| msg("layout: the docked root pane cannot be merged"))?;
    let index = parent
        .children
        .iter()
        .position(|child| child == &NodeId::pane(pane_id.clone()))
        .unwrap_or(0);

    if parent.children.len() > 2 {
        let children = remove_at(&parent.children, index);
        let sizes = normalize_sizes(&remove_at(&parent.sizes, index))?;
        let mut updated = parent.clone();
        updated.children = children;
        updated.sizes = sizes;
        let dropped = with_nodes(
            state,
            vec![
                (NodeId::pane(pane_id.clone()), None),
                (NodeId::split(parent.id.clone()), Some(split_node(updated))),
            ],
        );
        let next = reseat_focus(dropped, pane_id)?;
        return Ok(ApplyResult {
            state: next,
            inverse: vec![
                LayoutOp::InsertPane {
                    pane: pane.clone(),
                    tabs: Vec::new(),
                    attach: PaneAttachment::Child {
                        parent_id: parent.id.clone(),
                        index,
                        sizes: parent.sizes,
                    },
                },
                focus,
            ],
        });
    }

    let sibling_id = parent.children[1 - index].clone();
    let collapsed_base = replace_in_parent(state, &NodeId::split(parent.id.clone()), &sibling_id)?;
    let collapsed = with_nodes(
        &collapsed_base,
        vec![
            (NodeId::pane(pane_id.clone()), None),
            (NodeId::split(parent.id.clone()), None),
        ],
    );
    let next = reseat_focus(collapsed, pane_id)?;
    Ok(ApplyResult {
        state: next,
        inverse: vec![
            LayoutOp::InsertPane {
                pane: pane.clone(),
                tabs: Vec::new(),
                attach: PaneAttachment::Wrap {
                    target_id: sibling_id,
                    split: parent,
                },
            },
            focus,
        ],
    })
}

pub(crate) fn apply_resize(
    state: &LayoutState,
    split_id: &SplitId,
    sizes: &[f64],
) -> LayoutResult<ApplyResult> {
    let split = get_split_by_id(state, split_id)?;
    if sizes.len() != split.children.len() {
        return Err(msg("layout: resize sizes do not match the split"));
    }
    if sizes.iter().any(|size| size.is_nan() || *size <= 0.0) {
        return Err(msg("layout: resize sizes must all be above zero"));
    }
    let normalized = normalize_sizes(sizes)?;
    let mut updated = split.clone();
    updated.sizes = normalized;
    let next = with_nodes(
        state,
        vec![(NodeId::split(split_id.clone()), Some(split_node(updated)))],
    );
    Ok(ApplyResult {
        state: next,
        inverse: vec![LayoutOp::Resize {
            split_id: split_id.clone(),
            sizes: split.sizes,
        }],
    })
}

pub(crate) fn apply_insert_pane(
    state: &LayoutState,
    pane: &PaneNode,
    tabs: &[TabRecord],
    attach: &PaneAttachment,
) -> LayoutResult<ApplyResult> {
    assert_free_node(state, &NodeId::pane(pane.id.clone()))?;
    if pane.tabs.len() != tabs.len() {
        return Err(msg("layout: insertPane tab records do not match the pane"));
    }
    if pane.host.is_dock() && !tabs.is_empty() {
        return Err(msg("layout: insertPane returns a docked pane empty"));
    }
    for tab in tabs {
        assert_free_tab(state, &tab.id)?;
    }
    let restored_tab = tabs.first();
    let mut inverse: Vec<LayoutOp> = match restored_tab {
        None => vec![LayoutOp::Merge {
            pane_id: pane.id.clone(),
        }],
        Some(tab) => vec![
            LayoutOp::CloseTab {
                tab_id: tab.id.clone(),
            },
            focus_snapshot(state, &[])?,
        ],
    };

    let tab_updates: Vec<(crate::dockkit::types::TabId, Option<TabRecord>)> = tabs
        .iter()
        .map(|tab| (tab.id.clone(), Some(tab.clone())))
        .collect();

    match attach {
        PaneAttachment::Child {
            parent_id,
            index,
            sizes,
        } => {
            let parent = get_split_by_id(state, parent_id)?;
            let children = insert_at(&parent.children, *index, NodeId::pane(pane.id.clone()));
            if sizes.len() != children.len() {
                return Err(msg("layout: insertPane sizes do not match the split"));
            }
            inverse.push(LayoutOp::Resize {
                split_id: parent_id.clone(),
                sizes: parent.sizes.clone(),
            });
            let with_tabs_state = with_tabs(state, tab_updates);
            let mut updated = parent.clone();
            updated.children = children;
            updated.sizes = sizes.clone();
            let next = with_nodes(
                &with_tabs_state,
                vec![
                    (NodeId::pane(pane.id.clone()), Some(pane_node(pane.clone()))),
                    (NodeId::split(parent_id.clone()), Some(split_node(updated))),
                ],
            );
            Ok(ApplyResult {
                state: next,
                inverse,
            })
        }
        PaneAttachment::Wrap { target_id, split } => {
            if !split.children.contains(&NodeId::pane(pane.id.clone())) {
                return Err(msg("layout: insertPane wrap split does not list the pane"));
            }
            let rehomed = replace_in_parent(state, target_id, &NodeId::split(split.id.clone()))?;
            let with_tabs_state = with_tabs(&rehomed, tab_updates);
            let next = with_nodes(
                &with_tabs_state,
                vec![
                    (NodeId::pane(pane.id.clone()), Some(pane_node(pane.clone()))),
                    (
                        NodeId::split(split.id.clone()),
                        Some(split_node(split.clone())),
                    ),
                ],
            );
            Ok(ApplyResult {
                state: next,
                inverse,
            })
        }
        PaneAttachment::Float { index } => {
            if !pane.host.is_float() {
                return Err(msg("layout: float attachment requires a floating pane"));
            }
            let floats = insert_at(&state.floats, *index, pane.id.clone());
            let floated = LayoutState {
                floats,
                ..state.clone()
            };
            let with_tabs_state = with_tabs(&floated, tab_updates);
            let next = with_nodes(
                &with_tabs_state,
                vec![(NodeId::pane(pane.id.clone()), Some(pane_node(pane.clone())))],
            );
            Ok(ApplyResult {
                state: next,
                inverse,
            })
        }
    }
}
