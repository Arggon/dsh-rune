//! Dockkit pure engine (port of `ui-dockkit` contract + engine).
//!
//! Unit 1: types, tree helpers, operation engine with exact inverses,
//! planner intents, constraints, geometry, spring, and the sequencer.
//! The shell integration (persistence, seeding, and rendering) lives in
//! `crate::ui::dock_surface` and `crate::ui::dock_panel::dock_area`.

//! The engine is ported whole for spec parity; a few surface areas have no
//! shell caller yet and stay compiled + spec-tested: the spring integrator
//! (`spring`, used by the Web float-return animation), the remaining planner
//! intents beyond split/float/unfloat/resize/settle, geometry zone helpers,
//! and the sliver/dist-outside helpers. `dead_code` is therefore allowed at
//! module scope with this justification; `unused_imports` is not.
#![allow(dead_code)]

pub mod constraints;
pub mod geometry;
pub mod initial;
pub mod operations;
pub mod planner;
pub mod sequence;
pub mod spring;
pub mod tree;
pub mod types;

pub use initial::IdMinter;
pub use operations::replay;
pub use planner::{
    plan_float_tab, plan_resize_split, plan_settle, plan_split_pane, plan_unfloat_pane,
};
#[cfg(test)]
pub use tree::dock_pane_ids;
pub use tree::{find_tab_pane, get_pane_by_id, get_tab};
pub use types::{
    DockMode, LayoutNode, LayoutOp, LayoutState, NodeId, PaneHost, PaneId, SplitAxis, SplitId,
    TabId, TabRecord,
};

#[cfg(test)]
pub(crate) mod test_fixtures;
