//! Mirrored TS spec imports; several names are exercised only by
//! sibling modules in this test suite.
#![allow(unused_imports)]

use super::common::*;
use crate::dockkit::operations::{apply_op, replay};
use crate::dockkit::test_fixtures::{as_pane, as_split, as_tab, file_tab, seed_tab};
use crate::dockkit::tree::{
    LayoutResult, dock_pane_ids, first_dock_pane_id, float_index, float_rect, get_pane,
    get_pane_by_id, get_split, get_split_by_id, get_tab, neighbour_tab_id, normalize_sizes,
    only_tab_id, top_right_pane_id,
};
use crate::dockkit::types::{
    ApplyResult, DockMode, LayoutOp, LayoutState, PaneHost, PaneId, SplitAxis, SplitDirection,
    TabId,
};

#[test]
fn initial_state_starts_collapsed_with_one_docked_pane() {
    let f = fixture();
    assert!(!f.state.expanded);
    assert_eq!(dock_pane_ids(&f.state).unwrap(), vec![f.pane_id.clone()]);
    assert!(f.state.floats.is_empty());
    assert_eq!(f.state.active_pane_id, f.pane_id);
    let pane = get_pane_by_id(&f.state, &f.pane_id).unwrap();
    assert_eq!(pane.tabs, vec![f.guide_tab_id.clone()]);
    assert_eq!(pane.active_tab_id, Some(f.guide_tab_id.clone()));
    assert_eq!(f.state.tabs[&f.guide_tab_id].kind, "seed");
}

#[test]
fn split_wraps_reference_pane_and_adds_empty_sibling() {
    let mut f = fixture();
    let (after, new_id) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let root = get_split(&after, &after.root_id).unwrap();
    assert_eq!(root.axis, SplitAxis::Row);
    assert_eq!(root.children.len(), 2);
    assert_eq!(
        root.children[0],
        crate::dockkit::types::NodeId::pane(f.pane_id.clone())
    );
    assert_eq!(root.sizes, vec![0.5, 0.5]);
    assert_eq!(dock_pane_ids(&after).unwrap().len(), 2);
    let sibling = get_pane(&after, &root.children[1]).unwrap();
    assert!(sibling.tabs.is_empty());
    assert_eq!(sibling.active_tab_id, None);
    let _ = new_id;
}

#[test]
fn split_before_puts_new_pane_first() {
    let mut f = fixture();
    let (after, _) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::Before,
    );
    let root = get_split(&after, &after.root_id).unwrap();
    assert_eq!(
        root.children[1],
        crate::dockkit::types::NodeId::pane(f.pane_id.clone())
    );
}

#[test]
fn split_joins_existing_split_of_same_axis() {
    let mut f = fixture();
    let (first, first_new) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let (second, _) = split_helper(
        &first,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let root = get_split(&second, &second.root_id).unwrap();
    assert_eq!(root.children.len(), 3);
    assert_eq!(root.sizes, vec![0.25, 0.25, 0.5]);
    assert_eq!(dock_pane_ids(&second).unwrap().len(), 3);
    let _ = first_new;
}

#[test]
fn split_joins_existing_split_before_reference() {
    let mut f = fixture();
    let (first, first_new) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let (second, second_new) = split_helper(
        &first,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::Before,
    );
    let root = get_split(&second, &second.root_id).unwrap();
    assert_eq!(
        root.children,
        vec![
            crate::dockkit::types::NodeId::pane(second_new.clone()),
            crate::dockkit::types::NodeId::pane(f.pane_id.clone()),
            crate::dockkit::types::NodeId::pane(first_new),
        ]
    );
    assert_eq!(root.sizes, vec![0.25, 0.25, 0.5]);
}

#[test]
fn split_nests_when_parent_runs_on_other_axis() {
    let mut f = fixture();
    let (first, first_new) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let (_, second_new) = split_helper(
        &first,
        &mut f.minter,
        &first_new,
        SplitAxis::Column,
        SplitDirection::After,
    );
    let (second, _) = split_helper(
        &first,
        &mut f.minter,
        &first_new,
        SplitAxis::Column,
        SplitDirection::After,
    );
    let _ = second_new;
    let root = get_split(&second, &second.root_id).unwrap();
    assert_eq!(root.axis, SplitAxis::Row);
    assert_eq!(root.children.len(), 2);
    let nested = get_split(&second, &root.children[1]).unwrap();
    assert_eq!(nested.axis, SplitAxis::Column);
}

#[test]
fn split_refuses_unknown_and_floating_pane() {
    let mut f = fixture();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::Split {
            pane_id: as_pane("nope"),
            axis: SplitAxis::Row,
            direction: SplitDirection::After,
            new_pane_id: as_pane("p"),
            new_split_id: as_split("s"),
        },
    ));
    assert!(text.contains("unknown node"), "{text}");
    let float_id = f.minter.next_float();
    let floated = apply_op(
        &f.state,
        &LayoutOp::Float {
            tab_id: f.guide_tab_id.clone(),
            new_pane_id: float_id.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
        },
    )
    .unwrap()
    .state;
    let text = err_text(apply_op(
        &floated,
        &LayoutOp::Split {
            pane_id: float_id,
            axis: SplitAxis::Row,
            direction: SplitDirection::After,
            new_pane_id: as_pane("p"),
            new_split_id: as_split("s"),
        },
    ));
    assert!(text.contains("docked pane"), "{text}");
}

#[test]
fn merge_collapses_two_child_split() {
    let mut f = fixture();
    let (after, new_id) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let merged = expect_round_trip(
        &after,
        &LayoutOp::Merge {
            pane_id: new_id.clone(),
        },
    );
    assert_eq!(
        merged.root_id,
        crate::dockkit::types::NodeId::pane(f.pane_id.clone())
    );
    assert_eq!(dock_pane_ids(&merged).unwrap(), vec![f.pane_id.clone()]);
    assert!(
        !merged
            .nodes
            .contains_key(&crate::dockkit::types::NodeId::pane(new_id))
    );
}

#[test]
fn merge_drops_child_of_wider_split_and_renormalizes() {
    let mut f = fixture();
    let (first, _) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let (second, second_new) = split_helper(
        &first,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let merged = expect_round_trip(
        &second,
        &LayoutOp::Merge {
            pane_id: second_new,
        },
    );
    let root = get_split(&merged, &merged.root_id).unwrap();
    assert_eq!(root.children.len(), 2);
    let sum: f64 = root.sizes.iter().sum();
    assert!((sum - 1.0).abs() < 1e-9, "sizes sum to {sum}");
}

#[test]
fn merge_refuses_non_empty_and_root_pane() {
    let mut f = fixture();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::Merge {
            pane_id: f.pane_id.clone(),
        },
    ));
    assert!(text.contains("empty pane"), "{text}");
    let (after, new_id) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let text = err_text(apply_op(
        &after,
        &LayoutOp::Merge {
            pane_id: as_pane("nope"),
        },
    ));
    assert!(text.contains("unknown node"), "{text}");
    let pane_id = f.pane_id.clone();
    let guide = f.guide_tab_id.clone();
    let emptied = apply_op(&after, &LayoutOp::CloseTab { tab_id: guide })
        .unwrap()
        .state;
    let collapsed = apply_op(
        &emptied,
        &LayoutOp::Merge {
            pane_id: pane_id.clone(),
        },
    )
    .unwrap()
    .state;
    let text = err_text(apply_op(&collapsed, &LayoutOp::Merge { pane_id: new_id }));
    assert!(text.contains("root pane"), "{text}");
}

#[test]
fn merge_reseats_focus_when_merged_pane_held_it() {
    let mut f = fixture();
    let (after, new_id) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let focused = apply_op(
        &after,
        &LayoutOp::FocusPane {
            pane_id: new_id.clone(),
        },
    )
    .unwrap()
    .state;
    assert_eq!(focused.active_pane_id, new_id);
    let merged = expect_round_trip(&focused, &LayoutOp::Merge { pane_id: new_id });
    assert_eq!(merged.active_pane_id, f.pane_id);
}

#[test]
fn open_tab_focuses_new_tab() {
    let mut f = fixture();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let after = expect_round_trip(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: tab.clone(),
            index: 0,
        },
    );
    let pane = get_pane_by_id(&after, &f.pane_id).unwrap();
    assert_eq!(pane.tabs, vec![tab.id.clone(), f.guide_tab_id.clone()]);
    assert_eq!(pane.active_tab_id, Some(tab.id.clone()));
    assert_eq!(after.active_pane_id, f.pane_id);
}

#[test]
fn open_tab_refuses_live_tab_id() {
    let f = fixture();
    let clash = crate::dockkit::types::TabRecord {
        id: f.guide_tab_id.clone(),
        kind: "guide".to_string(),
        content_id: "x".to_string(),
        title: "x".to_string(),
    };
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: clash,
            index: 0,
        },
    ));
    assert!(text.contains("already exists"), "{text}");
}

#[test]
fn close_active_tab_lands_on_previous_neighbour() {
    let mut f = fixture();
    let first = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let second = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/b.txt",
        "b.txt",
    );
    let mut current = apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: first.clone(),
            index: 1,
        },
    )
    .unwrap()
    .state;
    current = apply_op(
        &current,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: second.clone(),
            index: 2,
        },
    )
    .unwrap()
    .state;
    assert_eq!(
        get_pane_by_id(&current, &f.pane_id).unwrap().tabs,
        vec![f.guide_tab_id.clone(), first.id.clone(), second.id.clone()]
    );
    let after = expect_round_trip(
        &current,
        &LayoutOp::CloseTab {
            tab_id: second.id.clone(),
        },
    );
    let pane = get_pane_by_id(&after, &f.pane_id).unwrap();
    assert_eq!(pane.tabs, vec![f.guide_tab_id.clone(), first.id.clone()]);
    assert_eq!(pane.active_tab_id, Some(first.id.clone()));
    assert!(!after.tabs.contains_key(&second.id));
}

#[test]
fn close_inactive_tab_keeps_focus() {
    let mut f = fixture();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let opened = apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: tab.clone(),
            index: 1,
        },
    )
    .unwrap()
    .state;
    let after = expect_round_trip(
        &opened,
        &LayoutOp::CloseTab {
            tab_id: f.guide_tab_id.clone(),
        },
    );
    let pane = get_pane_by_id(&after, &f.pane_id).unwrap();
    assert_eq!(pane.tabs, vec![tab.id.clone()]);
    assert_eq!(pane.active_tab_id, Some(tab.id.clone()));
}
