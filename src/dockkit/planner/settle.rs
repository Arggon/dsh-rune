//! `planSettle`: keep the docked area populated after an intent.

use crate::dockkit::initial::{IdMinter, TabFactory};
use crate::dockkit::operations::apply_op;
use crate::dockkit::tree::{LayoutResult, dock_pane_ids, get_node, get_pane_by_id};
use crate::dockkit::types::{LayoutNode, LayoutOp, LayoutState};

/// Drop every docked pane the intent left empty, innermost first; reseed an
/// emptied root pane through the factory when one is supplied.
pub fn plan_settle(
    state: &LayoutState,
    mint: &mut IdMinter,
    make_tab: Option<TabFactory>,
) -> LayoutResult<Vec<LayoutOp>> {
    let mut ops: Vec<LayoutOp> = Vec::new();
    let mut current = state.clone();
    loop {
        let emptied = dock_pane_ids(&current)?.into_iter().find(|id| {
            *id != current.root_id_as_pane()
                && get_pane_by_id(&current, id)
                    .map(|pane| pane.tabs.is_empty())
                    .unwrap_or(false)
        });
        let Some(emptied) = emptied else { break };
        let merge = LayoutOp::Merge { pane_id: emptied };
        current = apply_op(&current, &merge)?.state;
        ops.push(merge);
    }
    let root = get_node(&current, &current.root_id)?.clone();
    if let LayoutNode::Pane(pane) = root
        && pane.tabs.is_empty()
        && let Some(factory) = make_tab
    {
        ops.push(LayoutOp::OpenTab {
            pane_id: pane.id.clone(),
            tab: factory(mint.next_tab()),
            index: 0,
        });
    }
    Ok(ops)
}

// `root_id` as a `PaneId` when the root is a pane; used only for the emptied
// loop's "not the root" guard, matching TS's `id !== current.rootId`.
trait RootPane {
    fn root_id_as_pane(&self) -> crate::dockkit::types::PaneId;
}

impl RootPane for LayoutState {
    fn root_id_as_pane(&self) -> crate::dockkit::types::PaneId {
        self.root_id.as_pane_id()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dockkit::operations::apply_op;
    use crate::dockkit::planner::plan_split_pane;
    use crate::dockkit::test_fixtures::{seed_tab, seeded_state};
    use crate::dockkit::tree::{dock_pane_ids, find_tab_pane, get_pane, get_pane_by_id};
    use crate::dockkit::types::LayoutOp;

    fn apply_all(state: &LayoutState, ops: &[LayoutOp]) -> LayoutState {
        let mut current = state.clone();
        for op in ops {
            current = apply_op(&current, op).unwrap().state;
        }
        current
    }

    fn two_panes() -> (LayoutState, crate::dockkit::initial::IdMinter) {
        let (state, mut mint) = seeded_state();
        let split = apply_all(
            &state,
            &plan_split_pane(&state, &mut mint, None, Some(seed_tab)).unwrap(),
        );
        (split, mint)
    }

    #[test]
    fn settle_plans_nothing_when_populated() {
        let (state, mut mint) = two_panes();
        assert!(
            plan_settle(&state, &mut mint, Some(seed_tab))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn settle_merges_emptied_panes() {
        let (state, mut mint) = two_panes();
        let ids = dock_pane_ids(&state).unwrap();
        let (left, right) = (ids[0].clone(), ids[1].clone());
        let third = apply_all(
            &state,
            &plan_split_pane(&state, &mut mint, Some(right.clone()), Some(seed_tab)).unwrap(),
        );
        // Empty every pane except the leftmost by closing their tabs.
        let mut emptied = third.clone();
        let to_close: Vec<_> = dock_pane_ids(&third)
            .unwrap()
            .iter()
            .filter(|id| *id != &left)
            .flat_map(|id| get_pane_by_id(&third, id).unwrap().tabs)
            .collect();
        for tab_id in to_close {
            emptied = apply_all(&emptied, &[LayoutOp::CloseTab { tab_id }]);
        }
        let ops = plan_settle(&emptied, &mut mint, Some(seed_tab)).unwrap();
        let types: Vec<&str> = ops.iter().map(|op| op.type_name()).collect();
        assert_eq!(types, vec!["merge", "merge"]);
        assert_eq!(
            dock_pane_ids(&apply_all(&emptied, &ops)).unwrap(),
            vec![left]
        );
        let _ = find_tab_pane;
        let _ = get_pane;
    }

    #[test]
    fn settle_reseeds_emptied_root_only_with_factory() {
        let (state, mut mint) = seeded_state();
        let tab_id = get_pane(&state, &state.root_id).unwrap().tabs[0].clone();
        let emptied = apply_all(&state, &[LayoutOp::CloseTab { tab_id }]);
        let reseeded = plan_settle(&emptied, &mut mint, Some(seed_tab)).unwrap();
        let types: Vec<&str> = reseeded.iter().map(|op| op.type_name()).collect();
        assert_eq!(types, vec!["openTab"]);
        assert_eq!(
            get_pane(&apply_all(&emptied, &reseeded), &emptied.root_id)
                .unwrap()
                .tabs
                .len(),
            1
        );
        assert!(plan_settle(&emptied, &mut mint, None).unwrap().is_empty());
    }
}
