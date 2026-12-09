//! Application state, runtime wiring, and the view entry point.

mod actions;
mod bridge;
mod bridge_host;
mod bridge_session;
mod helpers;
mod lifecycle;
mod panels;
mod poll;
mod prompt;
mod state;
mod types;
mod workspace;

pub use state::App;
#[allow(unused_imports)]
pub use types::RuntimeConfig;
pub use types::{
    ApprovalRequest, ConnectorAuth, ConnectorTransport, ExtensionsTab, FileAttachment, FilePreview,
    ImageAttachment, InspectorTab, Overlay, Question, QuestionOption, QuestionRequest, ReviewTab,
    RuntimePhase, RuntimePresentation, SessionTab, SettingsTab, View, runtime_presentation,
};

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::helpers::base64_encode;
    use super::{App, Overlay, SettingsTab, View};

    #[test]
    fn starting_in_a_workspace_sets_the_session_directory() {
        let mut app = App::default();
        app.workspaces = vec![crate::dsh_state::Workspace {
            id: "ws-1".into(),
            title: "lumen".into(),
            path: "/work/lumen".into(),
            session_ids: Vec::new(),
            is_default: false,
        }];
        app.start_in_workspace(0);
        assert_eq!(app.view, View::Session);
        assert_eq!(app.config.workspace, PathBuf::from("/work/lumen"));
        assert_eq!(app.session.workspace, "/work/lumen");
        assert_eq!(app.pending_cwd.as_deref(), Some("/work/lumen"));
    }

    #[test]
    fn open_settings_sets_the_tab_and_overlay_together() {
        let mut app = App::default();
        app.open_settings(SettingsTab::Runtime);
        assert_eq!(app.settings_tab, SettingsTab::Runtime);
        assert!(matches!(app.overlay, Overlay::Settings));
        app.open_settings(SettingsTab::Permissions);
        assert_eq!(app.settings_tab, SettingsTab::Permissions);
        assert!(matches!(app.overlay, Overlay::Settings));
    }

    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello\n"), "aGVsbG8K");
    }
}
