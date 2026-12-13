use serde_json::{Value, json};

use super::*;

#[test]
fn create_args_assemble_flat_params_into_the_nested_request() {
    assert_eq!(
        im_bot_create_args(&json!({
            "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
            "access": { "chats": ["c1"], "users": [], "writable": false },
        })),
        json!({ "request": {
            "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
            "access": { "chats": ["c1"], "users": [], "writable": false },
        } })
    );
}

#[test]
fn create_args_keep_supplied_optionals_and_drop_absent_ones() {
    let args = im_bot_create_args(&json!({
        "request": {
            "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "x",
            "options": { "platform": "feishu" }, "enabled": false,
            "access": {
                "chats": [], "users": ["u1"], "writable": true,
                "dispatch": { "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" },
            },
        },
    }));
    assert_eq!(args["request"]["options"], json!({ "platform": "feishu" }));
    assert_eq!(args["request"]["enabled"], json!(false));
    assert_eq!(
        args["request"]["access"]["dispatch"],
        json!({ "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" })
    );
    let bare = im_bot_create_args(&json!({ "request": { "platform": "qq" } }));
    assert!(bare["request"].get("options").is_none());
    assert!(bare["request"].get("enabled").is_none());
    assert_eq!(
        bare["request"]["access"],
        json!({ "chats": [], "users": [], "writable": true })
    );
}

#[test]
fn update_args_pass_the_patch_through_with_access_normalized() {
    assert_eq!(
        im_bot_update_args(&json!({
            "id": "bot-1",
            "patch": { "label": "New", "access": { "users": ["u2"] } },
        })),
        json!({
            "id": "bot-1",
            "patch": {
                "label": "New",
                "access": { "chats": [], "users": ["u2"], "writable": true },
            },
        })
    );
    assert_eq!(
        im_bot_update_args(&json!({ "id": "bot-1" })),
        json!({ "id": "bot-1", "patch": {} })
    );
}

#[test]
fn secret_and_remove_args_are_exact() {
    assert_eq!(
        im_bot_set_secret_args(&json!({ "id": "bot-1", "secret": "new-secret" })),
        json!({ "id": "bot-1", "secret": "new-secret" })
    );
    assert_eq!(
        im_bot_remove_args(&json!({ "id": "bot-1" })),
        json!({ "id": "bot-1" })
    );
}

#[test]
fn forge_review_args_pin_the_flat_wire_shapes() {
    assert_eq!(
        forge_review_threads_args(&json!({
            "url": "https://github.com/o/r/pull/7", "headSha": "abc123", "fresh": true,
        })),
        json!({ "url": "https://github.com/o/r/pull/7", "headSha": "abc123", "fresh": true })
    );
    // fresh defaults to false (host cache serves) when omitted.
    assert_eq!(
        forge_review_threads_args(&json!({ "url": "u", "headSha": "h" }))["fresh"],
        json!(false)
    );
    assert_eq!(
        forge_review_thread_write_args(&json!({
            "url": "u",
            "write": { "headSha": "h", "kind": "reply", "thread": "t1", "body": "hi", "pending": false },
        })),
        json!({ "url": "u", "write": { "headSha": "h", "kind": "reply", "thread": "t1", "body": "hi", "pending": false } })
    );
    assert_eq!(
        forge_review_submit_args(&json!({
            "url": "u",
            "request": { "headSha": "h", "kind": "review", "event": "approve", "body": "", "comments": [] },
        })),
        json!({ "url": "u", "request": { "headSha": "h", "kind": "review", "event": "approve", "body": "", "comments": [] } })
    );
    assert_eq!(
        forge_review_thread_write_args(&json!({ "url": "u" })),
        json!({ "url": "u", "write": {} })
    );
}

#[test]
fn forge_panel_follow_args_pin_flat_session_id() {
    // The generated table pins flat {sessionId} (no request wrap).
    let flat = json!({ "sessionId": "s1" });
    assert_eq!(forge_panel_follow_args(&flat), flat);
    assert_eq!(forge_panel_follow_args(&json!({ "request": flat })), flat);
    assert_eq!(
        forge_panel_follow_args(&json!({})),
        json!({ "sessionId": "" })
    );
}

#[test]
fn maps_forge_panel_follow_to_a_stream_plan() {
    use super::super::{Plan, plan};
    let stream = Plan::Stream {
        endpoint: "forgePanel/follow".to_owned(),
        args: json!({ "sessionId": "s1" }),
        session_id: Some("s1".to_owned()),
    };
    assert_eq!(
        plan("forgePanel/follow", &json!({ "sessionId": "s1" })),
        stream
    );
    let nested = json!({ "request": { "sessionId": "s1" } });
    assert_eq!(plan("forgePanel/follow", &nested), stream);
}

#[test]
fn maps_forge_review_threads_to_unary_endpoints() {
    use super::super::{Plan, plan};

    assert_eq!(
        plan(
            "forgePanel/reviewThreads",
            &json!({ "url": "u", "headSha": "h", "fresh": true })
        ),
        Plan::Unary {
            endpoint: "forgePanel/reviewThreads".to_owned(),
            args: json!({ "url": "u", "headSha": "h", "fresh": true }),
        }
    );
    assert_eq!(
        plan(
            "forgePanel/reviewThreadWrite",
            &json!({ "url": "u", "write": { "kind": "resolve" } })
        ),
        Plan::Unary {
            endpoint: "forgePanel/reviewThreadWrite".to_owned(),
            args: json!({ "url": "u", "write": { "kind": "resolve" } }),
        }
    );
    assert_eq!(
        plan(
            "forgePanel/reviewSubmit",
            &json!({ "url": "u", "request": { "kind": "review" } })
        ),
        Plan::Unary {
            endpoint: "forgePanel/reviewSubmit".to_owned(),
            args: json!({ "url": "u", "request": { "kind": "review" } }),
        }
    );
    assert_eq!(
        plan(
            "forgePanel/track",
            &json!({ "sessionId": "s1", "url": "u" })
        ),
        Plan::Unary {
            endpoint: "forgePanel/track".to_owned(),
            args: json!({ "sessionId": "s1", "url": "u" }),
        }
    );
    assert_eq!(
        plan(
            "forgePanel/changeRequestReview",
            &json!({ "sessionId": "s1", "url": "u", "headSha": "h", "fresh": true })
        ),
        Plan::Unary {
            endpoint: "forgePanel/changeRequestReview".to_owned(),
            args: json!({ "sessionId": "s1", "url": "u", "headSha": "h", "fresh": true }),
        }
    );
    assert_eq!(
        plan(
            "forgePanel/changeRequestReviewWrite",
            &json!({ "sessionId": "s1", "url": "u", "write": { "kind": "resolve" } })
        ),
        Plan::Unary {
            endpoint: "forgePanel/changeRequestReviewWrite".to_owned(),
            args: json!({ "sessionId": "s1", "url": "u", "write": { "kind": "resolve" } }),
        }
    );
}

#[test]
fn worktree_args_pin_flat_session_id_and_named_request() {
    // createRemote: absent optionals dropped (Host defaults: generated
    // name, HEAD, no fetch); supplied ones ride under `request`.
    assert_eq!(
        worktree_create_args(&json!({ "sessionId": "s1" })),
        json!({ "sessionId": "s1", "request": {} })
    );
    assert_eq!(
        worktree_create_args(&json!({
            "sessionId": "s1", "name": "fx", "from": "refs/remotes/origin/main", "fetch": true,
        })),
        json!({
            "sessionId": "s1",
            "request": { "name": "fx", "from": "refs/remotes/origin/main", "fetch": true },
        })
    );
    assert_eq!(
        worktree_enter_args(&json!({ "sessionId": "s1", "name": "fx" })),
        json!({ "sessionId": "s1", "request": { "name": "fx" } })
    );
    assert_eq!(
        worktree_restore_args(&json!({
            "sessionId": "s1", "path": "/repo/.agents/worktrees/fx", "branch": "fx",
            "baseCommit": "abc123", "repositoryRoot": "/repo",
        })),
        json!({
            "sessionId": "s1",
            "request": {
                "path": "/repo/.agents/worktrees/fx", "branch": "fx",
                "baseCommit": "abc123", "repositoryRoot": "/repo",
            },
        })
    );
    // exitRemote takes no request parameter.
    assert_eq!(
        worktree_exit_args(&json!({ "sessionId": "s1" })),
        json!({ "sessionId": "s1" })
    );
}

#[test]
fn maps_worktree_writes_to_unary_endpoints() {
    use super::super::{Plan, plan};

    assert_eq!(
        plan(
            "worktrees/createRemote",
            &json!({ "sessionId": "s1", "name": "fx", "from": "HEAD", "fetch": false })
        ),
        Plan::Unary {
            endpoint: "worktrees/createRemote".to_owned(),
            args: json!({
                "sessionId": "s1",
                "request": { "name": "fx", "from": "HEAD", "fetch": false },
            }),
        }
    );
    assert_eq!(
        plan(
            "worktrees/enterRemote",
            &json!({ "sessionId": "s1", "name": "fx" })
        ),
        Plan::Unary {
            endpoint: "worktrees/enterRemote".to_owned(),
            args: json!({ "sessionId": "s1", "request": { "name": "fx" } }),
        }
    );
    assert_eq!(
        plan(
            "worktrees/restoreRemote",
            &json!({
                "sessionId": "s1", "path": "/p", "branch": "fx",
                "baseCommit": "abc123", "repositoryRoot": "/repo",
            })
        ),
        Plan::Unary {
            endpoint: "worktrees/restoreRemote".to_owned(),
            args: json!({
                "sessionId": "s1",
                "request": {
                    "path": "/p", "branch": "fx",
                    "baseCommit": "abc123", "repositoryRoot": "/repo",
                },
            }),
        }
    );
    assert_eq!(
        plan("worktrees/exitRemote", &json!({ "sessionId": "s1" })),
        Plan::Unary {
            endpoint: "worktrees/exitRemote".to_owned(),
            args: json!({ "sessionId": "s1" }),
        }
    );
    // Removal has no Host Remote: the local name stays unmapped.
    assert_eq!(
        plan("worktrees/removeRemote", &json!({ "sessionId": "s1" })),
        Plan::Unsupported
    );
}

#[test]
fn access_view_defaults_open_and_keeps_only_named_dispatch_fields() {
    assert_eq!(
        im_bot_access_view(&Value::Null),
        json!({ "chats": [], "users": [], "writable": true })
    );
    let view = im_bot_access_view(&json!({
        "chats": ["c"], "writable": false,
        "dispatch": { "agentPreset": "p", "extra": "dropped" },
    }));
    assert_eq!(
        view,
        json!({
            "chats": ["c"], "users": [], "writable": false,
            "dispatch": { "agentPreset": "p", "provider": "", "model": "", "cwd": "" },
        })
    );
}

#[test]
fn provision_args_assemble_flat_params_into_the_nested_request() {
    assert_eq!(
        im_bot_provision_args(&json!({
            "platform": "lark", "label": "Ops",
            "access": { "chats": ["c1"], "users": [], "writable": false },
            "admitOwner": false,
        })),
        json!({ "request": {
            "platform": "lark", "label": "Ops",
            "access": { "chats": ["c1"], "users": [], "writable": false },
            "admitOwner": false,
        } })
    );
    // Absent optionals dropped; admitOwner defaults to the Web `true`.
    let bare = im_bot_provision_args(&json!({ "request": { "platform": "qq", "label": "S" } }));
    assert!(bare["request"].get("options").is_none());
    assert!(bare["request"].get("enabled").is_none());
    assert_eq!(bare["request"]["admitOwner"], json!(true));
    assert_eq!(
        bare["request"]["access"],
        json!({ "chats": [], "users": [], "writable": true })
    );
    let full = im_bot_provision_args(&json!({
        "request": {
            "platform": "lark", "label": "Ops", "options": { "platform": "feishu" },
            "enabled": true, "admitOwner": true,
            "access": { "chats": [], "users": ["u1"], "writable": true },
        },
    }));
    assert_eq!(full["request"]["options"], json!({ "platform": "feishu" }));
    assert_eq!(full["request"]["enabled"], json!(true));
}

#[test]
fn provision_maps_to_a_stream_plan() {
    use super::super::{Plan, plan};

    assert_eq!(
        plan(
            "imConnector/provision",
            &json!({
                "platform": "lark", "label": "Ops", "admitOwner": true,
                "access": { "chats": [], "users": [], "writable": true },
            })
        ),
        Plan::Stream {
            endpoint: "imConnector/provision".to_owned(),
            args: json!({ "request": {
                "platform": "lark", "label": "Ops",
                "access": { "chats": [], "users": [], "writable": true },
                "admitOwner": true,
            } }),
            session_id: None,
        }
    );
    // Empty params still plan a stream (the Host validates), never a fallback.
    assert!(matches!(
        plan("imConnector/provision", &json!({})),
        Plan::Stream { .. }
    ));
}

#[test]
fn maps_im_connector_writes_to_unary_endpoints() {
    use super::super::{Plan, plan};

    let access = json!({
        "chats": ["c1"], "users": ["u1"], "writable": true,
        "dispatch": { "agentPreset": "p", "provider": "r", "model": "m", "cwd": "/w" },
    });
    assert_eq!(
        plan(
            "imConnector/create",
            &json!({ "request": {
                "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
                "options": { "platform": "feishu" }, "enabled": true, "access": access,
            } })
        ),
        Plan::Unary {
            endpoint: "imConnector/create".to_owned(),
            args: json!({ "request": {
                "platform": "lark", "label": "Ops", "appId": "cli_a", "secret": "s3cr3t",
                "options": { "platform": "feishu" }, "enabled": true, "access": access,
            } })
        }
    );
    assert_eq!(
        plan(
            "imConnector/create",
            &json!({
                "platform": "qq", "label": "Support", "appId": "app-b", "secret": "x",
                "access": { "chats": [], "users": [], "writable": true },
            })
        ),
        Plan::Unary {
            endpoint: "imConnector/create".to_owned(),
            args: json!({ "request": {
                "platform": "qq", "label": "Support", "appId": "app-b", "secret": "x",
                "access": { "chats": [], "users": [], "writable": true },
            } })
        }
    );
    assert_eq!(
        plan(
            "imConnector/update",
            &json!({ "id": "bot-1", "patch": { "label": "New", "enabled": false } })
        ),
        Plan::Unary {
            endpoint: "imConnector/update".to_owned(),
            args: json!({ "id": "bot-1", "patch": { "label": "New", "enabled": false } })
        }
    );
    assert_eq!(
        plan(
            "imConnector/setSecret",
            &json!({ "id": "bot-1", "secret": "new-secret" })
        ),
        Plan::Unary {
            endpoint: "imConnector/setSecret".to_owned(),
            args: json!({ "id": "bot-1", "secret": "new-secret" })
        }
    );
    assert_eq!(
        plan("imConnector/removeBot", &json!({ "id": "bot-1" })),
        Plan::Unary {
            endpoint: "imConnector/removeBot".to_owned(),
            args: json!({ "id": "bot-1" })
        }
    );
}
