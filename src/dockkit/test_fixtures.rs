//! Shared test fixtures (port of `tests/fixtures.client.ts`).

use crate::dockkit::initial::{IdMinter, TabFactory, create_initial_state};
use crate::dockkit::types::{DockMode, PaneId, SplitId, TabId, TabRecord};

pub const SEED_CONTENT_ID: &str = "seed:start";
pub const SEED_TITLE: &str = "Start";

pub fn seed_tab(id: TabId) -> TabRecord {
    TabRecord {
        id,
        kind: "seed".to_string(),
        content_id: SEED_CONTENT_ID.to_string(),
        title: SEED_TITLE.to_string(),
    }
}

pub fn file_tab(id: TabId, content_id: &str, title: &str) -> TabRecord {
    TabRecord {
        id,
        kind: "file".to_string(),
        content_id: content_id.to_string(),
        title: title.to_string(),
    }
}

pub fn seeded_state() -> (crate::dockkit::types::LayoutState, IdMinter) {
    let mut minter = IdMinter::default();
    let state = create_initial_state(&mut minter, Some(seed_tab as TabFactory), DockMode::Push);
    (state, minter)
}

pub fn as_pane(id: &str) -> PaneId {
    PaneId(id.to_string())
}

pub fn as_split(id: &str) -> SplitId {
    SplitId(id.to_string())
}

pub fn as_tab(id: &str) -> TabId {
    TabId(id.to_string())
}
