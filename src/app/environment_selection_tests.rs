use rune::Tx;
use serde_json::{Value, json};

use super::*;
use crate::app::environment_selection::{
    parse_environment_listing, parse_environment_selection, parse_environment_state,
};

fn state_fixture() -> Value {
    json!({
        "hosts": [
            {"handle": "ssh-box", "displayName": "Build box"},
            {"handle": "dev-decker", "displayName": "Dev decker"},
        ],
        "selection": {"host": "ssh-box", "cwd": "/srv/app"},
        "startDirectory": "/work/lumen",
    })
}

fn listing_fixture() -> Value {
    json!({
        "path": "/srv/app",
        "root": "/",
        "crumbs": [
            {"name": "/", "path": "/", "hidden": false},
            {"name": "srv", "path": "/srv", "hidden": false},
        ],
        "directories": [
            {"name": "src", "path": "/srv/app/src", "hidden": false},
            {"name": ".cache", "path": "/srv/app/.cache", "hidden": true},
        ],
        "truncated": false,
    })
}

#[test]
fn parse_state_listing_and_selection_fixtures() {
    let state = parse_environment_state(&state_fixture()).expect("state");
    assert_eq!(state.hosts.len(), 2);
    assert_eq!(state.hosts[0].handle, "ssh-box");
    assert_eq!(state.hosts[0].display_name, "Build box");
    assert_eq!(
        state.selection,
        Some(EnvironmentSelection {
            host: "ssh-box".into(),
            cwd: "/srv/app".into(),
        })
    );
    assert_eq!(state.start_directory, "/work/lumen");
    assert!(parse_environment_state(&json!({})).is_none());
    assert!(parse_environment_state(&json!({"hosts": "nope"})).is_none());

    let listing = parse_environment_listing(&listing_fixture()).expect("listing");
    assert_eq!(listing.path, "/srv/app");
    assert_eq!(listing.root, "/");
    assert_eq!(listing.crumbs.len(), 2);
    assert_eq!(listing.directories.len(), 2);
    assert!(listing.directories[1].hidden);
    assert!(!listing.truncated);
    assert!(parse_environment_listing(&json!({})).is_none());

    let selection =
        parse_environment_selection(&json!({"host": "h1", "cwd": "/x"})).expect("selection");
    assert_eq!(selection.host, "h1");
    assert!(parse_environment_selection(&json!({"host": "h1"})).is_none());
}

#[test]
fn chip_hidden_when_empty_and_no_selection() {
    let mut app = App::default();
    assert!(!app.environment_chip_visible(), "no state yet: hidden");
    app.environment_store.state = Some(EnvironmentState::default());
    assert!(
        !app.environment_chip_visible(),
        "empty hosts, no selection: hidden"
    );
    app.environment_store.state = Some(EnvironmentState {
        hosts: vec![EnvironmentHost {
            handle: "ssh-box".into(),
            display_name: "Build box".into(),
        }],
        selection: None,
        start_directory: "/work".into(),
    });
    assert!(app.environment_chip_visible());
    assert_eq!(app.environment_chip_label(), "Build box");
    app.environment_store.state = Some(EnvironmentState {
        hosts: Vec::new(),
        selection: Some(EnvironmentSelection {
            host: "ssh-box".into(),
            cwd: "/srv/app".into(),
        }),
        start_directory: "/work".into(),
    });
    assert!(
        app.environment_chip_visible(),
        "selection alone keeps chip visible"
    );
    assert_eq!(app.environment_chip_label(), "ssh-box");
}

#[test]
fn pending_apply_dispatches_after_first_prompt_success() {
    struct RecordingBackend {
        sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>,
    }
    impl crate::runtime::backend::Backend for RecordingBackend {
        fn dispatch(&self, id: u64, method: &str, params: Value) {
            self.sent
                .lock()
                .expect("recording lock")
                .push((id, method.to_string(), params));
        }
        fn respond(&self, _id: crate::runtime::RpcId, _result: Value) {}
        fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}
        fn shutdown(&self, _id: u64) {}
    }
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.session.id = "s1".into();
    let mut tx = Tx::default();
    // Blank session: queue instead of dispatching (host cannot resolve
    // a locally minted id until a prompt materializes it).
    app.select_environment("ssh-box", "/srv/app", &mut tx);
    assert_eq!(
        app.environment_store.pending_apply,
        Some(EnvironmentSelection {
            host: "ssh-box".into(),
            cwd: "/srv/app".into(),
        })
    );
    assert!(sent.lock().expect("recording lock").is_empty());
    // First prompt succeeds: apply now, exactly one dispatch.
    app.apply_pending_environment_selection(&mut tx);
    let frames = sent.lock().expect("recording lock");
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].1, "environmentOption/setSelection");
    assert_eq!(frames[0].2["sessionId"], "s1");
    assert_eq!(frames[0].2["handle"], "ssh-box");
    assert_eq!(frames[0].2["cwd"], "/srv/app");
    drop(frames);
    assert!(app.environment_store.pending_apply.is_none());
    // Fold the committed selection.
    let set_id = app.environment_store.set_request.expect("set id");
    app.fold_environment_response(
        set_id,
        Ok(json!({"host": "ssh-box", "cwd": "/srv/app"})),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(
        app.environment_store.pending_selection,
        Some(EnvironmentSelection {
            host: "ssh-box".into(),
            cwd: "/srv/app".into(),
        })
    );
    // Foreign ids pass through untouched.
    assert!(
        app.fold_environment_response(999, Ok(json!({})), &mut tx)
            .is_err()
    );
}

#[test]
fn blank_session_selection_queues_without_dispatch() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.session.id = "fresh".into();
    // No bridge: dispatch would fail typed; queueing must not error.
    app.select_environment("ssh-box", "/srv/app", &mut tx);
    assert!(app.environment_store.pending_apply.is_some());
    assert!(app.environment_store.error.is_none());
    assert!(app.environment_store.set_request.is_none());
}

#[test]
fn fold_state_error_marks_unavailable_and_hides_chip() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.environment_store.state_request = Some(42);
    app.fold_environment_response(
        42,
        Err(crate::runtime::RpcError::local("host secret failure")),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.environment_store.status, EnvironmentStatus::Unavailable);
    assert!(app.environment_store.state.is_none());
    assert!(!app.environment_chip_visible());
}

type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

fn recording_app() -> (App, SentFrames) {
    struct RecordingBackend {
        sent: std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>,
    }
    impl crate::runtime::backend::Backend for RecordingBackend {
        fn dispatch(&self, id: u64, method: &str, params: Value) {
            self.sent
                .lock()
                .expect("recording lock")
                .push((id, method.to_string(), params));
        }
        fn respond(&self, _id: crate::runtime::RpcId, _result: Value) {}
        fn initialize(&self, _id: u64, _approval_requests: bool, _user_questions: bool) {}
        fn shutdown(&self, _id: u64) {}
    }
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge =
        crate::runtime::Bridge::from_backend(Box::new(RecordingBackend { sent: sent.clone() }), rx);
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.session.id = "s1".into();
    (app, sent)
}

#[test]
fn browser_navigation_targets_crumbs_and_descend() {
    let (mut app, sent) = recording_app();
    let mut tx = Tx::default();
    app.environment_store.selected_handle = Some("ssh-box".into());
    // Crumb click: refetch that crumb's path, sync the draft.
    let listing = parse_environment_listing(&listing_fixture()).expect("listing");
    let root_crumb = listing.crumbs[0].clone();
    app.navigate_environment_to(&root_crumb.path, &mut tx);
    {
        let frames = sent.lock().expect("recording lock");
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].1, "environmentOption/listDirectories");
        assert_eq!(frames[0].2["handle"], "ssh-box");
        assert_eq!(frames[0].2["path"], "/");
        assert_eq!(app.environment_store.browse_path, "/");
        assert_eq!(app.environment_store.cwd_draft.text, "/");
    }
    // Descend: a child row path refetches too.
    let list_id = app.environment_store.list_request.expect("list id");
    app.fold_environment_response(list_id, Ok(listing_fixture()), &mut tx)
        .expect("handled");
    assert_eq!(app.environment_store.browse_path, "/srv/app");
    assert_eq!(app.environment_store.cwd_draft.text, "/srv/app");
    app.navigate_environment_to("/srv/app/src", &mut tx);
    {
        let frames = sent.lock().expect("recording lock");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1].2["path"], "/srv/app/src");
    }
    // Truncated flag propagates from the listing through the fold.
    let mut truncated = listing_fixture();
    truncated["truncated"] = json!(true);
    assert!(
        parse_environment_listing(&truncated)
            .expect("listing")
            .truncated
    );
}

#[test]
fn up_on_not_a_directory_navigates_to_parent_and_disables_at_root() {
    let (mut app, sent) = recording_app();
    let mut tx = Tx::default();
    app.environment_store.selected_handle = Some("ssh-box".into());
    app.list_environment_directories("ssh-box", "/srv/app/missing", &mut tx);
    let list_id = app.environment_store.list_request.expect("list id");
    let mut error = crate::runtime::RpcError::local("missing");
    error.data = Some(json!({
        "remoteCode": "environmentOption/not-a-directory",
        "path": "/srv/app/missing",
        "parent": "/srv/app",
    }));
    app.fold_environment_response(list_id, Err(error), &mut tx)
        .expect("handled");
    assert_eq!(
        app.environment_store.list_error_parent,
        Some(Some("/srv/app".to_string()))
    );
    app.navigate_environment_up(&mut tx);
    {
        let frames = sent.lock().expect("recording lock");
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1].1, "environmentOption/listDirectories");
        assert_eq!(frames[1].2["path"], "/srv/app");
    }
    // Root: parent null keeps Some(None); Up is a no-op.
    let up_id = app.environment_store.list_request.expect("list id");
    let mut root_error = crate::runtime::RpcError::local("root missing");
    root_error.data = Some(json!({
        "remoteCode": "environmentOption/not-a-directory",
        "path": "/",
        "parent": Value::Null,
    }));
    app.fold_environment_response(up_id, Err(root_error), &mut tx)
        .expect("handled");
    assert_eq!(app.environment_store.list_error_parent, Some(None));
    let before = sent.lock().expect("recording lock").len();
    app.navigate_environment_up(&mut tx);
    assert_eq!(sent.lock().expect("recording lock").len(), before);
}

#[test]
fn use_this_directory_commits_browsed_listing_path() {
    let (mut app, sent) = recording_app();
    let mut tx = Tx::default();
    app.environment_store.status = EnvironmentStatus::Ready;
    app.environment_store.selected_handle = Some("ssh-box".into());
    app.environment_store.listing =
        Some(parse_environment_listing(&listing_fixture()).expect("listing"));
    app.environment_store.browse_path = "/srv/app".into();
    app.use_current_environment_directory(&mut tx);
    let frames = sent.lock().expect("recording lock");
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].1, "environmentOption/setSelection");
    assert_eq!(frames[0].2["sessionId"], "s1");
    assert_eq!(frames[0].2["handle"], "ssh-box");
    assert_eq!(frames[0].2["cwd"], "/srv/app");
}

#[test]
fn dialog_open_resets_browsing_to_selection_or_start_directory() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.environment_store.state = Some(parse_environment_state(&state_fixture()).expect("state"));
    app.environment_store.browse_path = "/somewhere/else".into();
    app.open_environment_menu(&mut tx);
    // Committed selection (ssh-box → /srv/app) anchors browsing.
    assert_eq!(app.environment_store.browse_path, "/srv/app");
    assert_eq!(app.environment_store.cwd_draft.text, "/srv/app");
    // Without a selection the start directory is the Web fallback.
    let mut state_value = state_fixture();
    state_value["selection"] = Value::Null;
    app.environment_store.state = Some(parse_environment_state(&state_value).expect("state"));
    app.environment_store.selected_handle = None;
    app.environment_store.browse_path = "/stale".into();
    app.open_environment_menu(&mut tx);
    assert_eq!(app.environment_store.browse_path, "/work/lumen");
    assert_eq!(
        initial_browse_path(
            app.environment_store.state.as_ref().expect("state"),
            "dev-decker"
        ),
        "/work/lumen"
    );
}

#[test]
#[ignore = "requires a manually started dsh web fixture with the tool-environment bundles and a second registered environment (see doc comment)"]
fn ignore_fixture_environment_set_selection_on_created_session() {
    // Live verification needs a manually started `dsh web` host (see
    // `src/runtime/remote/fixture_tests.rs` module docs) with the
    // tool-environment + client-ui-environment bundles mounted and a
    // second execution environment registered. The host `session`
    // lookup resumes a stored session or fails `session/not-found`
    // for unknown ids (`packages/api/session-controller/src/agent.ts`
    // `resolve`), so `setSelection` on a created-but-idle session is
    // expected to succeed (the record exists after `session/create`),
    // while a locally minted id with no host record must fail until
    // the first prompt materializes it. This ignored test documents
    // that prerequisite; it performs no assertions without the
    // fixture env.
    let _ = state_fixture();
}

#[test]
fn hero_hidden_when_hosts_empty_and_visible_while_unknown() {
    let mut app = App::default();
    // Unknown with no state: the hero chip is the fetch entry point.
    assert!(app.environment_hero_visible(), "unknown: hero shown");
    assert!(!app.environment_chip_visible(), "composer chip still gated");
    // Known-empty: hero hides like the composer chip.
    app.environment_store.state = Some(EnvironmentState::default());
    app.environment_store.status = EnvironmentStatus::Ready;
    assert!(!app.environment_hero_visible(), "known empty: hero hidden");
    // Hosts present: hero shows.
    app.environment_store.state = Some(EnvironmentState {
        hosts: vec![EnvironmentHost {
            handle: "ssh-box".into(),
            display_name: "Build box".into(),
        }],
        selection: None,
        start_directory: "/work".into(),
    });
    assert!(app.environment_hero_visible());
    // A hero-queued pick keeps every mount visible even with no hosts.
    app.environment_store.state = Some(EnvironmentState::default());
    app.environment_store.pending_for_next = Some(EnvironmentSelection {
        host: "ssh-box".into(),
        cwd: "/srv/app".into(),
    });
    assert!(app.environment_chip_visible(), "pending keeps chip");
    assert!(app.environment_hero_visible(), "pending keeps hero");
    assert_eq!(app.environment_chip_label(), "ssh-box");
}

#[test]
fn hero_open_mints_session_id_so_state_can_be_fetched() {
    let mut app = App::default();
    let mut tx = Tx::default();
    assert!(app.session.id.is_empty());
    app.toggle_environment_menu_at(&mut tx, ENVIRONMENT_HERO_ANCHOR);
    assert!(!app.session.id.is_empty(), "hero open mints an id");
    assert_eq!(app.environment_store.menu_anchor, ENVIRONMENT_HERO_ANCHOR);
    assert!(matches!(
        app.overlay,
        super::super::types::Overlay::EnvironmentMenu
    ));
    // Re-pressing the same mount closes; another mount re-anchors.
    app.toggle_environment_menu_at(&mut tx, ENVIRONMENT_HERO_ANCHOR);
    assert!(matches!(app.overlay, super::super::types::Overlay::None));
    app.toggle_environment_menu_at(&mut tx, ENVIRONMENT_PANEL_ANCHOR);
    assert_eq!(app.environment_store.menu_anchor, ENVIRONMENT_PANEL_ANCHOR);
}

#[test]
fn hero_pick_transfers_to_new_session_and_applies_after_first_prompt() {
    let (mut app, sent) = recording_app();
    let mut tx = Tx::default();
    app.session.id = String::new();
    app.environment_store.state = Some(parse_environment_state(&state_fixture()).expect("state"));
    app.environment_store.status = EnvironmentStatus::Unknown;
    // Hero open + pick queues for the next session, never dispatches.
    app.open_environment_menu_at(&mut tx, ENVIRONMENT_HERO_ANCHOR);
    assert!(!app.session.id.is_empty());
    app.select_environment("ssh-box", "/srv/app", &mut tx);
    assert_eq!(
        app.environment_store.pending_for_next,
        Some(EnvironmentSelection {
            host: "ssh-box".into(),
            cwd: "/srv/app".into(),
        })
    );
    {
        // Only the open-time state fetch went out, no setSelection yet.
        let frames = sent.lock().expect("recording lock");
        assert!(
            frames
                .iter()
                .all(|frame| frame.1 != "environmentOption/setSelection"),
            "queued hero pick must not dispatch early: {:?}",
            *frames
        );
    }
    // New-session creation (empty id seam) transfers the pick.
    app.reset_environment_for_session("");
    assert_eq!(
        app.environment_store.pending_apply,
        Some(EnvironmentSelection {
            host: "ssh-box".into(),
            cwd: "/srv/app".into(),
        })
    );
    assert!(app.environment_store.pending_for_next.is_none());
    // First prompt success drains it through the existing apply fold.
    app.apply_pending_environment_selection(&mut tx);
    {
        let frames = sent.lock().expect("recording lock");
        let sets: Vec<_> = frames
            .iter()
            .filter(|frame| frame.1 == "environmentOption/setSelection")
            .collect();
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].2["handle"], "ssh-box");
        assert_eq!(sets[0].2["cwd"], "/srv/app");
    }
    assert!(app.environment_store.pending_apply.is_none());
}

#[test]
fn hero_pick_drains_directly_when_session_never_resets() {
    let (mut app, sent) = recording_app();
    let mut tx = Tx::default();
    app.session.id = String::new();
    app.open_environment_menu_at(&mut tx, ENVIRONMENT_HERO_ANCHOR);
    app.select_environment("ssh-box", "/srv/app", &mut tx);
    assert!(app.environment_store.pending_for_next.is_some());
    // First prompt on the same (minted) session drains the hero queue.
    app.apply_pending_environment_selection(&mut tx);
    let frames = sent.lock().expect("recording lock");
    let sets: Vec<_> = frames
        .iter()
        .filter(|frame| frame.1 == "environmentOption/setSelection")
        .collect();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].2["sessionId"], app.session.id.as_str());
    drop(frames);
    assert!(app.environment_store.pending_for_next.is_none());
}

#[test]
fn hero_pick_dropped_when_opening_existing_session() {
    let mut app = App::default();
    app.environment_store.pending_for_next = Some(EnvironmentSelection {
        host: "ssh-box".into(),
        cwd: "/srv/app".into(),
    });
    app.reset_environment_for_session("existing-session");
    assert!(app.environment_store.pending_for_next.is_none());
    assert!(app.environment_store.pending_apply.is_none());
}

#[test]
fn panel_value_derives_from_committed_pending_and_local() {
    let mut app = App::default();
    // No hosts, no selection: local copy, effective selection empty.
    assert_eq!(
        app.environment_panel_value(),
        crate::t!("dialogs.environment.use_local")
    );
    assert!(app.environment_effective_selection().is_none());
    // Committed selection: "displayName · cwd".
    app.environment_store.state = Some(parse_environment_state(&state_fixture()).expect("state"));
    assert_eq!(app.environment_panel_value(), "Build box · /srv/app");
    // Hero-queued pick wins over the committed one when state is empty,
    // and resolves the display name through known hosts.
    app.environment_store.state = Some(EnvironmentState {
        hosts: vec![EnvironmentHost {
            handle: "ssh-box".into(),
            display_name: "Build box".into(),
        }],
        selection: None,
        start_directory: "/work".into(),
    });
    app.environment_store.pending_for_next = Some(EnvironmentSelection {
        host: "ssh-box".into(),
        cwd: "/srv/queued".into(),
    });
    assert_eq!(app.environment_panel_value(), "Build box · /srv/queued");
    // Unknown host handle falls back to the handle in both derivations.
    app.environment_store.pending_for_next = Some(EnvironmentSelection {
        host: "ghost-host".into(),
        cwd: "/nowhere".into(),
    });
    assert_eq!(app.environment_panel_value(), "ghost-host · /nowhere");
    assert_eq!(app.environment_chip_label(), "ghost-host");
    // Clear drops every queued slot.
    let mut tx = Tx::default();
    app.clear_environment_selection(&mut tx);
    assert!(app.environment_store.pending_for_next.is_none());
    assert!(app.environment_store.pending_apply.is_none());
    assert_eq!(
        app.environment_panel_value(),
        crate::t!("dialogs.environment.use_local")
    );
}
