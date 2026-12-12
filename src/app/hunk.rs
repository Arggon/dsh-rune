//! Guarded hunk apply/revert actions for the review pane.

use rune::Tx;

use crate::hunk::{HunkOp, HunkState};

use super::App;
use super::types::Overlay;

impl App {
    /// Open the confirmation dialog for one hunk (`hunk: Some`) or a whole
    /// file (`hunk: None`) apply/revert. Nothing writes before confirmation.
    pub fn open_hunk_op(&mut self, path: String, hunk: Option<usize>, op: HunkOp) {
        self.hunk_error = None;
        self.overlay = Overlay::ConfirmHunk { path, hunk, op };
    }

    /// Run the confirmed hunk operation: read the workspace file, splice in
    /// memory, write atomically, and mark the local hunk state. A refusal
    /// keeps the dialog open with the reason and writes nothing.
    pub fn confirm_hunk_op(&mut self, tx: &mut Tx) {
        let Overlay::ConfirmHunk { path, hunk, op } = &self.overlay else {
            return;
        };
        let (path, hunk, op) = (path.clone(), *hunk, *op);
        match self.perform_hunk_op(&path, hunk, op) {
            Ok(message) => {
                self.overlay = Overlay::None;
                self.hunk_error = None;
                self.notify(message, tx);
            }
            Err(error) => self.hunk_error = Some(error),
        }
    }

    fn perform_hunk_op(
        &mut self,
        path: &str,
        hunk: Option<usize>,
        op: HunkOp,
    ) -> Result<String, String> {
        let Some(file) = self
            .session
            .review
            .files
            .iter()
            .find(|file| file.path == path)
            .cloned()
        else {
            return Err(crate::t!("hunk.file_gone").to_string());
        };
        let root = self.config.workspace.clone();
        let content = crate::hunk::read_text(&root, path).map_err(|error| error.to_string())?;
        let eligible: Vec<usize> = match (hunk, op) {
            (Some(index), _) => {
                if file.hunks.get(index).is_none() {
                    return Err(crate::t!("hunk.hunk_gone").to_string());
                }
                vec![index]
            }
            (None, HunkOp::Revert) => file
                .hunks
                .iter()
                .enumerate()
                .filter(|(_, hunk)| hunk.state != HunkState::Reverted)
                .map(|(index, _)| index)
                .collect(),
            (None, HunkOp::Apply) => file
                .hunks
                .iter()
                .enumerate()
                .filter(|(_, hunk)| hunk.state == HunkState::Reverted)
                .map(|(index, _)| index)
                .collect(),
        };
        if eligible.is_empty() {
            return Err(match op {
                HunkOp::Apply => "No reverted hunks to apply".to_string(),
                HunkOp::Revert => "No hunks left to revert".to_string(),
            });
        }
        let next = match (hunk, op) {
            (Some(index), HunkOp::Apply) => crate::hunk::apply_hunk(&content, &file.hunks[index]),
            (Some(index), HunkOp::Revert) => crate::hunk::revert_hunk(&content, &file.hunks[index]),
            (None, HunkOp::Apply) => crate::hunk::apply_file(&content, &file),
            (None, HunkOp::Revert) => crate::hunk::revert_file(&content, &file),
        }
        .map_err(|error| error.to_string())?;
        crate::hunk::write_text(&root, path, &next).map_err(|error| error.to_string())?;
        if let Some(file) = self
            .session
            .review
            .files
            .iter_mut()
            .find(|file| file.path == path)
        {
            for index in &eligible {
                if let Some(hunk) = file.hunks.get_mut(*index) {
                    hunk.state = op.resulting_state();
                }
            }
        }
        let label = match hunk {
            Some(index) => format!("hunk {}", index + 1),
            None => format!("{} hunks", eligible.len()),
        };
        Ok(format!("{} {} in {path}", op.label(), label))
    }
}

#[cfg(test)]
mod tests {
    use super::super::App;
    use crate::hunk::{HunkOp, HunkState};
    use std::path::PathBuf;

    #[test]
    fn confirming_a_revert_splices_the_file_and_marks_the_hunk() {
        let dir = std::env::temp_dir().join(format!("dsh-hunk-app-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("packages/app/src")).expect("mkdir");
        std::fs::write(
            dir.join("packages/app/src/event-stream.ts"),
            "stream.onError(() => reconnect())\n}\n",
        )
        .expect("seed");
        let mut app = App::default();
        app.config.workspace = dir.clone();
        app.session.review.add_meta(&serde_json::json!({"diffs": [{
            "path": "packages/app/src/event-stream.ts",
            "oldText": "stream.onError(() => reconnect())\n}",
            "newText": "stream.onError(() => reconnect())\n  armWatchdog(stream)\n}"
        }]}));
        // The recorded change is not in the file yet; apply it, then revert it.
        app.session.review.files[0].hunks[0].state = HunkState::Pending;
        let mut tx = rune::Tx::default();
        app.open_hunk_op(
            "packages/app/src/event-stream.ts".into(),
            Some(0),
            HunkOp::Apply,
        );
        app.confirm_hunk_op(&mut tx);
        let after_apply =
            std::fs::read_to_string(dir.join("packages/app/src/event-stream.ts")).expect("read");
        assert!(after_apply.contains("armWatchdog"), "{after_apply}");
        assert_eq!(
            app.session.review.files[0].hunks[0].state,
            HunkState::Applied
        );
        assert!(app.hunk_error.is_none());
        app.open_hunk_op(
            "packages/app/src/event-stream.ts".into(),
            Some(0),
            HunkOp::Revert,
        );
        app.confirm_hunk_op(&mut tx);
        let after_revert =
            std::fs::read_to_string(dir.join("packages/app/src/event-stream.ts")).expect("read");
        assert_eq!(after_revert, "stream.onError(() => reconnect())\n}\n");
        assert_eq!(
            app.session.review.files[0].hunks[0].state,
            HunkState::Reverted
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = PathBuf::from("");
    }

    #[test]
    fn refusal_keeps_the_dialog_open_and_the_file_untouched() {
        let dir = std::env::temp_dir().join(format!("dsh-hunk-app-refuse-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("a.txt"), "present\n").expect("seed");
        let mut app = App::default();
        app.config.workspace = dir.clone();
        app.session.review.add_meta(&serde_json::json!({"diffs": [{
            "path": "a.txt", "oldText": "gone\n", "newText": "new\n"
        }]}));
        let mut tx = rune::Tx::default();
        app.open_hunk_op("a.txt".into(), Some(0), HunkOp::Revert);
        app.confirm_hunk_op(&mut tx);
        assert!(app.hunk_error.is_some(), "refusal is shown in the dialog");
        assert!(matches!(
            app.overlay,
            super::super::Overlay::ConfirmHunk { .. }
        ));
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).expect("read"),
            "present\n"
        );
        assert_eq!(
            app.session.review.files[0].hunks[0].state,
            HunkState::Pending
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
