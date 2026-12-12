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
fn presentation_flags_round_trip() {
    let f = fixture();
    let after = expect_round_trip(&f.state, &LayoutOp::SetExpanded { expanded: true });
    assert!(after.expanded);
    assert_eq!(f.state.mode, DockMode::Push);
    let after = expect_round_trip(
        &f.state,
        &LayoutOp::SetMode {
            mode: DockMode::Fullscreen,
        },
    );
    assert_eq!(after.mode, DockMode::Fullscreen);
    assert_eq!(after.expanded, f.state.expanded);
    let mut minter = crate::dockkit::initial::IdMinter::default();
    let seeded = crate::dockkit::initial::create_initial_state(
        &mut minter,
        Some(seed_tab),
        DockMode::Fullscreen,
    );
    assert_eq!(seeded.mode, DockMode::Fullscreen);
}

#[test]
fn tree_readers_refuse_dangling_and_wrong_kind() {
    let f = fixture();
    let after_state = f.state.clone();
    assert!(
        crate::dockkit::tree::get_node(
            &after_state,
            &crate::dockkit::types::NodeId::pane(as_pane("nope"))
        )
        .unwrap_err()
        .to_string()
        .contains("unknown node nope")
    );
    assert!(get_pane(&after_state, &after_state.root_id).is_ok());
    // get_pane on a split root refuses
    let mut g = fixture();
    let (split_state, _) = split_helper(
        &f.state,
        &mut g.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    assert!(
        get_pane(&split_state, &split_state.root_id)
            .unwrap_err()
            .to_string()
            .contains("is not a pane")
    );
    assert!(
        get_split(
            &split_state,
            &crate::dockkit::types::NodeId::pane(f.pane_id.clone())
        )
        .unwrap_err()
        .to_string()
        .contains("is not a split")
    );
    assert!(
        get_tab(&split_state, &as_tab("nope"))
            .unwrap_err()
            .to_string()
            .contains("unknown tab nope")
    );
    assert!(
        crate::dockkit::tree::find_tab_pane(&split_state, &as_tab("nope"))
            .unwrap_err()
            .to_string()
            .contains("has no pane")
    );
    assert!(
        crate::dockkit::tree::replace_in_parent(
            &split_state,
            &crate::dockkit::types::NodeId::pane(as_pane("nope")),
            &crate::dockkit::types::NodeId::pane(f.pane_id.clone())
        )
        .unwrap_err()
        .to_string()
        .contains("neither rooted nor parented")
    );
}

#[test]
fn tree_readers_read_floating_facts_and_refuse_docked() {
    let mut f = fixture();
    let float_id = f.minter.next_float();
    let state = apply_op(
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
    let pane = get_pane_by_id(&state, &float_id).unwrap();
    assert_eq!(
        float_rect(&pane).unwrap(),
        crate::dockkit::types::FloatRect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0
        }
    );
    assert_eq!(float_index(&state, &float_id).unwrap(), 0);
    assert_eq!(only_tab_id(&pane).unwrap(), f.guide_tab_id);
    let docked = get_pane_by_id(&state, &f.pane_id).unwrap();
    assert!(
        float_rect(&docked)
            .unwrap_err()
            .to_string()
            .contains("is not floating")
    );
    assert!(
        float_index(&state, &f.pane_id)
            .unwrap_err()
            .to_string()
            .contains("not in the z order")
    );
    assert!(
        only_tab_id(&docked)
            .unwrap_err()
            .to_string()
            .contains("exactly one tab")
    );
    let mut two = pane.clone();
    two.tabs.push(as_tab("other"));
    assert!(
        only_tab_id(&two)
            .unwrap_err()
            .to_string()
            .contains("exactly one tab")
    );
}

#[test]
fn first_and_top_right_dock_panes() {
    let mut f = fixture();
    assert_eq!(first_dock_pane_id(&f.state).unwrap(), f.pane_id);
    assert_eq!(top_right_pane_id(&f.state).unwrap(), f.pane_id);
    let (right, right_new) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let (below, _) = split_helper(
        &right,
        &mut f.minter,
        &right_new,
        SplitAxis::Column,
        SplitDirection::After,
    );
    assert_eq!(first_dock_pane_id(&below).unwrap(), f.pane_id);
    assert_eq!(top_right_pane_id(&below).unwrap(), right_new);
    let (above, above_new) = split_helper(
        &below,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Column,
        SplitDirection::Before,
    );
    assert_eq!(first_dock_pane_id(&above).unwrap(), above_new);
}

#[test]
fn normalize_sizes_exact_and_scaling() {
    let mut f = fixture();
    let _ = &mut f;
    assert_eq!(normalize_sizes(&[0.25, 0.75]).unwrap(), vec![0.25, 0.75]);
    assert_eq!(normalize_sizes(&[1.0, 3.0]).unwrap(), vec![0.25, 0.75]);
    assert!(
        normalize_sizes(&[0.0, 0.0])
            .unwrap_err()
            .to_string()
            .contains("sum above zero")
    );
    assert_eq!(
        neighbour_tab_id(&[as_tab("a"), as_tab("b"), as_tab("c")], 2),
        Some(as_tab("b"))
    );
    assert_eq!(neighbour_tab_id(&[as_tab("a")], 0), None);
}

#[test]
fn ops_refuse_floating_targets() {
    let (f, _second, float_id, _float_tab) = mixed();
    let tab = file_tab(
        f.minter.clone().next_tab(),
        "dsh-resource://file/session/s/b.txt",
        "b.txt",
    );
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::OpenTab {
            pane_id: float_id.clone(),
            tab: tab.clone(),
            index: 0,
        },
    ));
    assert!(text.contains("docked pane"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::InsertTab {
            pane_id: float_id.clone(),
            tab,
            index: 0,
        },
    ));
    assert!(text.contains("docked pane"), "{text}");
}

#[test]
fn ops_refuse_move_across_floating() {
    let (f, _second, float_id, float_tab) = mixed();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::MoveTab {
            tab_id: float_tab,
            to_pane_id: f.pane_id.clone(),
            index: 0,
        },
    ));
    assert!(text.contains("use unfloat"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::MoveTab {
            tab_id: f.guide_tab_id.clone(),
            to_pane_id: float_id.clone(),
            index: 0,
        },
    ));
    assert!(text.contains("target must be docked"), "{text}");
}

#[test]
fn ops_refuse_unfloat_like_ops_on_docked() {
    let (mut f, _second, float_id, _float_tab) = mixed();
    let other = f.minter.next_float();
    let guide = f.guide_tab_id.clone();
    let pane_id = f.pane_id.clone();
    let two = apply_op(
        &f.state,
        &LayoutOp::Float {
            tab_id: guide,
            new_pane_id: other.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 5.0,
                y: 5.0,
                width: 100.0,
                height: 100.0,
            },
        },
    )
    .unwrap()
    .state;
    let text = err_text(apply_op(
        &two,
        &LayoutOp::Unfloat {
            pane_id: float_id.clone(),
            to_pane_id: other.clone(),
            index: 0,
        },
    ));
    assert!(text.contains("target must be docked"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::Unfloat {
            pane_id: pane_id.clone(),
            to_pane_id: pane_id.clone(),
            index: 0,
        },
    ));
    assert!(text.contains("is not floating"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::MoveFloat {
            pane_id: pane_id.clone(),
            x: 1.0,
            y: 1.0,
        },
    ));
    assert!(text.contains("is not floating"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::ResizeFloat {
            pane_id: pane_id.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
        },
    ));
    assert!(text.contains("is not floating"), "{text}");
    let _ = &mut f;
}

#[test]
fn ops_refuse_duplicate_node_creation() {
    let (mut f, second, _float_id, _float_tab) = mixed();
    let split_id = f.minter.next_split();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::Split {
            pane_id: f.pane_id.clone(),
            axis: SplitAxis::Column,
            direction: SplitDirection::After,
            new_pane_id: second.clone(),
            new_split_id: split_id,
        },
    ));
    assert!(text.contains("already exists"), "{text}");
    // newSplitId colliding with the root split id
    let root_split = get_split(&f.state, &f.state.root_id).unwrap();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::Split {
            pane_id: f.pane_id.clone(),
            axis: SplitAxis::Column,
            direction: SplitDirection::After,
            new_pane_id: f.minter.next_pane(),
            new_split_id: root_split.id.clone(),
        },
    ));
    assert!(text.contains("already exists"), "{text}");
}

#[test]
fn insert_pane_refuses_mismatches() {
    let (mut f, second, _float_id, _float_tab) = mixed();
    let pane = get_pane_by_id(&f.state, &second).unwrap();
    let stray = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/c.txt",
        "c.txt",
    );
    let mut fresh = pane.clone();
    fresh.id = f.minter.next_pane();
    let parent = get_split(&f.state, &f.state.root_id).unwrap();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::InsertPane {
            pane: pane.clone(),
            tabs: vec![],
            attach: crate::dockkit::types::PaneAttachment::Child {
                parent_id: parent.id.clone(),
                index: 1,
                sizes: parent.sizes.clone(),
            },
        },
    ));
    assert!(text.contains("already exists"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::InsertPane {
            pane: fresh.clone(),
            tabs: vec![stray.clone()],
            attach: crate::dockkit::types::PaneAttachment::Child {
                parent_id: parent.id.clone(),
                index: 1,
                sizes: parent.sizes.clone(),
            },
        },
    ));
    assert!(text.contains("do not match the pane"), "{text}");
    let textsizes = err_text(apply_op(
        &f.state,
        &LayoutOp::InsertPane {
            pane: fresh.clone(),
            tabs: vec![],
            attach: crate::dockkit::types::PaneAttachment::Child {
                parent_id: parent.id.clone(),
                index: 1,
                sizes: parent.sizes.clone(),
            },
        },
    ));
    assert!(
        textsizes.contains("sizes do not match the split"),
        "{textsizes}"
    );
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::InsertPane {
            pane: fresh.clone(),
            tabs: vec![],
            attach: crate::dockkit::types::PaneAttachment::Wrap {
                target_id: crate::dockkit::types::NodeId::pane(f.pane_id.clone()),
                split: parent.clone(),
            },
        },
    ));
    assert!(text.contains("does not list the pane"), "{text}");
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::InsertPane {
            pane: fresh,
            tabs: vec![],
            attach: crate::dockkit::types::PaneAttachment::Float { index: 0 },
        },
    ));
    assert!(text.contains("requires a floating pane"), "{text}");
}

#[test]
fn restore_focus_refuses_bad_facts() {
    let (f, _second, _float_id, _float_tab) = mixed();
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::RestoreFocus {
            active_pane_id: f.pane_id.clone(),
            floats: vec![f.pane_id.clone()],
            pane_active_tabs: std::collections::BTreeMap::new(),
        },
    ));
    assert!(text.contains("as floating"), "{text}");
    let mut map = std::collections::BTreeMap::new();
    map.insert(as_pane("nope"), None);
    let text = err_text(apply_op(
        &f.state,
        &LayoutOp::RestoreFocus {
            active_pane_id: f.pane_id.clone(),
            floats: vec![],
            pane_active_tabs: map,
        },
    ));
    assert!(text.contains("unknown node"), "{text}");
}

#[test]
fn insert_pane_refuses_docked_pane_with_records() {
    let mut f = fixture();
    let (after, _) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    let parent = get_split(&after, &after.root_id).unwrap();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let pane = crate::dockkit::types::PaneNode {
        kind: crate::dockkit::types::PaneKindTag::Pane,
        id: f.minter.next_pane(),
        host: PaneHost::Dock,
        tabs: vec![tab.id.clone()],
        active_tab_id: Some(tab.id.clone()),
        rect: None,
    };
    let text = err_text(apply_op(
        &after,
        &LayoutOp::InsertPane {
            pane,
            tabs: vec![tab],
            attach: crate::dockkit::types::PaneAttachment::Child {
                parent_id: parent.id.clone(),
                index: 2,
                sizes: vec![0.25, 0.25, 0.5],
            },
        },
    ));
    assert!(text.contains("returns a docked pane empty"), "{text}");
}

#[test]
fn insert_then_merge_empty_floating_pane() {
    let mut f = fixture();
    let pane = crate::dockkit::types::PaneNode {
        kind: crate::dockkit::types::PaneKindTag::Pane,
        id: f.minter.next_float(),
        host: PaneHost::Float,
        tabs: vec![],
        active_tab_id: None,
        rect: Some(crate::dockkit::types::FloatRect {
            x: 1.0,
            y: 2.0,
            width: 50.0,
            height: 40.0,
        }),
    };
    let pane_id = pane.id.clone();
    let inserted = expect_round_trip(
        &f.state,
        &LayoutOp::InsertPane {
            pane: pane.clone(),
            tabs: vec![],
            attach: crate::dockkit::types::PaneAttachment::Float { index: 0 },
        },
    );
    assert_eq!(inserted.floats, vec![pane_id.clone()]);
    let merged = expect_round_trip(
        &inserted,
        &LayoutOp::Merge {
            pane_id: pane_id.clone(),
        },
    );
    assert!(merged.floats.is_empty());
    assert!(
        !merged
            .nodes
            .contains_key(&crate::dockkit::types::NodeId::pane(pane_id))
    );
}

#[test]
fn insert_tab_round_trips() {
    let mut f = fixture();
    let tab = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let after = expect_round_trip(
        &f.state,
        &LayoutOp::InsertTab {
            pane_id: f.pane_id.clone(),
            tab: tab.clone(),
            index: 1,
        },
    );
    let pane = get_pane_by_id(&after, &f.pane_id).unwrap();
    assert_eq!(pane.tabs, vec![f.guide_tab_id.clone(), tab.id.clone()]);
    // insertTab keeps existing active tab (guide) rather than stealing focus
    assert_eq!(pane.active_tab_id, Some(f.guide_tab_id.clone()));
}

#[test]
fn restore_focus_round_trip_direct() {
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
    let mut map = std::collections::BTreeMap::new();
    map.insert(f.pane_id.clone(), Some(f.guide_tab_id.clone()));
    let op = LayoutOp::RestoreFocus {
        active_pane_id: f.pane_id.clone(),
        floats: vec![],
        pane_active_tabs: map,
    };
    let after = expect_round_trip(&opened, &op);
    assert_eq!(
        get_pane_by_id(&after, &f.pane_id).unwrap().active_tab_id,
        Some(f.guide_tab_id.clone())
    );
}

#[test]
fn replay_rebuilds_same_tree() {
    let mut f = fixture();
    let preview = file_tab(
        f.minter.next_tab(),
        "dsh-resource://file/session/s/a.txt",
        "a.txt",
    );
    let second_pane_id = f.minter.next_pane();
    let float_id = f.minter.next_float();
    let split_id = f.minter.next_split();
    let ops: Vec<LayoutOp> = vec![
        LayoutOp::SetExpanded { expanded: true },
        LayoutOp::OpenTab {
            pane_id: f.pane_id.clone(),
            tab: preview.clone(),
            index: 1,
        },
        LayoutOp::Split {
            pane_id: f.pane_id.clone(),
            axis: SplitAxis::Row,
            direction: SplitDirection::After,
            new_pane_id: second_pane_id.clone(),
            new_split_id: split_id,
        },
        LayoutOp::MoveTab {
            tab_id: preview.id.clone(),
            to_pane_id: second_pane_id.clone(),
            index: 0,
        },
        LayoutOp::FocusTab {
            tab_id: f.guide_tab_id.clone(),
        },
        LayoutOp::Float {
            tab_id: preview.id.clone(),
            new_pane_id: float_id.clone(),
            rect: crate::dockkit::types::FloatRect {
                x: 10.0,
                y: 20.0,
                width: 200.0,
                height: 150.0,
            },
        },
        LayoutOp::MoveFloat {
            pane_id: float_id.clone(),
            x: 60.0,
            y: 70.0,
        },
    ];
    let direct = replay(&f.state, &ops).unwrap();
    let again = replay(&f.state, &ops).unwrap();
    assert_eq!(direct, again);
    assert_eq!(
        crate::dockkit::tree::find_tab_pane(&direct, &preview.id)
            .unwrap()
            .id,
        float_id
    );
}
