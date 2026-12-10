use super::*;

#[test]
fn preset_draft_with_no_owner_is_adopted_not_overwritten() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state.drafts.insert("session-a".into(), "persisted a".into());
    app.session_state.drafts.insert("session-b".into(), "persisted b".into());
    app.draft = TextEdit::new("/co");
    assert!(!app.sync_draft());
    assert_eq!(app.draft.text, "/co");
    assert_eq!(app.draft_owner, "session-a");
    assert_eq!(app.draft_seen, "/co");
    app.session.id = "session-b".into();
    app.sync_draft();
    assert_eq!(app.draft.text, "persisted b");
    app.session.id = "session-a".into();
    app.sync_draft();
    assert_eq!(app.draft.text, "/co", "adopted draft survives navigation away and back");
}

#[test]
fn empty_preset_restores_the_persisted_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state.drafts.insert("session-a".into(), "persisted".into());
    assert!(app.sync_draft());
    assert_eq!(app.draft.text, "persisted");
    assert_eq!(app.draft_seen, "persisted");
}
