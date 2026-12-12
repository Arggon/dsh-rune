use super::*;
use crate::dockkit::operations::apply_op;
use crate::dockkit::planner::{
    OpenContentInput, active_dock_pane_id, find_content_tab, find_pane_content_tab,
};
use crate::dockkit::test_fixtures::{file_tab, seed_tab, seeded_state};
use crate::dockkit::tree::{dock_pane_ids, get_pane, get_pane_by_id};
use crate::dockkit::types::{DockZone, LayoutOp, PaneId, TabId};

fn apply_all(state: &LayoutState, ops: &[LayoutOp]) -> LayoutState {
    let mut current = state.clone();
    for op in ops {
        current = apply_op(&current, op).unwrap().state;
    }
    current
}

fn op_types(ops: &[LayoutOp]) -> Vec<&'static str> {
    ops.iter().map(|op| op.type_name()).collect()
}

#[test]
fn planner_is_deterministic_and_leaves_state_untouched() {
    let (state1, mut mint1) = seeded_state();
    let before = format!("{:?}", state1);
    let plan1 = plan_split_pane(&state1, &mut mint1, None, Some(seed_tab)).unwrap();
    let (state2, mut mint2) = seeded_state();
    let plan2 = plan_split_pane(&state2, &mut mint2, None, Some(seed_tab)).unwrap();
    assert_eq!(plan1, plan2);
    assert!(!plan1.is_empty());
    assert_eq!(format!("{:?}", state1), before);
    // Other planners also leave input alone.
    let _ = plan_set_expanded(&state1, true);
    let _ = plan_open_content(
        &state1,
        &mut mint1,
        &OpenContentInput::new("x", "x", "file"),
    )
    .unwrap();
    let first = state1.tabs.keys().next().unwrap().clone();
    let _ = plan_float_tab(&state1, &mut mint1, &first, None).unwrap();
    assert_eq!(format!("{:?}", state1), before);
}

#[test]
fn planner_plans_nothing_for_noop_intents() {
    let (state, mut mint) = seeded_state();
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let tab_id = get_pane_by_id(&state, &pane_id).unwrap().tabs[0].clone();
    assert!(plan_set_expanded(&state, false).is_empty());
    assert!(plan_set_mode(&state, crate::dockkit::types::DockMode::Push).is_empty());
    assert_eq!(
        plan_set_mode(&state, crate::dockkit::types::DockMode::Fullscreen),
        vec![LayoutOp::SetMode {
            mode: crate::dockkit::types::DockMode::Fullscreen
        }]
    );
    assert!(
        plan_place_tab(&state, &tab_id, &pane_id, 0)
            .unwrap()
            .is_empty()
    );
    assert!(
        plan_drop_tab(&state, &mut mint, &tab_id, &pane_id, DockZone::Center, None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn planner_respects_pane_budget() {
    let (mut state, mut mint) = seeded_state();
    for _ in 0..3 {
        let ops = plan_split_pane(
            &state,
            &mut mint,
            Some(state.active_pane_id.clone()),
            Some(seed_tab),
        )
        .unwrap();
        state = apply_all(&state, &ops);
    }
    assert!(
        plan_split_pane(
            &state,
            &mut mint,
            Some(state.active_pane_id.clone()),
            Some(seed_tab)
        )
        .unwrap()
        .is_empty()
    );
    let first_pane = dock_pane_ids(&state).unwrap()[0].clone();
    let tab = get_pane_by_id(&state, &first_pane).unwrap().tabs[0].clone();
    assert!(
        plan_drop_tab(&state, &mut mint, &tab, &first_pane, DockZone::Right, None)
            .unwrap()
            .is_empty()
    );
}

fn three_tabs() -> (
    LayoutState,
    PaneId,
    [TabId; 3],
    crate::dockkit::initial::IdMinter,
) {
    let (state, mut mint) = seeded_state();
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let b = plan_open_content(
        &state,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/b.txt", "b", "file"),
    )
    .unwrap();
    let with_b = apply_all(&state, &b.ops);
    let c = plan_open_content(
        &with_b,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/c.txt", "c", "file"),
    )
    .unwrap();
    let with_c = apply_all(&with_b, &c.ops);
    let a = get_pane_by_id(&with_c, &pane_id).unwrap().tabs[0].clone();
    (with_c, pane_id, [a, b.tab_id, c.tab_id], mint)
}

#[test]
fn place_tab_reads_caret_slot_with_chip_included() {
    let (state, pane_id, [a, b, c], _mint) = three_tabs();
    let after = |tab_id: &TabId, index: usize| -> Vec<TabId> {
        let ops = plan_place_tab(&state, tab_id, &pane_id, index).unwrap();
        get_pane_by_id(&apply_all(&state, &ops), &pane_id)
            .unwrap()
            .tabs
    };
    assert_eq!(after(&a, 2), vec![b.clone(), a.clone(), c.clone()]);
    assert_eq!(after(&a, 3), vec![b.clone(), c.clone(), a.clone()]);
    assert_eq!(after(&c, 0), vec![c.clone(), a.clone(), b.clone()]);
    assert_eq!(after(&c, 1), vec![a.clone(), c.clone(), b.clone()]);
}

#[test]
fn place_tab_plans_nothing_beside_dragged_chip() {
    let (state, pane_id, [a, b, c], _mint) = three_tabs();
    assert!(plan_place_tab(&state, &a, &pane_id, 0).unwrap().is_empty());
    assert!(plan_place_tab(&state, &a, &pane_id, 1).unwrap().is_empty());
    assert!(plan_place_tab(&state, &b, &pane_id, 1).unwrap().is_empty());
    assert!(plan_place_tab(&state, &b, &pane_id, 2).unwrap().is_empty());
    assert!(plan_place_tab(&state, &c, &pane_id, 2).unwrap().is_empty());
    assert!(plan_place_tab(&state, &c, &pane_id, 3).unwrap().is_empty());
}

#[test]
fn drop_tab_own_pane_edges_plan_nothing_without_factory() {
    let (state, mut mint) = seeded_state();
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let tab_id = get_pane_by_id(&state, &pane_id).unwrap().tabs[0].clone();
    for zone in [
        DockZone::Left,
        DockZone::Right,
        DockZone::Top,
        DockZone::Bottom,
    ] {
        assert!(
            plan_drop_tab(&state, &mut mint, &tab_id, &pane_id, zone, None)
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn drop_tab_own_edge_splits_with_backfill() {
    let (state, mut mint) = seeded_state();
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let tab_id = get_pane_by_id(&state, &pane_id).unwrap().tabs[0].clone();
    let ops = plan_drop_tab(
        &state,
        &mut mint,
        &tab_id,
        &pane_id,
        DockZone::Right,
        Some(seed_tab),
    )
    .unwrap();
    assert_eq!(op_types(&ops), vec!["split", "openTab", "moveTab"]);
    let split = apply_all(&state, &ops);
    let ids = dock_pane_ids(&split).unwrap();
    assert_eq!(ids.len(), 2);
    let (home, destination) = (&ids[0], &ids[1]);
    assert_eq!(get_pane_by_id(&split, home).unwrap().tabs.len(), 1);
    assert_ne!(get_pane_by_id(&split, home).unwrap().tabs[0], tab_id);
    assert_eq!(
        get_pane_by_id(&split, destination).unwrap().tabs,
        vec![tab_id]
    );
    assert_eq!(split.active_pane_id, *destination);
}

#[test]
fn drop_tab_splits_without_backfill_when_pane_keeps_tab() {
    let (state, mut mint) = seeded_state();
    let opened = plan_open_content(
        &state,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file"),
    )
    .unwrap();
    let two = apply_all(&state, &opened.ops);
    let target = get_pane(&two, &two.root_id).unwrap().id;
    assert_eq!(
        op_types(
            &plan_drop_tab(
                &two,
                &mut mint,
                &opened.tab_id,
                &target,
                DockZone::Right,
                None
            )
            .unwrap()
        ),
        vec!["split", "moveTab"]
    );
    let ops = plan_drop_tab(
        &two,
        &mut mint,
        &opened.tab_id,
        &target,
        DockZone::Right,
        Some(seed_tab),
    )
    .unwrap();
    assert_eq!(op_types(&ops), vec!["split", "moveTab"]);
    let split = apply_all(&two, &ops);
    assert_eq!(dock_pane_ids(&split).unwrap().len(), 2);
    assert_eq!(get_pane(&split, &two.root_id).unwrap().tabs.len(), 1);
}

fn with_float() -> (
    LayoutState,
    crate::dockkit::initial::IdMinter,
    PaneId,
    TabId,
) {
    let (state, mut mint) = seeded_state();
    let opened = plan_open_content(
        &state,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file"),
    )
    .unwrap();
    let docked = apply_all(&state, &opened.ops);
    let (ops, pane_id) = plan_float_tab(&docked, &mut mint, &opened.tab_id, None).unwrap();
    (apply_all(&docked, &ops), mint, pane_id, opened.tab_id)
}

#[test]
fn planner_plans_nothing_into_floating_pane() {
    let (state, mut mint, float_id, _tab) = with_float();
    assert!(
        plan_split_pane(&state, &mut mint, Some(float_id.clone()), Some(seed_tab))
            .unwrap()
            .is_empty()
    );
    assert!(
        plan_add_tab(&state, &mut mint, &float_id, Some(seed_tab))
            .unwrap()
            .is_empty()
    );
    let seeded = get_pane(&state, &state.root_id).unwrap().tabs[0].clone();
    assert!(
        plan_drop_tab(
            &state,
            &mut mint,
            &seeded,
            &float_id,
            DockZone::Center,
            None
        )
        .unwrap()
        .is_empty()
    );
}

#[test]
fn duplicate_floating_tab_copies_into_active_docked_pane() {
    let (state, mut mint, _float_id, tab_id) = with_float();
    let root_pane_id = state.root_id.as_pane_id();
    assert_ne!(state.active_pane_id, root_pane_id);
    assert_eq!(
        active_dock_pane_id(&state).unwrap(),
        state.root_id.as_pane_id()
    );
    let copy = plan_duplicate_tab(&state, &mut mint, &tab_id).unwrap();
    assert_eq!(copy.ops.len(), 1);
    match &copy.ops[0] {
        LayoutOp::OpenTab { pane_id, index, .. } => {
            assert_eq!(*pane_id, state.root_id.as_pane_id());
            assert_eq!(*index, 1);
        }
        other => panic!("expected openTab, got {:?}", other.type_name()),
    }
    let after = apply_all(&state, &copy.ops);
    let root_pane = get_pane(&after, &after.root_id).unwrap();
    assert_eq!(root_pane.tabs.last(), Some(&copy.tab_id));
}

#[test]
fn open_content_identity_and_reveal() {
    let (state, mut mint) = seeded_state();
    let first = plan_open_content(
        &state,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file"),
    )
    .unwrap();
    let opened = apply_all(&state, &first.ops);
    assert_eq!(
        find_content_tab(&opened, "dsh-resource://file/session/s/a.txt", None).unwrap(),
        Some(first.tab_id.clone())
    );
    assert_eq!(
        find_content_tab(&opened, "dsh-resource://file/session/s/a.txt", Some("file")).unwrap(),
        Some(first.tab_id.clone())
    );
    assert_eq!(
        find_content_tab(&opened, "dsh-resource://file/session/s/a.txt", Some("hex")).unwrap(),
        None
    );
    let pane = dock_pane_ids(&opened).unwrap()[0].clone();
    assert_eq!(
        find_pane_content_tab(&opened, &pane, "dsh-resource://file/session/s/a.txt", None).unwrap(),
        Some(first.tab_id.clone())
    );
    assert_eq!(
        find_pane_content_tab(
            &opened,
            &pane,
            "dsh-resource://file/session/s/a.txt",
            Some("hex")
        )
        .unwrap(),
        None
    );
    assert_eq!(
        find_pane_content_tab(
            &opened,
            &pane,
            "dsh-resource://file/session/s/nowhere.txt",
            None
        )
        .unwrap(),
        None
    );
    let again = plan_open_content(
        &opened,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file"),
    )
    .unwrap();
    assert_eq!(op_types(&again.ops), vec!["focusTab"]);
    let other = plan_open_content(
        &opened,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "hex"),
    )
    .unwrap();
    assert_eq!(op_types(&other.ops), vec!["openTab"]);
    // revealIfOpened=false opens a second tab
    let mut input = OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file");
    input.reveal_if_opened = false;
    let copy = plan_open_content(&opened, &mut mint, &input).unwrap();
    assert_eq!(op_types(&copy.ops), vec!["openTab"]);
    let both = apply_all(&opened, &copy.ops);
    assert_eq!(
        both.tabs
            .values()
            .filter(|tab| tab.content_id == "dsh-resource://file/session/s/a.txt")
            .count(),
        2
    );
}

#[test]
fn open_content_explicit_slot() {
    let (state, mut mint) = seeded_state();
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let mut input = OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file");
    input.pane_id = Some(pane_id.clone());
    input.index = Some(0);
    let planned = plan_open_content(&state, &mut mint, &input).unwrap();
    match &planned.ops[0] {
        LayoutOp::OpenTab {
            pane_id: p, index, ..
        } => {
            assert_eq!(*p, pane_id);
            assert_eq!(*index, 0);
        }
        other => panic!("expected openTab, got {:?}", other.type_name()),
    }
    assert_eq!(
        get_pane_by_id(&apply_all(&state, &planned.ops), &pane_id)
            .unwrap()
            .tabs[0],
        planned.tab_id
    );
}

#[test]
fn add_tab_seats_at_end_and_needs_factory() {
    let (state, mut mint) = seeded_state();
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let ops = plan_add_tab(&state, &mut mint, &pane_id, Some(seed_tab)).unwrap();
    assert_eq!(op_types(&ops), vec!["openTab"]);
    match &ops[0] {
        LayoutOp::OpenTab {
            pane_id: p, index, ..
        } => {
            assert_eq!(*p, pane_id);
            assert_eq!(*index, get_pane_by_id(&state, &pane_id).unwrap().tabs.len());
        }
        other => panic!("expected openTab, got {:?}", other.type_name()),
    }
    assert!(
        plan_add_tab(&state, &mut mint, &pane_id, None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn planned_intents_survive_replay() {
    let (state, mut mint) = seeded_state();
    let mut ops: Vec<LayoutOp> = Vec::new();
    let mut current = state.clone();
    let push = |planned: &[LayoutOp], current: &mut LayoutState, ops: &mut Vec<LayoutOp>| {
        ops.extend(planned.iter().cloned());
        *current = apply_all(current, planned);
    };
    push(&plan_set_expanded(&current, true), &mut current, &mut ops);
    push(
        &plan_split_pane(&current, &mut mint, None, Some(seed_tab)).unwrap(),
        &mut current,
        &mut ops,
    );
    let opened = plan_open_content(
        &current,
        &mut mint,
        &OpenContentInput::new("dsh-resource://file/session/s/a.txt", "a.txt", "file"),
    )
    .unwrap();
    push(&opened.ops, &mut current, &mut ops);
    let root_split = crate::dockkit::tree::get_split(&current, &current.root_id).unwrap();
    let second = root_split.children[1].as_pane_id();
    push(
        &plan_place_tab(&current, &opened.tab_id, &second, 0).unwrap(),
        &mut current,
        &mut ops,
    );
    let (float_ops, float_pane) =
        plan_float_tab(&current, &mut mint, &opened.tab_id, None).unwrap();
    push(&float_ops, &mut current, &mut ops);
    push(
        &plan_unfloat_pane(&current, &float_pane, None).unwrap(),
        &mut current,
        &mut ops,
    );
    assert_eq!(
        crate::dockkit::operations::replay(&state, &ops).unwrap(),
        current
    );
    assert_eq!(
        file_tab(
            crate::dockkit::types::TabId("t".into()),
            "dsh-resource://file/session/s/a.txt",
            "a.txt"
        )
        .kind,
        "file"
    );
}
