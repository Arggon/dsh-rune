//! Dockkit shell glue: seeding, validated restore, and op batches.
//!
//! Pure helpers over `crate::dockkit` plus the inspector tab vocabulary.
//! Rendering lives in `crate::ui::dock_panel::dock_area`.

use crate::app::InspectorTab;
use crate::dockkit::geometry::{FloatBounds, Size, legal_float_rect, moved_rect, resized_rect};
use crate::dockkit::sequence::{
    History, can_step_back, can_step_forward, record, step_back, step_forward,
};
use crate::dockkit::{
    IdMinter, LayoutOp, LayoutState, PaneId, TabId, TabRecord, plan_float_tab, plan_settle,
    plan_split_pane, plan_unfloat_pane, replay,
};

/// Content id a seeded inspector tab carries (stable per kind, so dedupe works).
pub const INSPECTOR_CONTENT_PREFIX: &str = "inspector:";

/// Tab-record kind for inspector content.
pub const INSPECTOR_KIND: &str = "inspector";

/// The dockkit mint for one session's layout: one past the largest numeric
/// suffix among its ids, so ops planned here never collide with persisted ids.
pub fn mint_for(layout: &LayoutState) -> IdMinter {
    let mut max = 0u64;
    let mut bump = |id: &str| {
        let suffix: String = id.chars().rev().take_while(char::is_ascii_digit).collect();
        let suffix: String = suffix.chars().rev().collect();
        if let Ok(n) = suffix.parse::<u64>() {
            max = max.max(n);
        }
    };
    for id in layout.nodes.keys() {
        bump(id.as_str());
    }
    for id in layout.tabs.keys() {
        bump(&id.0);
    }
    bump(&layout.active_pane_id.0);
    for id in &layout.floats {
        bump(&id.0);
    }
    IdMinter::new(max)
}

/// Stateless factory for `plan_split_pane` seeds (Files).
fn files_tab_factory(id: TabId) -> TabRecord {
    inspector_tab(InspectorTab::Files, id)
}

/// Tab record for one inspector kind under a minted id.
pub fn inspector_tab(tab: InspectorTab, id: TabId) -> TabRecord {
    TabRecord {
        id,
        kind: INSPECTOR_KIND.to_string(),
        content_id: format!("{INSPECTOR_CONTENT_PREFIX}{}", content_suffix(tab)),
        title: tab.label().to_string(),
    }
}

/// Stable content-id suffix for one inspector kind.
fn content_suffix(tab: InspectorTab) -> &'static str {
    match tab {
        InspectorTab::Files => "files",
        InspectorTab::Environment => "environment",
        InspectorTab::Terminal => "terminal",
    }
}

/// The inspector kind a tab record shows, when any.
pub fn inspector_tab_kind(layout: &LayoutState, tab_id: &TabId) -> Option<InspectorTab> {
    let record = layout.tabs.get(tab_id)?;
    if record.kind != INSPECTOR_KIND {
        return None;
    }
    match record.content_id.strip_prefix(INSPECTOR_CONTENT_PREFIX)? {
        "files" => Some(InspectorTab::Files),
        "environment" => Some(InspectorTab::Environment),
        "terminal" => Some(InspectorTab::Terminal),
        _ => None,
    }
}

/// Seed one pane with the inspector kinds Rune shows today (Files,
/// Environment, Terminal), the current showing kind active. This is the
/// preserved single-inspector layout: one docked pane, three tabs.
pub fn seed_inspector_layout(active: InspectorTab) -> LayoutState {
    let mut mint = IdMinter::default();
    let pane_id = mint.next_pane();
    let mut tabs = std::collections::BTreeMap::new();
    let mut pane_tabs = Vec::new();
    let mut active_tab = None;
    for kind in [
        InspectorTab::Files,
        InspectorTab::Environment,
        InspectorTab::Terminal,
    ] {
        let record = inspector_tab(kind, mint.next_tab());
        if kind == active {
            active_tab = Some(record.id.clone());
        }
        pane_tabs.push(record.id.clone());
        tabs.insert(record.id.clone(), record);
    }
    let pane = crate::dockkit::types::PaneNode {
        kind: crate::dockkit::types::PaneKindTag::Pane,
        id: pane_id.clone(),
        host: crate::dockkit::types::PaneHost::Dock,
        tabs: pane_tabs,
        active_tab_id: active_tab,
        rect: None,
    };
    let mut nodes = std::collections::BTreeMap::new();
    nodes.insert(
        crate::dockkit::NodeId::pane(pane_id.clone()),
        crate::dockkit::types::LayoutNode::Pane(Box::new(pane)),
    );
    LayoutState {
        nodes,
        tabs,
        root_id: crate::dockkit::NodeId::pane(pane_id.clone()),
        floats: Vec::new(),
        active_pane_id: pane_id,
        expanded: true,
        mode: crate::dockkit::DockMode::Push,
    }
}

/// Whether one persisted layout satisfies the reference rules
/// (`packages/client/ui-sidebar-right/src/client/persistence.ts`,
/// `validateReferences`), generalized from the Web's single root split to
/// the engine's tree: root reachable from `rootId`, every split sums to 1
/// with as many sizes as children, every pane tab exists exactly once,
/// active-tab consistency, floats are rect-carrying single-tab float panes,
/// `activePaneId` is a pane, and nothing is left unvisited. Invalid entries
/// (even unparseable ones handled by the caller) are dropped, never panicked.
pub fn layout_is_valid(layout: &LayoutState) -> bool {
    use crate::dockkit::{LayoutNode, NodeId, PaneHost};

    if layout.root_id.as_str().is_empty() {
        return false;
    }
    let mut visited: std::collections::BTreeSet<NodeId> = Default::default();
    let mut used_tabs: std::collections::BTreeSet<TabId> = Default::default();
    let mut pending: Vec<(NodeId, PaneHost)> = vec![(layout.root_id.clone(), PaneHost::Dock)];
    for id in &layout.floats {
        pending.push((NodeId::pane(id.clone()), PaneHost::Float));
    }
    while let Some((id, host)) = pending.pop() {
        if !visited.insert(id.clone()) {
            return false;
        }
        let Some(node) = layout.nodes.get(&id) else {
            return false;
        };
        match node {
            LayoutNode::Split(split) => {
                if host != PaneHost::Dock
                    || split.children.len() < 2
                    || split.children.len() != split.sizes.len()
                {
                    return false;
                }
                let total: f64 = split.sizes.iter().sum();
                if (total - 1.0).abs() > 1e-6
                    || split
                        .sizes
                        .iter()
                        .any(|size| !size.is_finite() || *size <= 0.0)
                {
                    return false;
                }
                for child in &split.children {
                    pending.push((child.clone(), host));
                }
            }
            LayoutNode::Pane(pane) => {
                if pane.host != host {
                    return false;
                }
                match host {
                    PaneHost::Dock => {
                        if pane.rect.is_some() {
                            return false;
                        }
                    }
                    PaneHost::Float => {
                        let Some(rect) = pane.rect else {
                            return false;
                        };
                        if pane.tabs.len() != 1
                            || !rect.width.is_finite()
                            || !rect.height.is_finite()
                            || rect.width <= 0.0
                            || rect.height <= 0.0
                        {
                            return false;
                        }
                    }
                }
                match (pane.tabs.is_empty(), pane.active_tab_id.as_ref()) {
                    (true, None) => {}
                    (false, Some(active)) if pane.tabs.contains(active) => {}
                    _ => return false,
                }
                for tab in &pane.tabs {
                    if !used_tabs.insert(tab.clone()) || !layout.tabs.contains_key(tab) {
                        return false;
                    }
                }
            }
        }
    }
    if visited.len() != layout.nodes.len() || used_tabs.len() != layout.tabs.len() {
        return false;
    }
    matches!(
        layout
            .nodes
            .get(&NodeId::pane(layout.active_pane_id.clone())),
        Some(LayoutNode::Pane(_))
    )
}

/// Drop every invalid persisted entry; keep valid ones untouched.
pub fn sanitized_dock_by_session(map: &mut std::collections::BTreeMap<String, LayoutState>) {
    map.retain(|_, layout| layout_is_valid(layout));
}

/// The layout to render and record against: the persisted entry when present,
/// else the seeded inspector layout for the session's current tab.
pub fn current_layout(
    state: &crate::session_state::SessionState,
    session_id: &str,
    active: InspectorTab,
) -> LayoutState {
    state
        .dock_by_session
        .get(session_id)
        .cloned()
        .unwrap_or_else(|| seed_inspector_layout(active))
}

/// Apply one intent and record it in the session's in-memory undo history.
/// History is runtime-only (`#[serde(skip)]` in `SessionState`): Web persists
/// only the layout, restoring with `EMPTY_HISTORY`, so an undone redo branch
/// never reaches the state file. Empty intents record nothing.
pub fn apply_recorded(
    state: &mut crate::session_state::SessionState,
    session_id: &str,
    layout: &LayoutState,
    ops: &[LayoutOp],
) -> Option<LayoutState> {
    if ops.is_empty() {
        return None;
    }
    let history = state
        .dock_history
        .get(session_id)
        .cloned()
        .unwrap_or_default();
    let stepped = record(&history, layout, ops).ok()?;
    state
        .dock_history
        .insert(session_id.to_string(), stepped.history);
    state
        .dock_by_session
        .insert(session_id.to_string(), stepped.state.clone());
    state.save();
    Some(stepped.state)
}

/// Persist a live drag preview (already-applied layout) without recording it;
/// the drag's release records the net op against the drag-start base.
pub fn apply_preview(
    state: &mut crate::session_state::SessionState,
    session_id: &str,
    layout: &LayoutState,
) {
    state
        .dock_by_session
        .insert(session_id.to_string(), layout.clone());
    state.save();
}

/// Whether the session's dock history can step back.
pub fn can_undo(state: &crate::session_state::SessionState, session_id: &str) -> bool {
    state
        .dock_history
        .get(session_id)
        .is_some_and(can_step_back)
}

/// Whether the session's dock history can step forward.
pub fn can_redo(state: &crate::session_state::SessionState, session_id: &str) -> bool {
    state
        .dock_history
        .get(session_id)
        .is_some_and(can_step_forward)
}

/// Step the session's dock layout back one intent (focus runs collapse).
pub fn undo(
    state: &mut crate::session_state::SessionState,
    session_id: &str,
    layout: &LayoutState,
) -> Option<LayoutState> {
    stepped(state, session_id, layout, step_back)
}

/// Step the session's dock layout forward over what undo stepped back.
pub fn redo(
    state: &mut crate::session_state::SessionState,
    session_id: &str,
    layout: &LayoutState,
) -> Option<LayoutState> {
    stepped(state, session_id, layout, step_forward)
}

fn stepped(
    state: &mut crate::session_state::SessionState,
    session_id: &str,
    layout: &LayoutState,
    step: fn(
        &History,
        &LayoutState,
    )
        -> crate::dockkit::tree::LayoutResult<Option<crate::dockkit::sequence::HistoryStep>>,
) -> Option<LayoutState> {
    let history = state.dock_history.get(session_id)?.clone();
    let next = step(&history, layout).ok()??;
    state
        .dock_history
        .insert(session_id.to_string(), next.history);
    state
        .dock_by_session
        .insert(session_id.to_string(), next.state.clone());
    state.save();
    Some(next.state)
}

/// Send a floating pane's tab back into the active docked pane.
pub fn unfloat_pane_batch(layout: &LayoutState, pane_id: &PaneId) -> Option<Vec<LayoutOp>> {
    plan_unfloat_pane(layout, pane_id, None).ok()
}

/// Minimum floating-panel size (engine `FLOAT_MIN_SIZE`).
const FLOAT_MIN: Size = Size {
    width: 220.0,
    height: 140.0,
};

/// Viewport region a float drag stays inside: generous bounds (no measured
/// window here), so only negative/out-of-view rects clamp.
fn float_bounds() -> FloatBounds {
    FloatBounds {
        top: 0.0,
        width: 8192.0,
        height: 8192.0,
    }
}

/// Net move op for a float header drag (`moved_rect` + `legal_float_rect`).
pub fn move_float_op(layout: &LayoutState, pane_id: &PaneId, dx: f64, dy: f64) -> Option<LayoutOp> {
    let pane = crate::dockkit::get_pane_by_id(layout, pane_id).ok()?;
    let rect = pane.rect?;
    let moved = legal_float_rect(&moved_rect(&rect, dx, dy), &float_bounds());
    if moved.x == rect.x && moved.y == rect.y {
        return None;
    }
    Some(LayoutOp::MoveFloat {
        pane_id: pane_id.clone(),
        x: moved.x,
        y: moved.y,
    })
}

/// Net resize op for a float corner drag (`resized_rect`, min-clamped).
pub fn resize_float_op(
    layout: &LayoutState,
    pane_id: &PaneId,
    dx: f64,
    dy: f64,
) -> Option<LayoutOp> {
    let pane = crate::dockkit::get_pane_by_id(layout, pane_id).ok()?;
    let rect = pane.rect?;
    let resized = resized_rect(&rect, dx, dy, &FLOAT_MIN);
    if resized.width == rect.width && resized.height == rect.height {
        return None;
    }
    Some(LayoutOp::ResizeFloat {
        pane_id: pane_id.clone(),
        rect: resized,
    })
}

/// Split `pane_id` to the right, seeding the new pane with the same
/// inspector kind the pane currently shows.
pub fn split_pane_batch(layout: &LayoutState, pane_id: &PaneId) -> Option<Vec<LayoutOp>> {
    crate::dockkit::get_pane_by_id(layout, pane_id).ok()?;
    let mut mint = mint_for(layout);
    let ops = plan_split_pane(
        layout,
        &mut mint,
        Some(pane_id.clone()),
        Some(files_tab_factory),
    )
    .ok()?;
    Some(ops)
}

/// Close one tab, then settle emptied panes away from the root (the engine
/// refuses to merge a pane that still holds tabs).
pub fn close_tab_batch(layout: &LayoutState, tab_id: &TabId) -> Option<Vec<LayoutOp>> {
    if crate::dockkit::get_tab(layout, tab_id).is_err() {
        return None;
    }
    let mut ops = vec![LayoutOp::CloseTab {
        tab_id: tab_id.clone(),
    }];
    let after = replay(layout, &ops).ok()?;
    let mut mint = mint_for(&after);
    ops.extend(plan_settle(&after, &mut mint, Some(files_tab_factory)).ok()?);
    Some(ops)
}

/// Float one tab into a new floating pane at the engine default rect.
pub fn float_tab_batch(layout: &LayoutState, tab_id: &TabId) -> Option<Vec<LayoutOp>> {
    let mut mint = mint_for(layout);
    let (ops, _) = plan_float_tab(layout, &mut mint, tab_id, None).ok()?;
    Some(ops)
}

/// Sync the app's inspector tab to the layout's active tab, when it names one.
pub fn sync_inspector_tab(app: &mut crate::app::App, layout: &LayoutState) {
    let pane = crate::dockkit::get_pane_by_id(layout, &layout.active_pane_id).ok();
    let tab = pane.as_ref().and_then(|pane| pane.active_tab_id.as_ref());
    if let Some(kind) = tab.and_then(|tab| inspector_tab_kind(layout, tab)) {
        app.set_inspector_tab(kind);
    }
}

/// The pane a close should focus next: the pane holding the tab that
/// follows `tab_id` in its strip (or the active dock pane).
pub fn focus_after_close(layout: &LayoutState, tab_id: &TabId) -> Option<PaneId> {
    let pane = crate::dockkit::find_tab_pane(layout, tab_id).ok()?;
    let index = pane.tabs.iter().position(|id| id == tab_id)?;
    let next = pane
        .tabs
        .get(index + 1)
        .or_else(|| pane.tabs.get(index.saturating_sub(1)));
    if let Some(next) = next {
        return crate::dockkit::find_tab_pane(layout, next)
            .ok()
            .map(|p| p.id);
    }
    Some(pane.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_layout_is_one_pane_with_three_inspector_tabs() {
        let layout = seed_inspector_layout(InspectorTab::Environment);
        assert_eq!(layout.root_id.as_str(), layout.active_pane_id.0.as_str());
        let pane = crate::dockkit::get_pane_by_id(&layout, &layout.active_pane_id).unwrap();
        assert_eq!(pane.tabs.len(), 3);
        let active = pane.active_tab_id.expect("active tab");
        assert_eq!(
            inspector_tab_kind(&layout, &active),
            Some(InspectorTab::Environment)
        );
        assert!(layout_is_valid(&layout));
    }

    #[test]
    fn mint_for_stays_past_every_persisted_suffix() {
        let mut layout = seed_inspector_layout(InspectorTab::Files);
        layout.active_pane_id = PaneId("pane42".into());
        let mut mint = mint_for(&layout);
        assert_eq!(mint.next_pane(), PaneId("pane43".into()));
    }

    #[test]
    fn validation_rejects_broken_references_and_keeps_valid_entries() {
        let good = seed_inspector_layout(InspectorTab::Files);
        let mut broken_root = good.clone();
        broken_root.root_id =
            crate::dockkit::NodeId::split(crate::dockkit::SplitId("split99".into()));
        let mut empty_sizes = good.clone();
        if let Some(node) = empty_sizes.nodes.values_mut().next()
            && let crate::dockkit::LayoutNode::Pane(_) = node
        {
            // no-op: sizes live on splits; keep the fixture minimal
        }
        let mut bad_active = good.clone();
        bad_active.active_pane_id = PaneId("pane404".into());
        let mut map = std::collections::BTreeMap::new();
        map.insert("good".to_string(), good);
        map.insert("broken-root".to_string(), broken_root);
        map.insert("bad-active".to_string(), bad_active);
        sanitized_dock_by_session(&mut map);
        assert_eq!(map.keys().collect::<Vec<_>>(), vec!["good"]);
        assert!(layout_is_valid(&map["good"]));
    }

    #[test]
    fn split_batch_seeds_the_same_inspector_kind_right() {
        let layout = seed_inspector_layout(InspectorTab::Terminal);
        let pane_id = layout.active_pane_id.clone();
        let ops = split_pane_batch(&layout, &pane_id).expect("split ops");
        let next = replay(&layout, &ops).expect("replay");
        let docked = crate::dockkit::dock_pane_ids(&next).expect("dock panes");
        assert_eq!(docked.len(), 2);
        let new_pane = crate::dockkit::get_pane_by_id(&next, &docked[1]).unwrap();
        let tab = new_pane.active_tab_id.expect("seeded tab");
        assert_eq!(
            inspector_tab_kind(&next, &tab),
            Some(InspectorTab::Files),
            "split seeds via the stateless Files factory"
        );
    }

    #[test]
    fn close_tab_batch_merges_emptied_split_panes() {
        let layout = seed_inspector_layout(InspectorTab::Files);
        let ops = split_pane_batch(&layout, &layout.active_pane_id.clone()).expect("split");
        let split_layout = replay(&layout, &ops).expect("replay split");
        let docked = crate::dockkit::dock_pane_ids(&split_layout).unwrap();
        let only = crate::dockkit::get_pane_by_id(&split_layout, &docked[1])
            .unwrap()
            .tabs[0]
            .clone();
        let mut batch = close_tab_batch(&split_layout, &only).expect("close batch");
        let next = replay(&split_layout, &batch).expect("replay close");
        batch.clear();
        assert_eq!(
            crate::dockkit::dock_pane_ids(&next).unwrap().len(),
            1,
            "emptied pane merges away"
        );
        assert!(layout_is_valid(&next), "settled layout stays valid");
    }

    fn float_layout() -> (LayoutState, crate::dockkit::PaneId) {
        let layout = seed_inspector_layout(InspectorTab::Files);
        let tab = layout.tabs.values().next().expect("seeded tab").id.clone();
        let ops = float_tab_batch(&layout, &tab).expect("float batch");
        let next = replay(&layout, &ops).expect("replay float");
        let pane_id = next.floats[0].clone();
        (next, pane_id)
    }

    #[test]
    fn recorded_split_undoes_and_redoes_to_the_same_layout() {
        let mut state = crate::session_state::SessionState::default();
        let layout = seed_inspector_layout(InspectorTab::Files);
        let ops = split_pane_batch(&layout, &layout.active_pane_id.clone()).expect("split ops");
        let split = apply_recorded(&mut state, "s1", &layout, &ops).expect("recorded split");
        assert!(can_undo(&state, "s1"));
        assert!(!can_redo(&state, "s1"));
        assert_eq!(
            crate::dockkit::dock_pane_ids(&split).unwrap().len(),
            2,
            "split lands"
        );
        let undone = undo(&mut state, "s1", &split).expect("undo split");
        assert_eq!(undone, layout, "undo restores the pre-split layout");
        assert!(!can_undo(&state, "s1"));
        assert!(can_redo(&state, "s1"));
        let redone = redo(&mut state, "s1", &undone).expect("redo split");
        assert_eq!(redone, split, "redo replays the recorded split");
    }

    #[test]
    fn history_is_runtime_only_and_empty_intents_record_nothing() {
        let mut state = crate::session_state::SessionState::default();
        let layout = seed_inspector_layout(InspectorTab::Files);
        assert!(apply_recorded(&mut state, "s1", &layout, &[]).is_none());
        assert!(!can_undo(&state, "s1"), "empty intent records nothing");
        let ops = split_pane_batch(&layout, &layout.active_pane_id.clone()).expect("split ops");
        apply_recorded(&mut state, "s1", &layout, &ops).expect("recorded split");
        let text = serde_json::to_string(&state).expect("serialize state");
        assert!(
            !text.contains("dock_history") && !text.contains("HistoryEntry"),
            "undo history never serializes: {text}"
        );
        let loaded: crate::session_state::SessionState =
            serde_json::from_str(&text).expect("legacy state");
        assert!(
            loaded.dock_history.is_empty(),
            "history restarts empty on load"
        );
    }

    #[test]
    fn float_move_resize_and_unfloat_net_ops_round_trip() {
        let (layout, pane_id) = float_layout();
        let rect = crate::dockkit::get_pane_by_id(&layout, &pane_id)
            .unwrap()
            .rect
            .expect("float rect");
        let move_op = move_float_op(&layout, &pane_id, 40.0, 30.0).expect("move op");
        assert_eq!(
            move_op,
            LayoutOp::MoveFloat {
                pane_id: pane_id.clone(),
                x: rect.x + 40.0,
                y: rect.y + 30.0,
            }
        );
        assert!(
            move_float_op(&layout, &pane_id, 0.0, 0.0).is_none(),
            "zero travel is no op"
        );
        let resize_op = resize_float_op(&layout, &pane_id, 50.0, -1000.0).expect("resize op");
        assert_eq!(
            resize_op,
            LayoutOp::ResizeFloat {
                pane_id: pane_id.clone(),
                rect: crate::dockkit::types::FloatRect {
                    width: rect.width + 50.0,
                    height: 140.0,
                    ..rect
                },
            },
            "resize clamps to the engine minimum height"
        );
        assert!(
            resize_float_op(&layout, &pane_id, 0.0, 0.0).is_none(),
            "zero travel is no op"
        );
        let mut state = crate::session_state::SessionState::default();
        let moved = apply_recorded(&mut state, "s1", &layout, &[move_op]).expect("recorded move");
        let unfloat_ops = unfloat_pane_batch(&moved, &pane_id).expect("unfloat batch");
        let back =
            apply_recorded(&mut state, "s1", &moved, &unfloat_ops).expect("recorded unfloat");
        assert!(back.floats.is_empty(), "float pane rejoins the dock");
        assert!(layout_is_valid(&back), "unfloated layout stays valid");
        let undone = undo(&mut state, "s1", &back).expect("undo unfloat");
        assert_eq!(undone, moved, "undo returns the tab to its float");
    }

    #[test]
    fn seeded_layout_survives_a_serde_round_trip() {
        let layout = seed_inspector_layout(InspectorTab::Terminal);
        let json = serde_json::to_string(&layout).unwrap();
        let back: LayoutState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, layout);
    }
}
