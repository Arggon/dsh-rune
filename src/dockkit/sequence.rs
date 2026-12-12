//! Linear operation history over `apply_op` (port of `engine/sequence.ts`).
//!
//! Recording is grouped by intent; stepping collapses a run of consecutive
//! focus-only entries into one step. Redoing re-applies the recorded
//! operations; undoing applies the captured inverses. A new entry after an
//! undo drops the redo branch.

use crate::dockkit::operations::apply_op;
use crate::dockkit::tree::LayoutResult;
use crate::dockkit::types::{LayoutOp, LayoutState};

/// One recorded intent: its operations, and the operations that undo them all.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryEntry {
    pub ops: Vec<LayoutOp>,
    pub inverse: Vec<LayoutOp>,
}

/// A recorded sequence and how much of it is applied. Plain data, safe to store.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    pub entries: Vec<HistoryEntry>,
    pub cursor: usize,
}

/// A history and the state it produced, returned together.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryStep {
    pub history: History,
    pub state: LayoutState,
}

fn is_focus_entry(history: &History, index: isize) -> bool {
    if index < 0 {
        return false;
    }
    let Some(entry) = history.entries.get(index as usize) else {
        return false;
    };
    !entry.ops.is_empty() && entry.ops.iter().all(|op| op.is_focus_op())
}

/// Whether an operation only moves focus.
pub fn is_focus_op(op: &LayoutOp) -> bool {
    op.is_focus_op()
}

/// Whether a step back exists.
pub fn can_step_back(history: &History) -> bool {
    history.cursor > 0
}

/// Whether a step forward exists.
pub fn can_step_forward(history: &History) -> bool {
    history.cursor < history.entries.len()
}

/// The operations a sequence has recorded, redo branch included.
pub fn recorded_ops(history: &History) -> Vec<LayoutOp> {
    history
        .entries
        .iter()
        .flat_map(|entry| entry.ops.iter().cloned())
        .collect()
}

/// Apply one intent's operations and record them as one entry, dropping any
/// redo branch first. An empty intent records nothing.
pub fn record(
    history: &History,
    state: &LayoutState,
    ops: &[LayoutOp],
) -> LayoutResult<HistoryStep> {
    if ops.is_empty() {
        return Ok(HistoryStep {
            history: history.clone(),
            state: state.clone(),
        });
    }
    let mut next = state.clone();
    let mut inverse: Vec<LayoutOp> = Vec::new();
    for op in ops {
        let result = apply_op(&next, op)?;
        next = result.state;
        let mut prepended = result.inverse;
        prepended.extend(inverse);
        inverse = prepended;
    }
    let mut kept: Vec<HistoryEntry> = if history.cursor == history.entries.len() {
        history.entries.clone()
    } else {
        history.entries[..history.cursor].to_vec()
    };
    kept.push(HistoryEntry {
        ops: ops.to_vec(),
        inverse,
    });
    let cursor = history.cursor + 1;
    Ok(HistoryStep {
        history: History {
            entries: kept,
            cursor,
        },
        state: next,
    })
}

/// Step back one intent, or one whole run of consecutive focus-only intents.
pub fn step_back(history: &History, state: &LayoutState) -> LayoutResult<Option<HistoryStep>> {
    if !can_step_back(history) {
        return Ok(None);
    }
    let mut count: usize = 1;
    if is_focus_entry(history, history.cursor as isize - 1) {
        while is_focus_entry(history, history.cursor as isize - 1 - count as isize) {
            count += 1;
        }
    }
    let start = history.cursor - count;
    let mut next = state.clone();
    for entry in history.entries[start..history.cursor].iter().rev() {
        for op in &entry.inverse {
            next = apply_op(&next, op)?.state;
        }
    }
    Ok(Some(HistoryStep {
        history: History {
            entries: history.entries.clone(),
            cursor: start,
        },
        state: next,
    }))
}

/// Step forward over the intents the matching step back undid.
pub fn step_forward(history: &History, state: &LayoutState) -> LayoutResult<Option<HistoryStep>> {
    if !can_step_forward(history) {
        return Ok(None);
    }
    let mut count: usize = 1;
    if is_focus_entry(history, history.cursor as isize) {
        while is_focus_entry(history, history.cursor as isize + count as isize) {
            count += 1;
        }
    }
    let end = history.cursor + count;
    let mut next = state.clone();
    for entry in &history.entries[history.cursor..end] {
        for op in &entry.ops {
            next = apply_op(&next, op)?.state;
        }
    }
    Ok(Some(HistoryStep {
        history: History {
            entries: history.entries.clone(),
            cursor: end,
        },
        state: next,
    }))
}

/// Layout state plus its history cursor. Thin mutable wrapper over the pure
/// history functions above.
#[derive(Clone, Debug)]
pub struct Sequencer {
    current: LayoutState,
    recorded: History,
}

impl Sequencer {
    pub fn new(initial: LayoutState) -> Self {
        Self {
            current: initial,
            recorded: History::default(),
        }
    }

    pub fn state(&self) -> &LayoutState {
        &self.current
    }

    pub fn history(&self) -> &History {
        &self.recorded
    }

    pub fn ops(&self) -> Vec<LayoutOp> {
        recorded_ops(&self.recorded)
    }

    pub fn cursor(&self) -> usize {
        self.recorded.cursor
    }

    pub fn can_undo(&self) -> bool {
        can_step_back(&self.recorded)
    }

    pub fn can_redo(&self) -> bool {
        can_step_forward(&self.recorded)
    }

    /// Apply and record one operation as its own entry.
    pub fn dispatch(&mut self, op: &LayoutOp) -> LayoutResult<LayoutState> {
        self.dispatch_all(std::slice::from_ref(op))
    }

    /// Apply and record one intent's operations as one entry.
    pub fn dispatch_all(&mut self, ops: &[LayoutOp]) -> LayoutResult<LayoutState> {
        let stepped = record(&self.recorded, &self.current, ops)?;
        self.recorded = stepped.history;
        self.current = stepped.state;
        Ok(self.current.clone())
    }

    /// Step back one intent, or one focus run. `false` when nothing to undo.
    pub fn undo(&mut self) -> LayoutResult<bool> {
        match step_back(&self.recorded, &self.current)? {
            Some(stepped) => {
                self.recorded = stepped.history;
                self.current = stepped.state;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Step forward over what the matching undo stepped back.
    pub fn redo(&mut self) -> LayoutResult<bool> {
        match step_forward(&self.recorded, &self.current)? {
            Some(stepped) => {
                self.recorded = stepped.history;
                self.current = stepped.state;
                Ok(true)
            }
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dockkit::operations::replay;
    use crate::dockkit::test_fixtures::{as_pane, as_tab, file_tab, seed_tab};
    use crate::dockkit::tree::{dock_pane_ids, get_pane, get_pane_by_id, get_split};
    use crate::dockkit::types::{
        DockMode, FloatRect, LayoutOp, PaneId, SplitAxis, SplitDirection, TabId,
    };

    struct Fixture {
        initial: LayoutState,
        sequencer: Sequencer,
        minter: crate::dockkit::initial::IdMinter,
        pane_id: PaneId,
        guide_tab_id: TabId,
    }

    fn fixture() -> Fixture {
        let mut minter = crate::dockkit::initial::IdMinter::default();
        let initial = crate::dockkit::initial::create_initial_state(
            &mut minter,
            Some(seed_tab),
            DockMode::Push,
        );
        let guide = get_pane(&initial, &initial.root_id).unwrap().tabs[0].clone();
        let pane_id = get_pane(&initial, &initial.root_id).unwrap().id;
        Fixture {
            sequencer: Sequencer::new(initial.clone()),
            initial,
            minter,
            pane_id,
            guide_tab_id: guide,
        }
    }

    #[test]
    fn is_focus_op_names_focus_kinds() {
        assert!(is_focus_op(&LayoutOp::FocusPane {
            pane_id: as_pane("p")
        }));
        assert!(is_focus_op(&LayoutOp::FocusTab {
            tab_id: as_tab("t")
        }));
        assert!(is_focus_op(&LayoutOp::RestoreFocus {
            active_pane_id: as_pane("p"),
            floats: vec![],
            pane_active_tabs: std::collections::BTreeMap::new(),
        }));
        assert!(!is_focus_op(&LayoutOp::SetExpanded { expanded: true }));
    }

    #[test]
    fn sequencer_starts_with_nothing_to_step() {
        let mut f = fixture();
        assert_eq!(f.sequencer.state(), &f.initial);
        assert!(!f.sequencer.can_undo());
        assert!(!f.sequencer.can_redo());
        assert!(!f.sequencer.undo().unwrap());
        assert!(!f.sequencer.redo().unwrap());
    }

    #[test]
    fn sequencer_records_every_op_focus_included() {
        let mut f = fixture();
        let tab = file_tab(
            f.minter.next_tab(),
            "dsh-resource://file/session/s/a.txt",
            "a.txt",
        );
        f.sequencer
            .dispatch(&LayoutOp::OpenTab {
                pane_id: f.pane_id.clone(),
                tab: tab.clone(),
                index: 1,
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::FocusTab {
                tab_id: f.guide_tab_id.clone(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::FocusTab {
                tab_id: tab.id.clone(),
            })
            .unwrap();
        let types: Vec<&str> = f.sequencer.ops().iter().map(|op| op.type_name()).collect();
        assert_eq!(types, vec!["openTab", "focusTab", "focusTab"]);
        assert_eq!(f.sequencer.cursor(), 3);
    }

    #[test]
    fn sequencer_records_nothing_for_empty_intent() {
        let mut f = fixture();
        let empty = History::default();
        let unchanged = record(&empty, &f.initial, &[]).unwrap();
        assert_eq!(unchanged.history, empty);
        assert_eq!(unchanged.state, f.initial);
        f.sequencer
            .dispatch(&LayoutOp::FocusPane {
                pane_id: f.pane_id.clone(),
            })
            .unwrap();
        assert_eq!(f.sequencer.history().entries.len(), 1);
        f.sequencer.dispatch_all(&[]).unwrap();
        assert_eq!(f.sequencer.history().entries.len(), 1);
    }

    #[test]
    fn sequencer_leaves_sequence_untouched_on_invalid_op() {
        let mut f = fixture();
        let err = f
            .sequencer
            .dispatch(&LayoutOp::FocusPane {
                pane_id: as_pane("nope"),
            })
            .unwrap_err();
        assert!(err.to_string().contains("unknown node"));
        assert!(f.sequencer.ops().is_empty());
        assert!(!f.sequencer.can_undo());
    }

    #[test]
    fn sequencer_steps_back_to_exact_previous_state() {
        let mut f = fixture();
        let new_pane = f.minter.next_pane();
        f.sequencer
            .dispatch(&LayoutOp::Split {
                pane_id: f.pane_id.clone(),
                axis: SplitAxis::Row,
                direction: SplitDirection::After,
                new_pane_id: new_pane,
                new_split_id: f.minter.next_split(),
            })
            .unwrap();
        assert_eq!(dock_pane_ids(f.sequencer.state()).unwrap().len(), 2);
        assert!(f.sequencer.undo().unwrap());
        assert_eq!(f.sequencer.state(), &f.initial);
        assert!(!f.sequencer.can_undo());
        assert!(f.sequencer.can_redo());
        assert!(f.sequencer.redo().unwrap());
        assert_eq!(dock_pane_ids(f.sequencer.state()).unwrap().len(), 2);
    }

    #[test]
    fn sequencer_collapses_focus_run_into_one_step() {
        let mut f = fixture();
        let tab = file_tab(
            f.minter.next_tab(),
            "dsh-resource://file/session/s/a.txt",
            "a.txt",
        );
        f.sequencer
            .dispatch(&LayoutOp::OpenTab {
                pane_id: f.pane_id.clone(),
                tab: tab.clone(),
                index: 1,
            })
            .unwrap();
        let after_open = f.sequencer.state().clone();
        f.sequencer
            .dispatch(&LayoutOp::FocusTab {
                tab_id: f.guide_tab_id.clone(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::FocusTab {
                tab_id: tab.id.clone(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::FocusTab {
                tab_id: f.guide_tab_id.clone(),
            })
            .unwrap();
        assert_eq!(f.sequencer.cursor(), 4);
        assert!(f.sequencer.undo().unwrap());
        assert_eq!(f.sequencer.cursor(), 1);
        assert_eq!(f.sequencer.state(), &after_open);
        assert!(f.sequencer.redo().unwrap());
        assert_eq!(f.sequencer.cursor(), 4);
        assert_eq!(
            get_pane_by_id(f.sequencer.state(), &f.pane_id)
                .unwrap()
                .active_tab_id,
            Some(f.guide_tab_id.clone())
        );
    }

    #[test]
    fn sequencer_steps_structural_op_even_with_focus_before() {
        let mut f = fixture();
        f.sequencer
            .dispatch(&LayoutOp::FocusPane {
                pane_id: f.pane_id.clone(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::FocusTab {
                tab_id: f.guide_tab_id.clone(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::SetExpanded { expanded: true })
            .unwrap();
        assert!(f.sequencer.undo().unwrap());
        assert_eq!(f.sequencer.cursor(), 2);
        assert!(!f.sequencer.state().expanded);
        assert!(f.sequencer.undo().unwrap());
        assert_eq!(f.sequencer.cursor(), 0);
    }

    #[test]
    fn sequencer_undoes_whole_session_to_initial() {
        let mut f = fixture();
        let new_pane = f.minter.next_pane();
        let float_id = f.minter.next_float();
        f.sequencer
            .dispatch(&LayoutOp::SetExpanded { expanded: true })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::Split {
                pane_id: f.pane_id.clone(),
                axis: SplitAxis::Row,
                direction: SplitDirection::After,
                new_pane_id: new_pane.clone(),
                new_split_id: f.minter.next_split(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::MoveTab {
                tab_id: f.guide_tab_id.clone(),
                to_pane_id: new_pane,
                index: 0,
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::Float {
                tab_id: f.guide_tab_id.clone(),
                new_pane_id: float_id.clone(),
                rect: FloatRect {
                    x: 5.0,
                    y: 6.0,
                    width: 200.0,
                    height: 100.0,
                },
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::MoveFloat {
                pane_id: float_id,
                x: 50.0,
                y: 60.0,
            })
            .unwrap();
        while f.sequencer.undo().unwrap() {}
        assert_eq!(f.sequencer.state(), &f.initial);
        assert_eq!(f.sequencer.cursor(), 0);
    }

    #[test]
    fn sequencer_float_drag_is_one_step() {
        let mut f = fixture();
        let tab = file_tab(
            f.minter.next_tab(),
            "dsh-resource://file/session/s/a.txt",
            "a.txt",
        );
        let lower = f.minter.next_float();
        let upper = f.minter.next_float();
        f.sequencer
            .dispatch(&LayoutOp::OpenTab {
                pane_id: f.pane_id.clone(),
                tab: tab.clone(),
                index: 1,
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::Float {
                tab_id: f.guide_tab_id.clone(),
                new_pane_id: lower.clone(),
                rect: FloatRect {
                    x: 0.0,
                    y: 0.0,
                    width: 200.0,
                    height: 100.0,
                },
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::Float {
                tab_id: tab.id.clone(),
                new_pane_id: upper.clone(),
                rect: FloatRect {
                    x: 20.0,
                    y: 20.0,
                    width: 200.0,
                    height: 100.0,
                },
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::FocusPane {
                pane_id: f.pane_id.clone(),
            })
            .unwrap();
        let before = f.sequencer.state().clone();
        assert_eq!(before.floats, vec![lower.clone(), upper.clone()]);
        f.sequencer
            .dispatch(&LayoutOp::MoveFloat {
                pane_id: lower.clone(),
                x: 50.0,
                y: 60.0,
            })
            .unwrap();
        assert_eq!(
            f.sequencer.state().floats,
            vec![upper.clone(), lower.clone()]
        );
        assert_eq!(f.sequencer.state().active_pane_id, lower);
        assert!(f.sequencer.undo().unwrap());
        assert_eq!(f.sequencer.state(), &before);
        assert!(f.sequencer.redo().unwrap());
        assert_eq!(f.sequencer.state().floats, vec![upper, lower.clone()]);
        assert_eq!(
            get_pane_by_id(f.sequencer.state(), &lower).unwrap().rect,
            Some(FloatRect {
                x: 50.0,
                y: 60.0,
                width: 200.0,
                height: 100.0
            })
        );
        assert_eq!(f.sequencer.state().active_pane_id, lower);
    }

    #[test]
    fn sequencer_drops_redo_branch_on_new_op() {
        let mut f = fixture();
        f.sequencer
            .dispatch(&LayoutOp::SetExpanded { expanded: true })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::Split {
                pane_id: f.pane_id.clone(),
                axis: SplitAxis::Row,
                direction: SplitDirection::After,
                new_pane_id: f.minter.next_pane(),
                new_split_id: f.minter.next_split(),
            })
            .unwrap();
        assert!(f.sequencer.undo().unwrap());
        assert!(f.sequencer.can_redo());
        f.sequencer
            .dispatch(&LayoutOp::FocusPane {
                pane_id: f.pane_id.clone(),
            })
            .unwrap();
        assert!(!f.sequencer.can_redo());
        let types: Vec<&str> = f.sequencer.ops().iter().map(|op| op.type_name()).collect();
        assert_eq!(types, vec!["setExpanded", "focusPane"]);
        assert_eq!(dock_pane_ids(f.sequencer.state()).unwrap().len(), 1);
    }

    #[test]
    fn sequencer_keeps_applied_prefix_replayable() {
        let mut f = fixture();
        let new_pane = f.minter.next_pane();
        f.sequencer
            .dispatch(&LayoutOp::SetExpanded { expanded: true })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::Split {
                pane_id: f.pane_id.clone(),
                axis: SplitAxis::Row,
                direction: SplitDirection::After,
                new_pane_id: new_pane.clone(),
                new_split_id: f.minter.next_split(),
            })
            .unwrap();
        f.sequencer
            .dispatch(&LayoutOp::MoveTab {
                tab_id: f.guide_tab_id.clone(),
                to_pane_id: new_pane,
                index: 0,
            })
            .unwrap();
        let split_id = get_split(f.sequencer.state(), &f.sequencer.state().root_id)
            .unwrap()
            .id;
        f.sequencer
            .dispatch(&LayoutOp::Resize {
                split_id,
                sizes: vec![0.7, 0.3],
            })
            .unwrap();
        f.sequencer.undo().unwrap();
        f.sequencer.undo().unwrap();
        let applied: Vec<LayoutOp> = f.sequencer.ops()[..f.sequencer.cursor()].to_vec();
        assert_eq!(replay(&f.initial, &applied).unwrap(), *f.sequencer.state());
        f.sequencer.redo().unwrap();
        let applied: Vec<LayoutOp> = f.sequencer.ops()[..f.sequencer.cursor()].to_vec();
        assert_eq!(replay(&f.initial, &applied).unwrap(), *f.sequencer.state());
    }
}
