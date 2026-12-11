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
fn send_completes_the_first_reference_match_instead_of_sending_the_fragment() {
    let mut app = App::default();
    app.files = vec![crate::workspace_files::FileEntry {
        name: "events.log".into(),
        relative: "events.log".into(),
        dir: false,
        depth: 0,
        bytes: 12,
    }];
    app.draft = TextEdit::new("@eve");
    let mut tx = Tx::default();
    app.send(&mut tx);
    assert_eq!(app.draft.text, "@events.log ");
    assert_eq!(app.draft.pills().map(|(_, id)| id).collect::<Vec<_>>(), ["events.log"]);
}

#[test]
fn send_completes_the_first_command_match_instead_of_sending_the_fragment() {
    let mut app = App::default();
    app.commands = vec![crate::host_state::CommandInfo {
        name: "goal".into(),
        description: String::new(),
        hint: None,
    }];
    app.draft = TextEdit::new("/go");
    let mut tx = Tx::default();
    app.send(&mut tx);
    assert_eq!(app.draft.text, "/goal ");
    assert_eq!(app.commands.len(), 1, "completion keeps the inventory for the next slash draft");
    app.draft = TextEdit::new("/pla");
    app.commands.push(crate::host_state::CommandInfo {
        name: "plan".into(),
        description: String::new(),
        hint: None,
    });
    assert_eq!(
        app.matching_commands().iter().map(|command| command.name.as_str()).collect::<Vec<_>>(),
        ["plan"]
    );
    app.draft = TextEdit::new("/goal ");
    assert!(app.matching_commands().is_empty(), "completed command with trailing space shows no menu");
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
