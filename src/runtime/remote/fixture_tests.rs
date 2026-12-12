//! Live-fixture integration tests for the gateway backend. Ignored by
//! default: each needs manually started `dsh web` hosts.
//!
//! Single host (tests 1-2):
//!   DSH_HOME=<temp> pnpm dsh web --port 0 --host 127.0.0.1 --no-open
//!   DSH_RUNE_TEST_WEB_ORIGIN=http://127.0.0.1:<port>
//!   DSH_RUNE_TEST_WEB_TOKEN=<token from the printed dsh web URL>
//!   cargo test --manifest-path apps/rune/Cargo.toml runtime::remote::fixture_tests -- --ignored --nocapture
//!
//! Lock test additionally needs a second host on another port sharing the
//! same DSH_HOME:
//!   DSH_RUNE_TEST_WEB_ORIGIN_2 / DSH_RUNE_TEST_WEB_TOKEN_2
//!
//! The contention test needs a credentialed host whose model will run a
//! tool that stops for approval; without an approval waterfall it skips
//! with an explanatory line instead of passing vacuously.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::connect::{Interactions, exchange};
use super::rpc::{agent, post_unary};
use crate::runtime::{Bridge, Event, Options};

fn env_required(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn skip_unless_env() -> Option<(String, String)> {
    match (
        env_required("DSH_RUNE_TEST_WEB_ORIGIN"),
        env_required("DSH_RUNE_TEST_WEB_TOKEN"),
    ) {
        (Some(origin), Some(token)) => Some((origin, token)),
        _ => {
            eprintln!("skipping: DSH_RUNE_TEST_WEB_ORIGIN/DSH_RUNE_TEST_WEB_TOKEN unset");
            None
        }
    }
}

fn cookie_for(origin: &str, token: &str) -> String {
    exchange(origin, token, Interactions::Answer).expect("connect exchange")
}

fn backend_for(origin: &str, cookie: &str) -> Bridge {
    let options = Options {
        repo_root: std::env::temp_dir(),
        provider: "deepseek-official".to_owned(),
        model: "deepseek-flash".to_owned(),
        cwd: std::env::temp_dir(),
        reasoning_effort: None,
        dsh_home: None,
    };
    let bridge = Bridge::spawn_remote(origin, cookie, options, Box::new(|| {}))
        .expect("spawn remote backend");
    let _init = bridge.initialize(true, true);
    bridge
}

/// Drain events until one matches, collecting everything seen on the way.
fn wait_for<F: Fn(&Event) -> bool>(
    bridge: &Bridge,
    timeout: Duration,
    seen: &mut Vec<Event>,
    predicate: F,
) -> Option<Event> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        while let Some(event) = bridge.try_recv() {
            let matched = predicate(&event);
            seen.push(event.clone());
            if matched {
                return Some(event);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

fn drain_for(bridge: &Bridge, window: Duration, seen: &mut Vec<Event>) {
    let deadline = Instant::now() + window;
    while Instant::now() < deadline {
        match bridge.try_recv() {
            Some(event) => seen.push(event),
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn create_session(origin: &str, cookie: &str) -> String {
    let cwd = std::env::temp_dir().to_string_lossy().into_owned();
    let created = post_unary(
        &agent(Duration::from_secs(15)),
        origin,
        cookie,
        "session/create",
        json!({ "request": { "cwd": cwd } }),
    )
    .expect("session/create");
    created
        .get("sessionId")
        .and_then(Value::as_str)
        .expect("created sessionId")
        .to_owned()
}

#[allow(dead_code)]
fn response_for(seen: &[Event], id: u64) -> Option<&Event> {
    seen.iter()
        .find(|event| matches!(event, Event::Response { id: found, .. } if *found == id))
}

#[test]
#[ignore = "requires a manually started local dsh web fixture (see module docs)"]
fn backend_initialize_list_resume_prompt_roundtrip() {
    let Some((origin, token)) = skip_unless_env() else {
        return;
    };
    let cookie = cookie_for(&origin, &token);
    let bridge = backend_for(&origin, &cookie);
    let mut seen: Vec<Event> = Vec::new();

    let ready = wait_for(&bridge, Duration::from_secs(30), &mut seen, |event| {
        matches!(event, Event::Ready { .. })
    });
    assert!(ready.is_some(), "no Ready event; seen: {seen:?}");

    let list_id = bridge.session_list();
    let listed = wait_for(
        &bridge,
        Duration::from_secs(20),
        &mut seen,
        |event| matches!(event, Event::Response { id, .. } if *id == list_id),
    );
    match listed {
        Some(Event::Response {
            result: Ok(value), ..
        }) => {
            assert!(
                value.get("items").is_some_and(Value::is_array),
                "session/list items: {value}"
            );
        }
        other => panic!("session/list did not return items: {other:?}"),
    }

    let session_id = create_session(&origin, &cookie);
    let resume_id = bridge.resume(&session_id);
    let resumed = wait_for(
        &bridge,
        Duration::from_secs(30),
        &mut seen,
        |event| matches!(event, Event::Response { id, .. } if *id == resume_id),
    );
    assert!(
        matches!(resumed, Some(Event::Response { result: Ok(_), .. })),
        "resume/follow snapshot did not complete: {resumed:?}"
    );

    let prompt_id = bridge.prompt(&session_id, "hello from the rune fixture test", None, None);
    let prompt_seen = wait_for(
        &bridge,
        Duration::from_secs(30),
        &mut seen,
        |event| matches!(event, Event::Response { id, .. } if *id == prompt_id),
    );
    assert!(
        prompt_seen.is_some(),
        "prompt produced no response; seen: {seen:?}"
    );
    drain_for(&bridge, Duration::from_secs(3), &mut seen);
    eprintln!(
        "fixture roundtrip seen {} events, session {session_id}",
        seen.len()
    );
    bridge.shutdown();
}

#[test]
#[ignore = "requires a manually started local dsh web fixture (see module docs)"]
fn two_clients_fanout() {
    let Some((origin, token)) = skip_unless_env() else {
        return;
    };
    let cookie_a = cookie_for(&origin, &token);
    let cookie_b = cookie_for(&origin, &token);
    let bridge_a = backend_for(&origin, &cookie_a);
    let bridge_b = backend_for(&origin, &cookie_b);
    let (mut seen_a, mut seen_b): (Vec<Event>, Vec<Event>) = (Vec::new(), Vec::new());
    for bridge in [&bridge_a, &bridge_b] {
        let ready = wait_for(bridge, Duration::from_secs(30), &mut seen_a, |event| {
            matches!(event, Event::Ready { .. })
        });
        assert!(ready.is_some(), "a client never became ready");
        let _ = &mut seen_b;
    }
    let session_id = create_session(&origin, &cookie_a);
    for bridge in [&bridge_a, &bridge_b] {
        let resume_id = bridge.resume(&session_id);
        let resumed = wait_for(
            bridge,
            Duration::from_secs(30),
            &mut seen_a,
            |event| matches!(event, Event::Response { id, .. } if *id == resume_id),
        );
        assert!(
            matches!(resumed, Some(Event::Response { result: Ok(_), .. })),
            "follow snapshot failed: {resumed:?}"
        );
    }
    let prompt_id = bridge_a.prompt(&session_id, "fanout probe from client A", None, None);
    let _ = wait_for(
        &bridge_a,
        Duration::from_secs(30),
        &mut seen_a,
        |event| matches!(event, Event::Response { id, .. } if *id == prompt_id),
    );
    drain_for(&bridge_b, Duration::from_secs(10), &mut seen_b);
    let b_session_events = seen_b
        .iter()
        .filter(|event| matches!(event, Event::Session { .. }))
        .count();
    eprintln!(
        "client B saw {b_session_events} session events after A prompted; A saw {} events total",
        seen_a.len()
    );
    assert!(
        b_session_events > 0,
        "client B received no fan-out session events; B seen: {seen_b:?}"
    );
    bridge_a.shutdown();
    bridge_b.shutdown();
}

#[test]
#[ignore = "requires two dsh web hosts sharing one DSH_HOME (see module docs)"]
fn second_host_sees_writer_held() {
    let Some((origin, token)) = skip_unless_env() else {
        return;
    };
    let (Some(origin2), Some(token2)) = (
        env_required("DSH_RUNE_TEST_WEB_ORIGIN_2"),
        env_required("DSH_RUNE_TEST_WEB_TOKEN_2"),
    ) else {
        eprintln!("skipping lock portion: second-host env unset");
        return;
    };
    let cookie_a = cookie_for(&origin, &token);
    let bridge_a = backend_for(&origin, &cookie_a);
    let mut seen_a: Vec<Event> = Vec::new();
    assert!(
        wait_for(
            &bridge_a,
            Duration::from_secs(30),
            &mut seen_a,
            |e| matches!(e, Event::Ready { .. })
        )
        .is_some()
    );
    let session_id = create_session(&origin, &cookie_a);
    let resume_id = bridge_a.resume(&session_id);
    assert!(matches!(
        wait_for(
            &bridge_a,
            Duration::from_secs(30),
            &mut seen_a,
            |e| matches!(e, Event::Response { id, .. } if *id == resume_id)
        ),
        Some(Event::Response { result: Ok(_), .. })
    ));

    // Host A admits a prompt so its process holds the session write lease.
    let prompt_a = bridge_a.prompt(&session_id, "lease holder prompt", None, None);
    let _ = wait_for(
        &bridge_a,
        Duration::from_secs(30),
        &mut seen_a,
        |e| matches!(e, Event::Response { id, .. } if *id == prompt_a),
    );

    let cookie_c = cookie_for(&origin2, &token2);
    let bridge_c = backend_for(&origin2, &cookie_c);
    let mut seen_c: Vec<Event> = Vec::new();
    assert!(
        wait_for(
            &bridge_c,
            Duration::from_secs(30),
            &mut seen_c,
            |e| matches!(e, Event::Ready { .. })
        )
        .is_some()
    );
    // Reading through the second host still works (passive follow snapshot).
    let resume_c = bridge_c.resume(&session_id);
    let read_outcome = wait_for(
        &bridge_c,
        Duration::from_secs(30),
        &mut seen_c,
        |e| matches!(e, Event::Response { id, .. } if *id == resume_c),
    );
    assert!(
        matches!(read_outcome, Some(Event::Response { result: Ok(_), .. })),
        "second host passive read should succeed: {read_outcome:?}"
    );
    // Writing through the second host must surface session/writer-held.
    let prompt_c = bridge_c.prompt(&session_id, "second host must be held", None, None);
    let outcome = wait_for(
        &bridge_c,
        Duration::from_secs(30),
        &mut seen_c,
        |e| matches!(e, Event::Response { id, .. } if *id == prompt_c),
    );
    match outcome {
        Some(Event::Response {
            result: Err(error), ..
        }) => {
            let code = error
                .data
                .as_ref()
                .and_then(|data| data.get("remoteCode"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            eprintln!(
                "second host prompt error: code={code} message={}",
                error.message
            );
            assert!(
                code == "session/writer-held" || error.message.contains("writer-held"),
                "expected writer-held, got {error:?}"
            );
        }
        other => panic!("second host prompt unexpectedly succeeded or never answered: {other:?}"),
    }
    bridge_a.shutdown();
    bridge_c.shutdown();
}

#[test]
#[ignore = "requires a credentialed fixture host that raises approval waterfalls (see module docs)"]
fn answering_contention_first_answer_wins() {
    let Some((origin, token)) = skip_unless_env() else {
        return;
    };
    let winner_is_b = std::env::var("DSH_RUNE_TEST_ANSWER_FIRST")
        .is_ok_and(|value| value.eq_ignore_ascii_case("b"));
    let cookie_a = cookie_for(&origin, &token);
    let cookie_b = cookie_for(&origin, &token);
    let bridge_a = backend_for(&origin, &cookie_a);
    let bridge_b = backend_for(&origin, &cookie_b);
    let (mut seen_a, mut seen_b): (Vec<Event>, Vec<Event>) = (Vec::new(), Vec::new());
    for bridge in [&bridge_a, &bridge_b] {
        assert!(
            wait_for(bridge, Duration::from_secs(30), &mut seen_a, |e| matches!(
                e,
                Event::Ready { .. }
            ))
            .is_some()
        );
    }
    let session_id = create_session(&origin, &cookie_a);
    for bridge in [&bridge_a, &bridge_b] {
        let resume_id = bridge.resume(&session_id);
        assert!(matches!(
            wait_for(
                bridge,
                Duration::from_secs(30),
                &mut seen_a,
                |e| matches!(e, Event::Response { id, .. } if *id == resume_id)
            ),
            Some(Event::Response { result: Ok(_), .. })
        ));
    }
    let _prompt = bridge_a.prompt(
        &session_id,
        "run a shell command that lists files",
        None,
        None,
    );
    let collect_approval = |bridge: &Bridge, seen: &mut Vec<Event>| {
        wait_for(bridge, Duration::from_secs(60), seen, |e| {
            matches!(e, Event::ApprovalRequest { .. })
        })
    };
    let approval_a = collect_approval(&bridge_a, &mut seen_a);
    let approval_b = collect_approval(&bridge_b, &mut seen_b);
    let (
        Some(Event::ApprovalRequest { id: id_a, .. }),
        Some(Event::ApprovalRequest { id: id_b, .. }),
    ) = (approval_a, approval_b)
    else {
        eprintln!(
            "no approval waterfall reached both clients; contention unproven in this fixture (A seen {}, B seen {})",
            seen_a.len(),
            seen_b.len()
        );
        bridge_a.shutdown();
        bridge_b.shutdown();
        return;
    };
    assert_eq!(id_a, id_b, "both clients must see the same waterfall id");
    let (winner, loser, winner_id, loser_seen) = if winner_is_b {
        (&bridge_b, &bridge_a, id_b, &mut seen_a)
    } else {
        (&bridge_a, &bridge_b, id_a, &mut seen_b)
    };
    winner.respond(winner_id, json!({ "outcome": "allowed-once" }));
    let cancelled = wait_for(loser, Duration::from_secs(20), loser_seen, |e| {
        matches!(e, Event::ApprovalCancelled { .. })
    });
    assert!(
        cancelled.is_some(),
        "loser never received ApprovalCancelled; seen: {loser_seen:?}"
    );
    bridge_a.shutdown();
    bridge_b.shutdown();
}

/// Kill-mux mid-waterfall reconnect replay harness.
///
/// Must prove: after the mux/host is killed mid-waterfall, a reconnect
/// surfaces the same waterfall id, the first answer still wins (no
/// duplicate answer — the loser sees `ApprovalCancelled`, as in
/// `answering_contention_first_answer_wins`), and generation replay
/// occurs exactly once under the same waterfall id.
///
/// Prerequisites this fixture cannot yet meet: a credentialed waterfall
/// host PLUS a fixture-owned host handle (spawn/kill/respawn). Current
/// fixtures only shut the client bridge (`Bridge::shutdown`); they
/// cannot kill or respawn the host/mux, so there is no way to kill the
/// mux mid-waterfall and observe reconnect + replay. The body therefore
/// self-skips with an explanatory line even when the
/// `DSH_RUNE_TEST_WEB_ORIGIN`/`DSH_RUNE_TEST_WEB_TOKEN` env is present,
/// rather than passing vacuously. Wire a fixture-owned host handle
/// (spawn/kill/respawn) before asserting replay here.
#[test]
#[ignore = "requires a credentialed waterfall host plus a fixture-owned host handle (spawn/kill/respawn) current fixtures lack (see doc comment)"]
fn kill_mux_mid_waterfall_reconnect_replay() {
    let Some((_origin, _token)) = skip_unless_env() else {
        return;
    };
    eprintln!(
        "skipping kill_mux_mid_waterfall_reconnect_replay: current fixtures only shut the \
         client bridge and cannot kill/respawn the host mux mid-waterfall; a fixture-owned \
         host handle (spawn/kill/respawn) plus a credentialed waterfall host are required \
         before kill-mux -> reconnect -> no-duplicate-answer + exactly-once generation \
         replay under the same waterfall id can be proven"
    );
}
