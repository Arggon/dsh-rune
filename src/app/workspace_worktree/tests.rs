use super::*;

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

type SentFrames = std::sync::Arc<std::sync::Mutex<Vec<(u64, String, Value)>>>;

fn app_with_workspace(id: &str, path: &str) -> App {
    App {
        workspaces: vec![crate::dsh_state::Workspace {
            id: id.to_string(),
            title: "demo".to_string(),
            path: path.to_string(),
            session_ids: Vec::new(),
            is_default: false,
        }],
        ..App::default()
    }
}

/// A recording-bridge app in remote mode: ready runtime, active
/// session `s1`, and an active remote profile matching the attached
/// origin (so `remote_origin()` reads Some).
fn app_with_recording_bridge() -> (App, SentFrames) {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge =
        crate::runtime::Bridge::from_backend(Box::new(RecordingBackend { sent: sent.clone() }), rx);
    let mut app = App {
        workspaces: vec![crate::dsh_state::Workspace {
            id: "ws-1".to_string(),
            title: "demo".to_string(),
            path: "/repo".to_string(),
            session_ids: Vec::new(),
            is_default: false,
        }],
        bridge: Some(bridge),
        phase: super::super::types::RuntimePhase::Ready,
        remote_origin: Some("http://127.0.0.1:8787".to_string()),
        remote_doc: crate::remote_profile::ProfileDocument {
            version: 1,
            profiles: vec![crate::remote_profile::RemoteProfile {
                id: "profile-1".to_string(),
                name: "test host".to_string(),
                origin: "http://127.0.0.1:8787".to_string(),
                cookie_pair: "dsh_session=x".to_string(),
            }],
            active_id: Some("profile-1".to_string()),
        },
        ..Default::default()
    };
    app.session = crate::model::Session::new("s1", "/repo");
    (app, sent)
}

fn sent_methods(sent: &SentFrames) -> Vec<String> {
    sent.lock()
        .expect("recording lock")
        .iter()
        .map(|(_, method, _)| method.clone())
        .collect()
}

fn unavailable_error(code: &str) -> crate::runtime::RpcError {
    crate::runtime::RpcError {
        code: None,
        message: format!("{code}: unknown namespace"),
        data: Some(serde_json::json!({ "remoteCode": code })),
    }
}

fn operation_failed_error(prefix: &str) -> crate::runtime::RpcError {
    crate::runtime::RpcError {
        code: None,
        message: format!("worktrees/operation-failed: {prefix}: branch already exists"),
        data: Some(serde_json::json!({ "remoteCode": "worktrees/operation-failed" })),
    }
}

#[test]
fn unavailable_classification_matches_the_forge_twin_rules() {
    // Absent namespace / gateway unavailable classes fall back.
    assert!(worktree_remote_unavailable(&unavailable_error(
        "worktrees/unknown"
    )));
    assert!(worktree_remote_unavailable(&crate::runtime::RpcError {
        code: None,
        message: "worktrees/createRemote is not available over a gateway connection".into(),
        data: Some(serde_json::json!({ "remoteUnsupported": "worktrees/createRemote" })),
    }));
    assert!(worktree_remote_unavailable(&crate::runtime::RpcError {
        code: None,
        message: "gateway HTTP status 503".into(),
        data: Some(serde_json::json!({ "remoteCode": "gateway/http-503" })),
    }));
    assert!(worktree_remote_unavailable(
        &crate::runtime::RpcError::local("worktrees/createRemote: unknown namespace",)
    ));
    // Concrete Host refusals never fall back, whatever else the
    // message mentions.
    assert!(!worktree_remote_unavailable(&operation_failed_error(
        "WORKTREE_ALREADY_EXISTS"
    )));
    assert!(!worktree_remote_unavailable(&crate::runtime::RpcError {
        code: None,
        message: "worktrees/session-not-loaded: The Session is not loaded".into(),
        data: Some(serde_json::json!({ "remoteCode": "worktrees/session-not-loaded" })),
    }));
    assert!(!worktree_remote_unavailable(
        &crate::runtime::RpcError::local(
            "WORKTREE_ALREADY_EXISTS: worktree branch already exists: fx",
        )
    ));
    assert_eq!(
        worktree_error_prefix("WORKTREE_NOT_FOUND: no such worktree"),
        Some("WORKTREE_NOT_FOUND")
    );
    assert_eq!(worktree_error_prefix("worktrees/operation-failed: x"), None);
}

#[test]
fn host_create_dispatches_first_and_the_response_switches_the_session() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    // Seeded checkout row: registration already stands, so the fold
    // reaches the store-free path only (no DSH_HOME writes in tests).
    app.workspaces.push(crate::dsh_state::Workspace {
        id: "ws-wt".to_string(),
        title: "fx".to_string(),
        path: "/repo/.agents/worktrees/fx".to_string(),
        session_ids: Vec::new(),
        is_default: false,
    });
    let op = WorktreeRemoteOp::Create {
        session_id: "s1".to_string(),
        repo_root: PathBuf::from("/repo"),
        name: "fx".to_string(),
        new_branch: true,
    };
    let request =
        app.bridge
            .as_ref()
            .expect("bridge")
            .worktree_create("s1", Some("fx"), None, None);
    app.worktree_remote_request = Some((request, op));
    assert_eq!(sent_methods(&sent), ["worktrees/createRemote"]);
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({ "sessionId": "s1", "name": "fx" })
    );
    let mut tx = Tx::default();
    app.fold_worktree_remote_response(
        request,
        Ok(serde_json::json!({
            "path": "/repo/.agents/worktrees/fx",
            "branch": "fx",
            "baseCommit": "abc123",
            "repositoryRoot": "/repo",
        })),
        &mut tx,
    )
    .expect("create folded");
    assert_eq!(app.worktree_remote_request, None);
    assert_eq!(
        app.pending_cwd.as_deref(),
        Some("/repo/.agents/worktrees/fx")
    );
    assert_eq!(app.session.workspace, "/repo/.agents/worktrees/fx");
    // The log record folds via follow; the response fold never
    // appends to the read model itself.
    assert!(app.session.worktree_creations.is_empty());
    // A foreign id passes through untouched.
    app.worktree_remote_request = Some((
        99,
        WorktreeRemoteOp::Create {
            session_id: "s1".to_string(),
            repo_root: PathBuf::from("/repo"),
            name: "fx".to_string(),
            new_branch: true,
        },
    ));
    let foreign = app.fold_worktree_remote_response(100, Ok(serde_json::json!({})), &mut tx);
    assert!(foreign.is_err(), "unknown ids stay for later handlers");
    assert_eq!(
        app.worktree_remote_request.as_ref().map(|(id, _)| *id),
        Some(99)
    );
}

#[test]
fn unavailable_falls_back_once_to_the_local_create() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    // A non-repository root: the one local fallback answers its own
    // git failure — proving the local op ran (and only once: no
    // second Host dispatch, no pending op afterwards).
    let op = WorktreeRemoteOp::Create {
        session_id: "s1".to_string(),
        repo_root: PathBuf::from("/definitely/not/a/git/repo"),
        name: "fx".to_string(),
        new_branch: true,
    };
    let request =
        app.bridge
            .as_ref()
            .expect("bridge")
            .worktree_create("s1", Some("fx"), None, None);
    app.worktree_remote_request = Some((request, op));
    let before = sent_methods(&sent).len();
    let mut tx = Tx::default();
    app.fold_worktree_remote_response(
        request,
        Err(unavailable_error("worktrees/unknown")),
        &mut tx,
    )
    .expect("unavailable folded");
    assert_eq!(app.worktree_remote_request, None);
    assert_eq!(
        sent_methods(&sent).len(),
        before,
        "the fallback never redispatches to the Host"
    );
    assert_eq!(
        app.workspaces.len(),
        1,
        "the local failure registered nothing"
    );
    assert!(
        app.pending_cwd.is_none(),
        "the local failure switched nothing"
    );
}

#[test]
fn concrete_worktree_refusal_never_falls_back_and_never_touches_local_git() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    let op = WorktreeRemoteOp::Create {
        session_id: "s1".to_string(),
        repo_root: PathBuf::from("/repo"),
        name: "fx".to_string(),
        new_branch: true,
    };
    let request =
        app.bridge
            .as_ref()
            .expect("bridge")
            .worktree_create("s1", Some("fx"), None, None);
    app.worktree_remote_request = Some((request, op));
    let before = sent_methods(&sent).len();
    let mut tx = Tx::default();
    app.fold_worktree_remote_response(
        request,
        Err(operation_failed_error("WORKTREE_ALREADY_EXISTS")),
        &mut tx,
    )
    .expect("refusal folded");
    assert_eq!(sent_methods(&sent).len(), before, "no Host redispatch");
    assert_eq!(app.worktree_remote_request, None);
    assert_eq!(app.workspaces.len(), 1, "no local create ran");
    assert!(app.pending_cwd.is_none(), "no switch happened");
    assert!(
        app.toast
            .as_ref()
            .is_some_and(|(message, _)| message.contains("WORKTREE_ALREADY_EXISTS")),
        "typed toast carries the Host prefix, got {:?}",
        app.toast
    );
}

#[test]
fn host_restore_success_forgets_the_local_record_without_moving_cwd() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, _sent) = app_with_recording_bridge();
    app.workspaces.push(crate::dsh_state::Workspace {
        id: "ws-wt".to_string(),
        title: "fx".to_string(),
        path: "/repo/.agents/worktrees/fx".to_string(),
        session_ids: Vec::new(),
        is_default: false,
    });
    let record = crate::session_state::RemovedWorktree {
        path: PathBuf::from("/repo/.agents/worktrees/fx"),
        branch: "fx".to_string(),
        head: String::new(),
        repo_root: PathBuf::from("/repo"),
    };
    let mut record = record;
    record.head = "a".repeat(40);
    app.session_state.record_removed_worktree(record.clone());
    let op = WorktreeRemoteOp::Restore {
        session_id: "s1".to_string(),
        record: record.clone(),
        base_commit: "a".repeat(40),
    };
    let request = app.bridge.as_ref().expect("bridge").worktree_restore(
        "s1",
        "/repo/.agents/worktrees/fx",
        "fx",
        &"a".repeat(40),
        "/repo",
    );
    app.worktree_remote_request = Some((request, op));
    let mut tx = Tx::default();
    app.fold_worktree_remote_response(
        request,
        Ok(serde_json::json!({
            "path": "/repo/.agents/worktrees/fx",
            "branchRecreated": false,
        })),
        &mut tx,
    )
    .expect("restore folded");
    assert!(
        app.session_state.removed_worktrees.is_empty(),
        "host success forgets the local record"
    );
    assert!(app.pending_cwd.is_none(), "restore never moves caller cwd");
    assert_eq!(app.session.workspace, "/repo");
}

#[test]
fn remote_gate_needs_bridge_ready_session_and_origin() {
    let (mut app, _sent) = app_with_recording_bridge();
    assert_eq!(app.worktree_remote_dispatchable().as_deref(), Some("s1"));
    // No active session id: local only.
    app.session.id = String::new();
    assert_eq!(app.worktree_remote_dispatchable(), None);
    // Not ready: local only.
    app.session.id = "s1".to_string();
    app.phase = super::super::types::RuntimePhase::Idle;
    assert_eq!(app.worktree_remote_dispatchable(), None);
    // Local mode (no attached origin / no matching profile): local only.
    app.phase = super::super::types::RuntimePhase::Ready;
    app.remote_origin = None;
    assert_eq!(app.worktree_remote_dispatchable(), None);
}

#[test]
fn create_worktree_refuses_a_non_repository_without_touching_the_draft() {
    // The harness session exports TMPDIR inside this worktree (the /tmp-quota
    // workaround), so temp_dir() can land inside a repository and git discovery
    // would find it. The fixture needs a genuinely repo-free root: prefer the
    // system /tmp when the session TMPDIR resolves into a checkout.
    let tmp_root = if crate::workspace_files::repo_toplevel(&std::env::temp_dir()).is_some()
        && std::path::Path::new("/tmp").exists()
    {
        std::path::PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    };
    let dir = tmp_root.join(format!("dsh-rune-wt-norepo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut app = app_with_workspace("ws-1", dir.to_str().expect("utf8 path"));
    app.draft = rune::TextEdit::new("keep me");
    let mut tx = Tx::default();
    app.create_worktree_for(dir.to_str().expect("utf8 path"), &mut tx);
    assert_eq!(app.draft.text, "keep me", "draft must stay untouched");
    assert_eq!(app.workspaces.len(), 1, "no workspace may be registered");
    assert!(app.pending_cwd.is_none(), "cwd must not move");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn switch_only_happens_with_a_live_session() {
    let mut app = App::default();
    let before = app.session.workspace.clone();
    app.switch_session_to_worktree(Path::new("/repo/.agents/worktrees/fx"));
    assert!(app.pending_cwd.is_none(), "no session, no switch");
    assert_eq!(app.session.workspace, before, "no session, workspace stays");

    app.session.id = "session-1".to_string();
    app.switch_session_to_worktree(Path::new("/repo/.agents/worktrees/fx"));
    assert_eq!(
        app.pending_cwd.as_deref(),
        Some("/repo/.agents/worktrees/fx")
    );
    assert_eq!(app.session.workspace, "/repo/.agents/worktrees/fx");
}

#[test]
fn remove_refuses_a_path_outside_the_pool() {
    let mut app = app_with_workspace("ws-1", "/repo");
    let mut tx = Tx::default();
    app.remove_worktree_path(Path::new("/elsewhere/wt"), "fx", &mut tx);
    assert_eq!(app.workspaces.len(), 1);
}

#[test]
fn registration_deduplicates_by_canonical_path() {
    // Seeded row already names the checkout: registration is a no-op
    // and never reaches the store.
    let mut app = app_with_workspace("ws-1", "/repo/.agents/worktrees/fx");
    app.register_worktree_workspace(Path::new("/repo/.agents/worktrees/fx"));
    assert_eq!(app.workspaces.len(), 1);
}

#[test]
fn restore_keeps_record_and_cwd_on_failure() {
    let mut app = app_with_workspace("ws-1", "/repo");
    app.session.id = "session-1".to_string();
    let before = app.session.workspace.clone();
    let record = crate::session_state::RemovedWorktree {
        path: PathBuf::from("/repo/.agents/worktrees/fx"),
        branch: "fx".to_string(),
        head: "abc".to_string(),
        repo_root: PathBuf::from("/repo"),
    };
    app.session_state.record_removed_worktree(record.clone());
    let mut tx = Tx::default();
    app.restore_worktree_path(&record, &mut tx);
    assert_eq!(
        app.session_state.removed_worktrees.len(),
        1,
        "record kept for retry"
    );
    assert!(app.pending_cwd.is_none(), "restore never moves caller cwd");
    assert_eq!(app.session.workspace, before);
}

#[test]
fn host_read_model_exposes_folded_creations_and_entered() {
    let present_dir =
        std::env::temp_dir().join(format!("dsh-rune-wt-present-{}", std::process::id()));
    std::fs::create_dir_all(&present_dir).expect("temp dir");
    let present = present_dir.display().to_string();
    let gone = format!("{present}/gone-nope");
    let mut app = App {
        session: crate::model::Session::new("s1", "/work"),
        ..App::default()
    };
    let created = |path: &str| crate::model::session::WorktreeCreation {
        worktree: crate::model::session::CreatedWorktree {
            path: path.to_string(),
            branch: "feat".to_string(),
            base_commit: "abc".to_string(),
            repository_root: "/repo".to_string(),
        },
        owned: true,
        seq: 1,
    };
    app.session.worktree_creations = vec![created(&present), created(&gone)];
    app.session.worktree_entered = vec![crate::model::session::EnteredWorktree {
        path: present.clone(),
        branch: Some("feat".to_string()),
        repository_root: "/repo".to_string(),
    }];
    assert_eq!(app.host_worktree_creations().len(), 2);
    assert_eq!(app.host_worktree_entered().len(), 1);
    // Only the creation whose path does not exist is a restore
    // candidate; the present one stays out.
    let candidates = app.host_worktree_restore_candidates();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].worktree.path, gone);
    let _ = std::fs::remove_dir_all(&present_dir);
}

#[test]
fn exit_dispatches_and_the_fold_switches_to_repository_root() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let (mut app, sent) = app_with_recording_bridge();
    app.session.workspace = "/repo/.agents/worktrees/fx".to_string();
    let mut tx = Tx::default();
    app.exit_worktree(&mut tx);
    assert_eq!(sent_methods(&sent), ["worktrees/exitRemote"]);
    assert_eq!(
        sent.lock().expect("recording lock")[0].2,
        serde_json::json!({ "sessionId": "s1" })
    );
    let (request, op) = app.worktree_remote_request.clone().expect("exit pending");
    assert_eq!(
        op,
        WorktreeRemoteOp::Exit {
            session_id: "s1".to_string()
        }
    );
    app.fold_worktree_remote_response(
        request,
        Ok(serde_json::json!({ "repositoryRoot": "/repo", "path": "/repo/.agents/worktrees/fx" })),
        &mut tx,
    )
    .expect("exit folded");
    assert_eq!(app.worktree_remote_request, None);
    assert_eq!(app.pending_cwd.as_deref(), Some("/repo"));
    assert_eq!(app.session.workspace, "/repo");
}

#[test]
fn exit_without_a_dispatchable_remote_refuses_by_toast() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    // Local mode: no bridge, no origin — typed refusal, slot empty.
    let mut app = app_with_workspace("ws-1", "/repo/.agents/worktrees/fx");
    app.session.id = "s1".to_string();
    app.session.workspace = "/repo/.agents/worktrees/fx".to_string();
    let mut tx = Tx::default();
    app.exit_worktree(&mut tx);
    assert_eq!(app.worktree_remote_request, None);
    assert!(app.pending_cwd.is_none(), "no switch invented locally");
    assert!(
        app.toast
            .as_ref()
            .is_some_and(|(message, _)| message.contains("worktree exit needs a remote session")),
        "typed refusal toast, got {:?}",
        app.toast
    );
    assert_eq!(app.session.workspace, "/repo/.agents/worktrees/fx");
    // Already-pending request: exit is a no-op (no toast, no dispatch).
    let (mut app, sent) = app_with_recording_bridge();
    app.worktree_remote_request = Some((
        7,
        WorktreeRemoteOp::Enter {
            session_id: "s1".to_string(),
            name: "fx".to_string(),
        },
    ));
    let mut tx = Tx::default();
    app.exit_worktree(&mut tx);
    assert!(
        sent_methods(&sent).is_empty(),
        "pending blocks exit dispatch"
    );
    assert!(app.toast.is_none(), "pending no-op stays silent");
}

#[test]
fn pool_relative_name_cases() {
    assert_eq!(
        pool_relative_name(Path::new("/repo/.agents/worktrees/fx")),
        Some("fx".to_string())
    );
    assert_eq!(
        pool_relative_name(Path::new("/repo/.agents/worktrees/fx/src/deep")),
        Some("fx".to_string())
    );
    assert_eq!(pool_relative_name(Path::new("/repo")), None);
    assert_eq!(
        pool_relative_name(Path::new("/repo/.agents/worktrees")),
        None,
        "pool root itself has no checkout name"
    );
    assert_eq!(pool_relative_name(Path::new("/tmp/fx")), None);
    assert_eq!(
        pool_relative_name(Path::new("/repo/.agents/other/fx")),
        None
    );
}

