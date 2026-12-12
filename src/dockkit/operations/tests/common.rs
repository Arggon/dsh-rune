//! Mirrored TS spec imports; several names are exercised only by
//! sibling modules in this test suite.
#![allow(unused_imports)]

use crate::dockkit::operations::apply_op;
use crate::dockkit::test_fixtures::{as_pane, as_split, as_tab, file_tab, seed_tab};
use crate::dockkit::tree::LayoutResult;
use crate::dockkit::tree::{
    dock_pane_ids, first_dock_pane_id, float_index, float_rect, get_pane, get_pane_by_id,
    get_split, get_split_by_id, get_tab, neighbour_tab_id, normalize_sizes, only_tab_id,
    top_right_pane_id,
};
use crate::dockkit::types::{
    ApplyResult, DockMode, LayoutOp, LayoutState, PaneHost, PaneId, SplitAxis, SplitDirection,
    TabId,
};

pub(crate) struct Fixture {
    pub(crate) state: LayoutState,
    pub(crate) minter: crate::dockkit::initial::IdMinter,
    pub(crate) pane_id: PaneId,
    pub(crate) guide_tab_id: TabId,
}

pub(crate) fn fixture() -> Fixture {
    let mut minter = crate::dockkit::initial::IdMinter::default();
    let state =
        crate::dockkit::initial::create_initial_state(&mut minter, Some(seed_tab), DockMode::Push);
    let pane_id = get_pane(&state, &state.root_id).unwrap().id;
    let guide_tab_id = get_pane_by_id(&state, &pane_id).unwrap().tabs[0].clone();
    Fixture {
        state,
        minter,
        pane_id,
        guide_tab_id,
    }
}

pub(crate) fn expect_round_trip(state: &LayoutState, op: &LayoutOp) -> LayoutState {
    let result = apply_op(state, op).unwrap();
    let mut back = result.state.clone();
    for inverse in &result.inverse {
        back = apply_op(&back, inverse).unwrap().state;
    }
    assert_eq!(
        back,
        *state,
        "inverse must restore the original state for {:?}",
        op.type_name()
    );
    result.state
}

pub(crate) fn split_helper(
    state: &LayoutState,
    minter: &mut crate::dockkit::initial::IdMinter,
    pane_id: &PaneId,
    axis: SplitAxis,
    direction: SplitDirection,
) -> (LayoutState, PaneId) {
    let new_pane_id = minter.next_pane();
    let op = LayoutOp::Split {
        pane_id: pane_id.clone(),
        axis,
        direction,
        new_pane_id: new_pane_id.clone(),
        new_split_id: minter.next_split(),
    };
    (expect_round_trip(state, &op), new_pane_id)
}

pub(crate) fn err_text(result: LayoutResult<ApplyResult>) -> String {
    match result {
        Ok(_) => panic!("expected an error"),
        Err(error) => error.to_string(),
    }
}

pub(crate) fn mixed() -> (Fixture, PaneId, PaneId, TabId) {
    let mut f = fixture();
    let (after, second) = split_helper(
        &f.state,
        &mut f.minter,
        &f.pane_id,
        SplitAxis::Row,
        SplitDirection::After,
    );
    f.state = after;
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
    f.state = opened;
    let float_id = f.minter.next_float();
    let floated = apply_op(
        &f.state,
        &LayoutOp::Float {
            tab_id: tab.id.clone(),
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
    f.state = floated;
    (f, second, float_id, tab.id)
}
