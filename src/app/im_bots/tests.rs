use serde_json::json;

use super::builders::{ImBotProvisionFields, build_provision_request};
use super::provision::{ImBotProvisionFrame, ImBotProvisionNotice, parse_provision_frame};
use super::*;

fn snapshot_fixture() -> Value {
    json!({
        "platforms": ["lark", "qq"],
        "bots": [
            {
                "id": "bot-1", "platform": "lark", "label": "Ops", "appId": "cli_a",
                "enabled": true,
                "state": { "kind": "running", "status": "online" },
            },
            {
                "id": "bot-2", "platform": "qq", "label": "Support", "appId": "app-b",
                "enabled": false,
                "state": { "kind": "stopped" },
            },
            {
                "id": "bot-3", "platform": "lark", "label": "Broken", "appId": "cli_c",
                "enabled": true,
                "state": { "kind": "failed", "error": "bad secret" },
            },
        ],
    })
}

#[test]
fn snapshot_parses_platforms_bots_and_each_state_kind() {
    let (platforms, bots) = parse_im_snapshot(&snapshot_fixture());
    assert_eq!(platforms, ["lark", "qq"]);
    assert_eq!(bots.len(), 3);
    assert_eq!(bots[0].id, "bot-1");
    assert_eq!(bots[0].label, "Ops");
    assert_eq!(bots[0].platform, "lark");
    assert_eq!(bots[0].app_id, "cli_a");
    assert!(bots[0].enabled);
    assert_eq!(
        bots[0].state,
        ImBotState::Running {
            status: "online".into()
        }
    );
    assert_eq!(bots[1].state, ImBotState::Stopped);
    assert!(!bots[1].enabled);
    assert_eq!(
        bots[2].state,
        ImBotState::Failed {
            error: "bad secret".into()
        }
    );
}

#[test]
fn snapshot_parses_remaining_state_kinds() {
    let (platforms, bots) = parse_im_snapshot(&json!({
        "platforms": [],
        "bots": [
            { "id": "b1", "state": { "kind": "unavailable" } },
            { "id": "b2", "state": { "kind": "conflict" } },
            { "id": "b3", "state": { "kind": "starting" } },
            { "id": "b4", "state": { "kind": "mystery" } },
            { "id": "b5" },
        ],
    }));
    assert!(platforms.is_empty());
    assert_eq!(
        bots.iter().map(|bot| &bot.state).collect::<Vec<_>>(),
        [
            &ImBotState::Unavailable,
            &ImBotState::Conflict,
            &ImBotState::Starting,
            &ImBotState::Unknown {
                kind: "mystery".into()
            },
            &ImBotState::Unknown {
                kind: String::new()
            },
        ]
    );
}

#[test]
fn snapshot_tolerates_missing_fields_and_drops_id_less_rows() {
    let (platforms, bots) = parse_im_snapshot(&json!({
        "bots": [
            { "platform": "lark", "label": "no id" },
            { "id": "bot-x" },
        ],
    }));
    assert!(platforms.is_empty());
    assert_eq!(bots.len(), 1);
    assert_eq!(bots[0].id, "bot-x");
    assert_eq!(bots[0].platform, "");
    assert!(!bots[0].enabled);
    let (platforms, bots) = parse_im_snapshot(&json!({}));
    assert!(platforms.is_empty() && bots.is_empty());
}

#[test]
fn readiness_parses_ready_incomplete_and_unknown() {
    assert_eq!(
        parse_im_readiness(&json!({ "kind": "ready" })),
        ImBotReadiness::Ready
    );
    assert_eq!(
        parse_im_readiness(&json!({
            "kind": "incomplete",
            "issues": [
                { "code": "missing_scope", "message": "Add scopes", "items": ["a", "b"], "url": "https://example.test/fix" },
                { "code": "no_app", "message": "Create the app" },
            ],
        })),
        ImBotReadiness::Incomplete {
            issues: vec![
                ImBotIssue {
                    code: "missing_scope".into(),
                    message: "Add scopes".into(),
                    items: vec!["a".into(), "b".into()],
                    url: Some("https://example.test/fix".into()),
                },
                ImBotIssue {
                    code: "no_app".into(),
                    message: "Create the app".into(),
                    items: Vec::new(),
                    url: None,
                },
            ],
        }
    );
    assert_eq!(
        parse_im_readiness(&json!({ "kind": "unknown", "error": "boom" })),
        ImBotReadiness::Unknown {
            error: "boom".into()
        }
    );
    assert_eq!(
        parse_im_readiness(&json!({})),
        ImBotReadiness::Unknown {
            error: String::new()
        }
    );
}

#[test]
fn watch_fold_stores_snapshot_and_marks_ready() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.im_bots.watch_request = Some(7);
    app.fold_im_bots_response(7, Ok(snapshot_fixture()), &mut tx)
        .expect("handled");
    assert_eq!(app.im_bots.status, ImBotsStatus::Ready);
    assert_eq!(app.im_bots.platforms, ["lark", "qq"]);
    assert_eq!(app.im_bots.bots.len(), 3);
    assert!(app.im_bots.watch_request.is_none());
}

#[test]
fn watch_error_folds_to_typed_unavailable_without_hanging() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.im_bots.watch_request = Some(7);
    app.im_bots.status = ImBotsStatus::Loading;
    app.fold_im_bots_response(
        7,
        Err(crate::runtime::RpcError::local("namespace absent")),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(app.im_bots.status, ImBotsStatus::Unavailable);
    assert!(app.im_bots.watch_request.is_none());
    assert!(app.im_bots.bots.is_empty());
}

#[test]
fn check_fold_caches_readiness_and_foreign_ids_pass_through() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.im_bots.check_requests.insert(9, "bot-1".into());
    app.fold_im_bots_response(9, Ok(json!({ "kind": "ready" })), &mut tx)
        .expect("handled");
    assert_eq!(
        app.im_bots.readiness.get("bot-1"),
        Some(&ImBotReadiness::Ready)
    );
    assert!(app.im_bots.check_requests.is_empty());
    // A check error becomes the typed unknown readiness, not a toast.
    app.im_bots.check_requests.insert(10, "bot-2".into());
    app.fold_im_bots_response(
        10,
        Err(crate::runtime::RpcError::local("platform down")),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(
        app.im_bots.readiness.get("bot-2"),
        Some(&ImBotReadiness::Unknown {
            error: "platform down".into()
        })
    );
    let stray = Ok(json!({ "x": 1 }));
    assert!(app.fold_im_bots_response(999, stray, &mut tx).is_err());
}

#[test]
fn check_without_bridge_notifies_and_requests_nothing() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App {
        draft: rune::TextEdit::new("keep me"),
        ..Default::default()
    };
    let mut tx = Tx::default();
    app.check_im_bot("bot-1", &mut tx);
    assert!(app.im_bots.check_requests.is_empty());
    assert!(app.toast.is_some());
    assert_eq!(app.draft.text, "keep me");
    crate::i18n::set_locale("");
}

fn bot_fixture() -> ImBot {
    ImBot {
        id: "bot-1".into(),
        platform: "lark".into(),
        label: "Ops".into(),
        app_id: "cli_a".into(),
        enabled: true,
        options: ImBotOptions::new(),
        access: ImBotAccess {
            chats: vec!["c1".into()],
            users: vec!["u1".into()],
            writable: true,
            dispatch: Some(ImBotDispatch {
                agent_preset: "preset".into(),
                provider: "route".into(),
                model: "model".into(),
                cwd: "/ws".into(),
            }),
        },
        state: ImBotState::Stopped,
    }
}

#[test]
fn snapshot_parses_options_and_access() {
    let (_, bots) = parse_im_snapshot(&json!({
        "platforms": ["lark"],
        "bots": [{
            "id": "bot-1", "platform": "lark", "label": "Ops", "appId": "cli_a",
            "enabled": true,
            "options": { "platform": "feishu", "retries": 3, "dry": false, "bad": [1] },
            "access": {
                "chats": ["c1"], "users": ["u1"], "writable": false,
                "dispatch": { "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" },
            },
            "state": { "kind": "stopped" },
        }],
    }));
    assert_eq!(bots.len(), 1);
    let bot = &bots[0];
    assert_eq!(bot.options.len(), 3);
    assert_eq!(
        bot.options.get("platform"),
        Some(&ImBotOptionValue::Text("feishu".into()))
    );
    assert_eq!(
        bot.options.get("retries"),
        Some(&ImBotOptionValue::Number(3.0))
    );
    assert_eq!(bot.options.get("dry"), Some(&ImBotOptionValue::Flag(false)));
    assert_eq!(bot.access.chats, ["c1"]);
    assert_eq!(bot.access.users, ["u1"]);
    assert!(!bot.access.writable);
    assert_eq!(
        bot.access.dispatch,
        Some(ImBotDispatch {
            agent_preset: "p".into(),
            provider: "r".into(),
            model: "m".into(),
            cwd: "/w".into(),
        })
    );
}

#[test]
fn id_list_splits_commas_newlines_trims_and_drops_empties() {
    assert_eq!(parse_id_list("a, b\nc\r\n ,d,"), ["a", "b", "c", "d"]);
    assert!(parse_id_list("").is_empty());
    assert!(parse_id_list(" , \n ").is_empty());
}

#[test]
fn is_absolute_path_mirrors_web() {
    assert!(is_absolute_path("/ws"));
    assert!(is_absolute_path("C:\\ws"));
    assert!(is_absolute_path("C:/ws"));
    assert!(is_absolute_path("\\\\host\\share"));
    assert!(!is_absolute_path("relative/path"));
    assert!(!is_absolute_path("C:ws"));
    assert!(!is_absolute_path(""));
}

#[test]
fn dispatch_problem_covers_empty_partial_and_relative() {
    assert_eq!(ImBotDispatch::default().problem(), None);
    let partial = ImBotDispatch {
        agent_preset: "p".into(),
        ..Default::default()
    };
    assert_eq!(partial.problem(), Some(ImBotDispatchProblem::Incomplete));
    let relative = ImBotDispatch {
        agent_preset: "p".into(),
        provider: "r".into(),
        model: "m".into(),
        cwd: "rel/path".into(),
    };
    assert_eq!(relative.problem(), Some(ImBotDispatchProblem::RelativeCwd));
    let ready = ImBotDispatch {
        cwd: "/ws".into(),
        ..relative.clone()
    };
    assert_eq!(ready.problem(), None);
}

#[test]
fn create_request_omits_absent_optionals_and_dispatch() {
    let access = ImBotAccess::default();
    let request = build_create_request(&ImBotCreateFields {
        platform: "qq",
        label: "Support",
        app_id: "app-b",
        secret: "s3cr3t",
        options: None,
        enabled: None,
        access: &access,
    });
    assert_eq!(
        request,
        json!({
            "platform": "qq", "label": "Support", "appId": "app-b", "secret": "s3cr3t",
            "access": { "chats": [], "users": [], "writable": true },
        })
    );
    assert!(request.get("options").is_none());
    assert!(request.get("enabled").is_none());
}

#[test]
fn create_request_includes_supplied_optionals() {
    let mut options = ImBotOptions::new();
    options.insert("platform".into(), ImBotOptionValue::Text("feishu".into()));
    let access = ImBotAccess {
        chats: vec!["c1".into()],
        users: vec![],
        writable: false,
        dispatch: Some(ImBotDispatch {
            agent_preset: " p ".into(),
            provider: "r".into(),
            model: "m".into(),
            cwd: "/w".into(),
        }),
    };
    let request = build_create_request(&ImBotCreateFields {
        platform: "lark",
        label: "Ops",
        app_id: "cli_a",
        secret: "x",
        options: Some(&options),
        enabled: Some(false),
        access: &access,
    });
    assert_eq!(request["options"], json!({ "platform": "feishu" }));
    assert_eq!(request["enabled"], json!(false));
    assert_eq!(request["access"]["writable"], json!(false));
    assert_eq!(
        request["access"]["dispatch"],
        json!({ "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" })
    );
}

#[test]
fn update_patch_sends_changed_fields_only() {
    let bot = bot_fixture();
    let unchanged = ImBotEditedFields {
        label: bot.label.clone(),
        enabled: bot.enabled,
        access: bot.access.clone(),
    };
    assert_eq!(build_update_patch(&bot, &unchanged), Value::Null);

    let relabelled = ImBotEditedFields {
        label: "Ops 2".into(),
        ..ImBotEditedFields {
            label: bot.label.clone(),
            enabled: bot.enabled,
            access: bot.access.clone(),
        }
    };
    assert_eq!(
        build_update_patch(&bot, &relabelled),
        json!({ "label": "Ops 2" })
    );

    let toggled = ImBotEditedFields {
        label: bot.label.clone(),
        enabled: false,
        access: ImBotAccess {
            dispatch: None,
            ..bot.access.clone()
        },
    };
    let patch = build_update_patch(&bot, &toggled);
    assert_eq!(patch["enabled"], json!(false));
    // An access without dispatch removes the dispatcher host-side.
    assert!(patch["access"].get("dispatch").is_none());
    assert!(patch.get("label").is_none());
}

#[test]
fn provision_frame_parses_notice_created_and_unknown_kinds() {
    assert_eq!(
        parse_provision_frame(&json!({
            "kind": "notice", "message": "Scan the QR code",
            "url": "https://open.feishu.cn/app", "code": "qr-ready",
        })),
        ImBotProvisionFrame::Notice(ImBotProvisionNotice {
            message: "Scan the QR code".into(),
            url: Some("https://open.feishu.cn/app".into()),
            code: Some("qr-ready".into()),
        })
    );
    assert_eq!(
        parse_provision_frame(&json!({ "kind": "notice", "message": "Waiting…" })),
        ImBotProvisionFrame::Notice(ImBotProvisionNotice {
            message: "Waiting…".into(),
            url: None,
            code: None,
        })
    );
    match parse_provision_frame(&json!({
        "kind": "created",
        "bot": { "id": "bot-new", "platform": "lark", "label": "Ops", "state": { "kind": "running", "status": "online" } },
    })) {
        ImBotProvisionFrame::Created(bot) => {
            let bot = *bot;
            assert_eq!(bot.id, "bot-new");
            assert_eq!(bot.label, "Ops");
            assert_eq!(
                bot.state,
                ImBotState::Running {
                    status: "online".into()
                }
            );
        }
        other => panic!("expected Created, got {other:?}"),
    }
    // Unknown kinds and an id-less created bot are tolerated/ignored.
    assert_eq!(
        parse_provision_frame(&json!({ "kind": "mystery", "message": "?" })),
        ImBotProvisionFrame::Ignored
    );
    assert_eq!(
        parse_provision_frame(&json!({ "kind": "created", "bot": {} })),
        ImBotProvisionFrame::Ignored
    );
    assert_eq!(
        parse_provision_frame(&json!({})),
        ImBotProvisionFrame::Ignored
    );
}

#[test]
fn provision_notice_openable_url_is_http_https_only() {
    let notice = |url: &str| ImBotProvisionNotice {
        message: String::new(),
        url: Some(url.into()),
        code: None,
    };
    assert_eq!(
        notice("https://a.b/c").openable_url(),
        Some("https://a.b/c")
    );
    assert_eq!(notice("http://a.b").openable_url(), Some("http://a.b"));
    assert_eq!(notice("HTTPS://A.B").openable_url(), Some("HTTPS://A.B"));
    assert!(notice("javascript:alert(1)").openable_url().is_none());
    assert!(notice("file:///etc/passwd").openable_url().is_none());
    assert!(notice("//a.b/x").openable_url().is_none());
    assert!(ImBotProvisionNotice::default().openable_url().is_none());
}

#[test]
fn provision_request_omits_absent_optionals_and_sends_no_secret() {
    let access = ImBotAccess::default();
    let request = build_provision_request(&ImBotProvisionFields {
        platform: "lark",
        label: "Ops",
        options: None,
        enabled: None,
        access: &access,
        admit_owner: false,
    });
    assert_eq!(
        request,
        json!({
            "platform": "lark", "label": "Ops",
            "access": { "chats": [], "users": [], "writable": true },
            "admitOwner": false,
        })
    );
    assert!(request.get("secret").is_none());
    assert!(request.get("appId").is_none());
    assert!(request.get("options").is_none());
    assert!(request.get("enabled").is_none());
    let mut options = ImBotOptions::new();
    options.insert("platform".into(), ImBotOptionValue::Text("feishu".into()));
    let full = build_provision_request(&ImBotProvisionFields {
        platform: "lark",
        label: "Ops",
        options: Some(&options),
        enabled: Some(true),
        access: &access,
        admit_owner: true,
    });
    assert_eq!(full["options"], json!({ "platform": "feishu" }));
    assert_eq!(full["enabled"], json!(true));
    assert_eq!(full["admitOwner"], json!(true));
}

#[test]
fn provision_fold_notice_then_created_closes_and_refreshes() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.im_bots.provision = ImBotProvisionState::Pending {
        id: 42,
        notice: None,
    };
    app.overlay = crate::app::Overlay::ImBot;
    app.fold_im_bots_response(
        42,
        Ok(json!({ "kind": "notice", "message": "Scan", "url": "https://x.test/qr", "code": "c1" })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(
        app.im_bots.provision,
        ImBotProvisionState::Pending {
            id: 42,
            notice: Some(ImBotProvisionNotice {
                message: "Scan".into(),
                url: Some("https://x.test/qr".into()),
                code: Some("c1".into()),
            }),
        }
    );
    // A later notice replaces the earlier one wholesale.
    app.fold_im_bots_response(
        42,
        Ok(json!({ "kind": "notice", "message": "Confirm on the phone" })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(
        app.im_bots.provision,
        ImBotProvisionState::Pending {
            id: 42,
            notice: Some(ImBotProvisionNotice {
                message: "Confirm on the phone".into(),
                url: None,
                code: None,
            }),
        }
    );
    // Foreign ids pass through untouched while pending.
    assert!(
        app.fold_im_bots_response(
            999,
            Ok(json!({ "kind": "notice", "message": "stray" })),
            &mut tx
        )
        .is_err()
    );
    app.fold_im_bots_response(
        42,
        Ok(json!({
            "kind": "created",
            "bot": { "id": "bot-new", "platform": "lark", "label": "Ops", "state": { "kind": "stopped" } },
        })),
        &mut tx,
    )
    .expect("handled");
    assert_eq!(
        app.im_bots.provision,
        ImBotProvisionState::Done {
            bot_id: "bot-new".into()
        }
    );
    assert!(matches!(app.overlay, crate::app::Overlay::None));
    // Created does not insert locally: the watch refresh (single source) owns the list.
    assert!(app.im_bots.bots.is_empty());
    // Refresh attempted (no bridge here, so no watch request lands — the
    // recording-backend test covers the dispatch side).
    assert_eq!(app.im_bots.status, ImBotsStatus::Idle);
    assert!(app.im_bots.watch_request.is_none());
}

#[test]
fn provision_fold_end_without_created_and_errors_land_failed() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let mut app = App::default();
    let mut tx = Tx::default();
    app.im_bots.provision = ImBotProvisionState::Pending {
        id: 42,
        notice: None,
    };
    app.fold_im_bots_response(42, Ok(json!({ "streamEnded": true })), &mut tx)
        .expect("handled");
    assert_eq!(
        app.im_bots.provision,
        ImBotProvisionState::Failed {
            error: "Provisioning ended before the bot was created.".into()
        }
    );
    // Typed remote error folds through the shared error copy.
    app.im_bots.provision = ImBotProvisionState::Pending {
        id: 43,
        notice: None,
    };
    let error = crate::runtime::RpcError {
        code: None,
        message: "imConnector/provision-failed: user refused".into(),
        data: Some(json!({ "remoteCode": "imConnector/provision-failed" })),
    };
    app.fold_im_bots_response(43, Err(error), &mut tx)
        .expect("handled");
    match &app.im_bots.provision {
        ImBotProvisionState::Failed { error } => {
            assert!(error.contains("Provisioning failed"), "{error}");
            assert!(error.contains("user refused"), "{error}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
    crate::i18n::set_locale("");
}

#[test]
fn provision_cancel_clears_pending_and_late_frames_pass_through() {
    let mut app = App::default();
    let mut tx = Tx::default();
    app.im_bots.provision = ImBotProvisionState::Pending {
        id: 42,
        notice: None,
    };
    app.cancel_im_bot_provision(&mut tx);
    assert_eq!(app.im_bots.provision, ImBotProvisionState::Idle);
    // A frame in flight at cancel time no longer matches any pending id.
    assert!(
        app.fold_im_bots_response(
            42,
            Ok(json!({ "kind": "notice", "message": "late" })),
            &mut tx
        )
        .is_err()
    );
    assert_eq!(app.im_bots.provision, ImBotProvisionState::Idle);
}

/// Recording backend seam (mirrors read_aloud tests): captures dispatch
/// frames so the start/cancel wiring is observable without a runtime.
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

#[test]
fn provision_start_dispatches_nested_request_and_cancel_rides_stream_cancel() {
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let backend = RecordingBackend { sent: sent.clone() };
    let (_tx, rx) = std::sync::mpsc::channel();
    let bridge = crate::runtime::Bridge::from_backend(Box::new(backend), rx);
    let mut app = App {
        bridge: Some(bridge),
        ..Default::default()
    };
    app.im_bots.platforms = vec!["lark".into()];
    app.im_bots.draft.platform = "lark".into();
    app.im_bots.draft.label = rune::TextEdit::new("Ops");
    app.im_bots.draft.admit_owner = true;
    // Mirror the open-create defaults (enabled/writable true).
    app.im_bots.draft.enabled = true;
    app.im_bots.draft.writable = true;
    let mut tx = Tx::default();
    app.start_im_bot_provision(&mut tx);
    let frames = sent.lock().expect("recording lock").clone();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].1, "imConnector/provision");
    assert_eq!(
        frames[0].2,
        json!({ "request": {
            "platform": "lark", "label": "Ops", "enabled": true,
            "access": { "chats": [], "users": [], "writable": true },
            "admitOwner": true,
        } })
    );
    let pending_id = frames[0].0;
    assert!(matches!(
        app.im_bots.provision,
        ImBotProvisionState::Pending { id, .. } if id == pending_id
    ));
    // A second start while pending is a no-op (single flight).
    app.start_im_bot_provision(&mut tx);
    assert_eq!(sent.lock().expect("recording lock").len(), 1);
    app.cancel_im_bot_provision(&mut tx);
    assert_eq!(app.im_bots.provision, ImBotProvisionState::Idle);
    let frames = sent.lock().expect("recording lock").clone();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1].1, "readAloud/cancel");
    assert_eq!(frames[1].2, json!({ "id": pending_id }));
}

#[test]
fn typed_error_maps_remote_codes_and_falls_back() {
    let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
    crate::i18n::set_locale("en");
    let conflict = crate::runtime::RpcError {
        code: None,
        message: "imConnector/conflict: duplicate".into(),
        data: Some(json!({ "remoteCode": "imConnector/conflict" })),
    };
    let message = im_bot_error_message(&conflict);
    assert!(message.contains("already exists"), "{message}");
    assert!(message.contains("duplicate"), "{message}");
    let plain = crate::runtime::RpcError::local("boom");
    assert_eq!(im_bot_error_message(&plain), "boom");
    crate::i18n::set_locale("");
}
