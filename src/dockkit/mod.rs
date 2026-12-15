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
