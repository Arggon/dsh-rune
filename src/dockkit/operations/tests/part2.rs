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
fn close_last_tab_leaves_empty_pane_without_active() {
    let f = fixture();
    let after = expect_round_trip(
        &f.state,
        &LayoutOp::CloseTab {
            tab_id: f.guide_tab_id.clone(),
        },
    );
    let pane = get_pane_by_id(&after, &f.pane_id).unwrap();
    assert!(pane.tabs.is_empty());
    assert_eq!(pane.active_tab_id, None);
}

#[test]
fn move_tab_across_panes_focuses_destination() {
    let mut f = fixture();
    let (after, new_id) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let moved = expect_round_trip(
        &after,
        &LayoutOp::MoveTab {
            tab_id: f.guide_tab_id.clone(),
            to_pane_id: new_id.clone(),
            index: 0,
        },
    );
    assert!(get_pane_by_id(&moved, &f.pane_id).unwrap().tabs.is_empty());
    assert_eq!(
        get_pane_by_id(&moved, &new_id).unwrap().tabs,
        vec![f.guide_tab_id.clone()]
    );
    assert_eq!(moved.active_pane_id, new_id);
}

#[test]
fn move_inactive_tab_leaves_source_focus_alone() {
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
    let (after, new_id) = split_helper(
        &opened,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let moved = expect_round_trip(
        &after,
        &LayoutOp::MoveTab {
            tab_id: f.guide_tab_id.clone(),
            to_pane_id: new_id.clone(),
            index: 0,
        },
    );
    assert_eq!(
        get_pane_by_id(&moved, &f.pane_id).unwrap().tabs,
        vec![tab.id.clone()]
    );
    assert_eq!(
        get_pane_by_id(&moved, &f.pane_id).unwrap().active_tab_id,
        Some(tab.id.clone())
    );
    assert_eq!(
        get_pane_by_id(&moved, &new_id).unwrap().active_tab_id,
        Some(f.guide_tab_id.clone())
    );
}

#[test]
fn move_tab_refuses_own_pane() {
    let f = fixture();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::MoveTab {
            tab_id: f.guide_tab_id.clone(),
            to_pane_id: f.pane_id.clone(),
            index: 0,
        },
    ));
    assert!(text.contains("reorderTab"), "{text}");
}

#[test]
fn reorder_tab_inside_pane_keeps_active() {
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
        &LayoutOp::ReorderTab {
            tab_id: tab.id.clone(),
            index: 0,
        },
    );
    let pane = get_pane_by_id(&after, &f.pane_id).unwrap();
    assert_eq!(pane.tabs, vec![tab.id.clone(), f.guide_tab_id.clone()]);
    assert_eq!(pane.active_tab_id, Some(tab.id.clone()));
}

#[test]
fn focus_tab_focuses_tab_and_pane() {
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
        &LayoutOp::FocusTab {
            tab_id: f.guide_tab_id.clone(),
        },
    );
    assert_eq!(
        get_pane_by_id(&after, &f.pane_id).unwrap().active_tab_id,
        Some(f.guide_tab_id.clone())
    );
}

#[test]
fn focus_tab_raises_floating_pane() {
    let mut f = fixture();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let mut current = apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: tab.clone(),
            index: 1,
        },
    )
    .unwrap()
    .state;
    let first_float = f.minter.next_float();
    let second_float = f.minter.next_float();
    current = apply_op(
        &current,
        &LayoutOp::Float {
            tab_id: f.guide_tab_id.clone(),
            new_pane_id: first_float.clone(),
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
    current = apply_op(
        &current,
        &LayoutOp::Float {
            tab_id: tab.id.clone(),
            new_pane_id: second_float.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 10.0,
                y: 10.0,
                width: 100.0,
                height: 100.0,
            },
        },
    )
    .unwrap()
    .state;
    let after = expect_round_trip(
        &current,
        &LayoutOp::FocusTab {
            tab_id: f.guide_tab_id.clone(),
        },
    );
    assert_eq!(
        after.floats,
        vec![second_float.clone(), first_float.clone()]
    );
    assert_eq!(after.active_pane_id, first_float);
}

#[test]
fn focus_pane_raises_floating_pane() {
    let mut f = fixture();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let mut current = apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: tab.clone(),
            index: 1,
        },
    )
    .unwrap()
    .state;
    let first_float = f.minter.next_float();
    let second_float = f.minter.next_float();
    current = apply_op(
        &current,
        &LayoutOp::Float {
            tab_id: f.guide_tab_id.clone(),
            new_pane_id: first_float.clone(),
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
    current = apply_op(
        &current,
        &LayoutOp::Float {
            tab_id: tab.id.clone(),
            new_pane_id: second_float.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 10.0,
                y: 10.0,
                width: 100.0,
                height: 100.0,
            },
        },
    )
    .unwrap()
    .state;
    assert_eq!(
        current.floats,
        vec![first_float.clone(), second_float.clone()]
    );
    let after = expect_round_trip(
        &current,
        &LayoutOp::FocusPane {
            pane_id: first_float.clone(),
        },
    );
    assert_eq!(
        after.floats,
        vec![second_float.clone(), first_float.clone()]
    );
    assert_eq!(after.active_pane_id, first_float);
}

#[test]
fn resize_replaces_divider_sizes() {
    let mut f = fixture();
    let (after, _) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let split_id = get_split(&after, &after.root_id).unwrap().id.clone();
    let resized = expect_round_trip(
        &after,
        &LayoutOp::Resize {
            split_id: split_id.clone(),
            sizes: vec![0.3, 0.7],
        },
    );
    assert_eq!(
        get_split_by_id(&resized, &split_id).unwrap().sizes,
        vec![0.3, 0.7]
    );
}

#[test]
fn resize_rejects_wrong_count_and_non_positive() {
    let mut f = fixture();
    let (after, _) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let split_id = get_split(&after, &after.root_id).unwrap().id.clone();
    let text = err_text(apply_op(
        &after,
        &LayoutOp::Resize {
            split_id: split_id.clone(),
            sizes: vec![1.0],
        },
    ));
    assert!(text.contains("do not match"), "{text}");
    let text = err_text(apply_op(
        &after,
        &LayoutOp::Resize {
            split_id,
            sizes: vec![0.0, 1.0],
        },
    ));
    assert!(text.contains("above zero"), "{text}");
}

#[test]
fn float_takes_tab_onto_top_of_z_order() {
    let mut f = fixture();
    let float_id = f.minter.next_float();
    let rect = crate::dockkit::types::FloatRect {
        x: 40.0,
        y: 50.0,
        width: 300.0,
        height: 200.0,
    };
    let after = expect_round_trip(
        &f.state,
        &LayoutOp::Float {
            tab_id: f.guide_tab_id.clone(),
            new_pane_id: float_id.clone(),
            rect,
        },
    );
    assert!(get_pane_by_id(&after, &f.pane_id).unwrap().tabs.is_empty());
    assert_eq!(after.floats, vec![float_id.clone()]);
    assert_eq!(after.active_pane_id, float_id);
    let pane = get_pane_by_id(&after, &float_id).unwrap();
    assert!(pane.host.is_float());
    assert_eq!(pane.tabs, vec![f.guide_tab_id.clone()]);
    assert_eq!(pane.rect, Some(rect));
    assert!(
        crate::dockkit::tree::find_parent(&after, &crate::dockkit::types::NodeId::pane(float_id))
            .is_none()
    );
}

#[test]
fn unfloat_returns_tab_and_drops_floating_pane() {
    let mut f = fixture();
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
    let docked = expect_round_trip(
        &floated,
        &LayoutOp::Unfloat {
            pane_id: float_id.clone(),
            to_pane_id: f.pane_id.clone(),
            index: 0,
        },
    );
    assert!(docked.floats.is_empty());
    assert!(
        !docked
            .nodes
            .contains_key(&crate::dockkit::types::NodeId::pane(float_id))
    );
    assert_eq!(
        get_pane_by_id(&docked, &f.pane_id).unwrap().tabs,
        vec![f.guide_tab_id.clone()]
    );
    assert_eq!(docked.active_pane_id, f.pane_id);
}
#[test]
fn close_floating_tab_destroys_floating_pane() {
    let mut f = fixture();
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
    let closed = expect_round_trip(
        &floated,
        &LayoutOp::CloseTab {
            tab_id: f.guide_tab_id.clone(),
        },
    );
    assert!(closed.floats.is_empty());
    assert!(
        !closed
            .nodes
            .contains_key(&crate::dockkit::types::NodeId::pane(float_id.clone()))
    );
    assert!(!closed.tabs.contains_key(&f.guide_tab_id));
    assert_eq!(closed.active_pane_id, f.pane_id);
}

#[test]
fn move_and_resize_float_focus_and_raise() {
    let mut f = fixture();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let float_id = f.minter.next_float();
    let top_id = f.minter.next_float();
    let mut current = apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: tab.clone(),
            index: 1,
        },
    )
    .unwrap()
    .state;
    current = apply_op(
        &current,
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
    current = apply_op(
        &current,
        &LayoutOp::Float {
            tab_id: tab.id.clone(),
            new_pane_id: top_id.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 10.0,
                y: 10.0,
                width: 100.0,
                height: 100.0,
            },
        },
    )
    .unwrap()
    .state;
    current = apply_op(
        &current,
        &LayoutOp::FocusPane {
            pane_id: f.pane_id.clone(),
        },
    )
    .unwrap()
    .state;
    assert_eq!(current.floats, vec![float_id.clone(), top_id.clone()]);

    let moved = expect_round_trip(
        &current,
        &LayoutOp::MoveFloat {
            pane_id: float_id.clone(),
            x: 25.0,
            y: 35.0,
        },
    );
    assert_eq!(
        get_pane_by_id(&moved, &float_id).unwrap().rect,
        Some(crate::dockkit::types::FloatRect {
            x: 25.0,
            y: 35.0,
            width: 100.0,
            height: 100.0
        })
    );
    assert_eq!(moved.floats, vec![top_id.clone(), float_id.clone()]);
    assert_eq!(moved.active_pane_id, float_id);

    let lowered = apply_op(
        &moved,
        &LayoutOp::FocusPane {
            pane_id: top_id.clone(),
        },
    )
    .unwrap()
    .state;
    let resized = expect_round_trip(
        &lowered,
        &LayoutOp::ResizeFloat {
            pane_id: float_id.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 25.0,
                y: 35.0,
                width: 420.0,
                height: 260.0,
            },
        },
    );
    assert_eq!(
        get_pane_by_id(&resized, &float_id).unwrap().rect,
        Some(crate::dockkit::types::FloatRect {
            x: 25.0,
            y: 35.0,
            width: 420.0,
            height: 260.0
        })
    );
    assert_eq!(resized.floats, vec![top_id.clone(), float_id.clone()]);
    assert_eq!(resized.active_pane_id, float_id);
    let text = err_text(apply_op(
        &moved,
        &LayoutOp::ResizeFloat {
            pane_id: float_id.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 10.0,
            },
        },
    ));
    assert!(text.contains("above zero"), "{text}");
}

#[test]
fn float_refuses_already_floating_tab() {
    let mut f = fixture();
    let float_id = f.minter.next_float();
    let floated = apply_op(
        &f.state,
        &LayoutOp::Float {
            tab_id: f.guide_tab_id.clone(),
            new_pane_id: float_id,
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
    let next_float = f.minter.next_float();
    let text = err_text(apply_op(
        &floated,
        &LayoutOp::Float {
            tab_id: f.guide_tab_id.clone(),
            new_pane_id: next_float,
            rect: crate::dockkit::types::FloatRect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
        },
    ));
    assert!(text.contains("docked tab"), "{text}");
}
