//! Layout model and operation vocabulary (port of `contract/types.ts`).
//!
//! Serde shape decision: JSON field names mirror the TS wire format exactly
//! (`kind`, `host`, `rootId`, `activePaneId`, `contentId`, camelCase op tags),
//! because `ui-sidebar-right/persistence.ts` validates that same shape, and the
//! persistence unit that follows will want to round-trip it. Id newtypes are
//! transparent strings in JSON. `LayoutOp` is tagged on `type` with camelCase
//! variant names matching TS payloads. Internal code uses snake_case fields.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! id_newtype {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(
            Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_string())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }
    };
}

id_newtype!(PaneId, "Identity of a pane node in `LayoutState::nodes`.");
id_newtype!(TabId, "Identity of one open tab.");
id_newtype!(SplitId, "Identity of a split node in `LayoutState::nodes`.");

// Nav ids: `NodeId`, `PaneId` and `SplitId` share one `nodes` map in TS, so the
// Rust map is keyed by a single struct carrying the id string plus its kind.
// Serde serializes it as the bare id string (transparent), matching TS records
// keyed by `NodeId` where a pane id and a split id are both plain strings.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId {
    inner: String,
}

impl NodeId {
    pub fn pane(id: impl Into<PaneId>) -> Self {
        Self { inner: id.into().0 }
    }
    pub fn split(id: impl Into<SplitId>) -> Self {
        Self { inner: id.into().0 }
    }
    pub fn as_str(&self) -> &str {
        &self.inner
    }
    pub fn as_pane_id(&self) -> PaneId {
        PaneId(self.inner.clone())
    }
    pub fn as_split_id(&self) -> SplitId {
        SplitId(self.inner.clone())
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for NodeId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.inner)
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let inner = String::deserialize(deserializer)?;
        Ok(Self { inner })
    }
}

/// Direction a split lays its children out in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitAxis {
    Row,
    Column,
}

/// Which side of the reference pane a new pane takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitDirection {
    Before,
    After,
}

/// The five drop regions a pane offers a dragged tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockZone {
    Center,
    Top,
    Right,
    Bottom,
    Left,
}

/// How the docked area is presented.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockMode {
    #[default]
    Push,
    Fullscreen,
}

/// Viewport rectangle of a floating pane, in CSS pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Where a pane is drawn: inside the docked split tree, or as a viewport overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaneHost {
    Dock,
    Float,
}

impl PaneHost {
    pub fn is_dock(self) -> bool {
        matches!(self, Self::Dock)
    }
    pub fn is_float(self) -> bool {
        matches!(self, Self::Float)
    }
}

/// Interior node: an ordered run of children along one axis with fractional sizes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplitNode {
    pub kind: SplitKindTag,
    pub id: SplitId,
    pub axis: SplitAxis,
    pub children: Vec<NodeId>,
    pub sizes: Vec<f64>,
}

/// Discriminant carried on split nodes in JSON (`kind: "split"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SplitKindTag {
    #[serde(rename = "split")]
    Split,
}

/// Leaf node: an ordered tab list with at most one active tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaneNode {
    pub kind: PaneKindTag,
    pub id: PaneId,
    pub host: PaneHost,
    pub tabs: Vec<TabId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_tab_id: Option<TabId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<FloatRect>,
}

/// Discriminant carried on pane nodes in JSON (`kind: "pane"`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaneKindTag {
    #[serde(rename = "pane")]
    Pane,
}

/// Either kind of tree node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LayoutNode {
    Split(Box<SplitNode>),
    Pane(Box<PaneNode>),
}

impl LayoutNode {
    pub fn id(&self) -> NodeId {
        match self {
            Self::Split(split) => NodeId::split(split.id.clone()),
            Self::Pane(pane) => NodeId::pane(pane.id.clone()),
        }
    }

    pub fn is_pane(&self) -> bool {
        matches!(self, Self::Pane(_))
    }
    pub fn is_split(&self) -> bool {
        matches!(self, Self::Split(_))
    }
}

/// One open tab.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabRecord {
    pub id: TabId,
    pub kind: String,
    #[serde(rename = "contentId")]
    pub content_id: String,
    pub title: String,
}

/// The whole layout of one docking surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutState {
    pub nodes: BTreeMap<NodeId, LayoutNode>,
    pub tabs: BTreeMap<TabId, TabRecord>,
    #[serde(rename = "rootId")]
    pub root_id: NodeId,
    pub floats: Vec<PaneId>,
    #[serde(rename = "activePaneId")]
    pub active_pane_id: PaneId,
    pub expanded: bool,
    pub mode: DockMode,
}

impl LayoutState {
    pub fn node(&self, id: &NodeId) -> Option<&LayoutNode> {
        self.nodes.get(id)
    }
}

/// Recipe for putting a pane back where it was, used by `insertPane`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum PaneAttachment {
    Child {
        #[serde(rename = "parentId")]
        parent_id: SplitId,
        index: usize,
        sizes: Vec<f64>,
    },
    Wrap {
        #[serde(rename = "targetId")]
        target_id: NodeId,
        split: SplitNode,
    },
    Float {
        index: usize,
    },
}

/// One recorded layout mutation. Ids that an operation creates travel inside
/// the operation, so replaying reproduces the same ids without minting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LayoutOp {
    Split {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
        axis: SplitAxis,
        direction: SplitDirection,
        #[serde(rename = "newPaneId")]
        new_pane_id: PaneId,
        #[serde(rename = "newSplitId")]
        new_split_id: SplitId,
    },
    Merge {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
    },
    OpenTab {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
        tab: TabRecord,
        index: usize,
    },
    CloseTab {
        #[serde(rename = "tabId")]
        tab_id: TabId,
    },
    MoveTab {
        #[serde(rename = "tabId")]
        tab_id: TabId,
        #[serde(rename = "toPaneId")]
        to_pane_id: PaneId,
        index: usize,
    },
    ReorderTab {
        #[serde(rename = "tabId")]
        tab_id: TabId,
        index: usize,
    },
    FocusTab {
        #[serde(rename = "tabId")]
        tab_id: TabId,
    },
    FocusPane {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
    },
    Resize {
        #[serde(rename = "splitId")]
        split_id: SplitId,
        sizes: Vec<f64>,
    },
    Float {
        #[serde(rename = "tabId")]
        tab_id: TabId,
        #[serde(rename = "newPaneId")]
        new_pane_id: PaneId,
        rect: FloatRect,
    },
    Unfloat {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
        #[serde(rename = "toPaneId")]
        to_pane_id: PaneId,
        index: usize,
    },
    MoveFloat {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
        x: f64,
        y: f64,
    },
    ResizeFloat {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
        rect: FloatRect,
    },
    SetExpanded {
        expanded: bool,
    },
    SetMode {
        mode: DockMode,
    },
    InsertPane {
        pane: PaneNode,
        tabs: Vec<TabRecord>,
        attach: PaneAttachment,
    },
    InsertTab {
        #[serde(rename = "paneId")]
        pane_id: PaneId,
        tab: TabRecord,
        index: usize,
    },
    RestoreFocus {
        #[serde(rename = "activePaneId")]
        active_pane_id: PaneId,
        floats: Vec<PaneId>,
        #[serde(rename = "paneActiveTabs")]
        pane_active_tabs: BTreeMap<PaneId, Option<TabId>>,
    },
}

impl LayoutOp {
    /// Operation kinds that only move focus (`focusTab`/`focusPane`/`restoreFocus`).
    pub fn is_focus_op(&self) -> bool {
        matches!(
            self,
            Self::FocusTab { .. } | Self::FocusPane { .. } | Self::RestoreFocus { .. }
        )
    }

    /// The TS `type` discriminant name.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Split { .. } => "split",
            Self::Merge { .. } => "merge",
            Self::OpenTab { .. } => "openTab",
            Self::CloseTab { .. } => "closeTab",
            Self::MoveTab { .. } => "moveTab",
            Self::ReorderTab { .. } => "reorderTab",
            Self::FocusTab { .. } => "focusTab",
            Self::FocusPane { .. } => "focusPane",
            Self::Resize { .. } => "resize",
            Self::Float { .. } => "float",
            Self::Unfloat { .. } => "unfloat",
            Self::MoveFloat { .. } => "moveFloat",
            Self::ResizeFloat { .. } => "resizeFloat",
            Self::SetExpanded { .. } => "setExpanded",
            Self::SetMode { .. } => "setMode",
            Self::InsertPane { .. } => "insertPane",
            Self::InsertTab { .. } => "insertTab",
            Self::RestoreFocus { .. } => "restoreFocus",
        }
    }
}

/// Result of applying one operation: the next state plus the operations that
/// undo it, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyResult {
    pub state: LayoutState,
    pub inverse: Vec<LayoutOp>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dockkit::test_fixtures::seeded_state;

    #[test]
    fn serde_round_trip_preserves_state_and_ids() {
        let (mut state, mut mint) = seeded_state();
        // Grow a split so both node kinds appear in the map.
        let new_pane = mint.next_pane();
        let new_split = mint.next_split();
        let pane_id = state.active_pane_id.clone();
        let op = LayoutOp::Split {
            pane_id: pane_id.clone(),
            axis: SplitAxis::Row,
            direction: SplitDirection::After,
            new_pane_id: new_pane.clone(),
            new_split_id: new_split.clone(),
        };
        state = crate::dockkit::operations::apply_op(&state, &op)
            .unwrap()
            .state;
        // Root id must survive as the split id string, not a pane id.
        assert_eq!(state.root_id.as_str(), new_split.0.as_str());
        let json = serde_json::to_string(&state).unwrap();
        assert!(
            json.contains(&format!("\"rootId\":\"{}\"", new_split.0)),
            "{json}"
        );
        let back: LayoutState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.root_id.as_str(), new_split.0.as_str());
        assert_eq!(back, state);
        // Op payloads carry the TS discriminant.
        let mode_json = serde_json::to_string(&LayoutOp::SetMode {
            mode: DockMode::Fullscreen,
        })
        .unwrap();
        assert!(mode_json.contains("\"type\":\"setMode\""), "{mode_json}");
        assert!(mode_json.contains("\"mode\":\"fullscreen\""), "{mode_json}");
    }
}
