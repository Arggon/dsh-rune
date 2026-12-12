use super::*;

#[test]
fn preset_draft_with_no_owner_is_adopted_not_overwritten() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-a".into(), "persisted a".into());
    app.session_state
        .drafts
        .insert("session-b".into(), "persisted b".into());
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
    assert_eq!(
        app.draft.text, "/co",
        "adopted draft survives navigation away and back"
    );
}

#[test]
fn send_completes_the_first_reference_match_instead_of_sending_the_fragment() {
    let mut app = App {
        files: vec![crate::workspace_files::FileEntry {
            name: "events.log".into(),
            relative: "events.log".into(),
            dir: false,
            depth: 0,
            bytes: 12,
        }],
        draft: TextEdit::new("@eve"),
        ..Default::default()
    };
    let mut tx = Tx::default();
    app.send(&mut tx);
    assert_eq!(app.draft.text, "@events.log ");
    assert_eq!(
        app.draft.pills().map(|(_, id)| id).collect::<Vec<_>>(),
        ["events.log"]
    );
}

#[test]
fn send_completes_the_first_command_match_instead_of_sending_the_fragment() {
    let mut app = App {
        commands: vec![crate::host_state::CommandInfo {
            name: "goal".into(),
            description: String::new(),
            hint: None,
        }],
        draft: TextEdit::new("/go"),
        ..Default::default()
    };
    let mut tx = Tx::default();
    app.send(&mut tx);
    assert_eq!(app.draft.text, "/goal ");
    assert_eq!(
        app.commands.len(),
        1,
        "completion keeps the inventory for the next slash draft"
    );
    app.draft = TextEdit::new("/pla");
    app.commands.push(crate::host_state::CommandInfo {
        name: "plan".into(),
        description: String::new(),
        hint: None,
    });
    assert_eq!(
        app.matching_commands()
            .iter()
            .map(|command| command.name.as_str())
            .collect::<Vec<_>>(),
        ["plan"]
    );
    app.draft = TextEdit::new("/goal ");
    assert!(
        app.matching_commands().is_empty(),
        "completed command with trailing space shows no menu"
    );
}

#[test]
fn quote_turn_inserts_the_turn_prompt_as_blockquote_into_the_current_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-b".into(), "other session draft".into());
    app.draft = TextEdit::new("before ");
    app.session.turns.push(crate::model::Turn {
        index: 1,
        status: crate::model::TurnStatus::Completed,
        prompt: Some("first line\nsecond line".into()),
        ..Default::default()
    });
    let mut tx = Tx::default();
    app.quote_turn_at(0, &mut tx);
    assert_eq!(app.draft.text, "before > first line\n> second line");
    assert_eq!(
        app.session_state
            .drafts
            .get("session-b")
            .map(String::as_str),
        Some("other session draft"),
        "another session's persisted draft is untouched"
    );
    assert!(
        !app.session_state.drafts.contains_key("session-a"),
        "the quote lands in the live draft, persisted by the next sync"
    );
}

#[test]
fn quote_turn_without_a_prompt_toasts_and_keeps_the_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.draft = TextEdit::new("keep me");
    let mut tx = Tx::default();
    app.quote_turn_at(0, &mut tx);
    assert_eq!(app.draft.text, "keep me");
    assert!(app.toast.is_some());
}

#[test]
fn empty_preset_restores_the_persisted_draft() {
    let mut app = App::default();
    app.session.id = "session-a".into();
    app.session_state
        .drafts
        .insert("session-a".into(), "persisted".into());
    assert!(app.sync_draft());
    assert_eq!(app.draft.text, "persisted");
    assert_eq!(app.draft_seen, "persisted");
}
