//! Confirm workspace removal from the registry.

use rune::Tx;

use super::App;
use super::Overlay;

impl App {
    /// Delete the workspace named by the open confirmation, then close it.
    ///
    /// Does nothing when the DeleteWorkspace overlay is not open.
    /// The workspace files on disk are not deleted.
    pub fn confirm_delete_workspace(&mut self, tx: &mut Tx) {
        let Overlay::DeleteWorkspace { id, .. } = &self.overlay else {
            return;
        };
        let id = id.clone();
        self.delete_workspace(&id, tx);
        self.overlay = Overlay::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_delete_workspace_clears_overlay() {
        let mut app = App {
            overlay: Overlay::DeleteWorkspace {
                id: "qa-nonexistent-workspace".into(),
                title: "qa-nonexistent-workspace".into(),
            },
            ..App::default()
        };
        let mut tx = Tx::default();
        app.confirm_delete_workspace(&mut tx);
        assert!(
            matches!(app.overlay, Overlay::None),
            "confirm closes the dialog"
        );
    }

    #[test]
    fn confirm_delete_workspace_is_noop_without_the_overlay() {
        let mut app = App {
            overlay: Overlay::Settings,
            ..App::default()
        };
        let mut tx = Tx::default();
        app.confirm_delete_workspace(&mut tx);
        assert!(
            matches!(app.overlay, Overlay::Settings),
            "an unrelated overlay is left untouched"
        );
    }
}
