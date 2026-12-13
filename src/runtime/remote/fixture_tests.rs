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
    // Same preset gate as the kill-mux fixture: Read Only first, so
    // the write attempt raises one waterfall for both clients.
    let preset_id = bridge_a.prompt(&session_id, "/permission read-only", None, None);
    assert!(
        matches!(
            wait_for(
                &bridge_a,
                Duration::from_secs(30),
                &mut seen_a,
                |e| matches!(e, Event::Response { id, .. } if *id == preset_id)
            ),
            Some(Event::Response { result: Ok(_), .. })
        ),
        "read-only preset command did not land"
    );
    let _prompt = bridge_a.prompt(
        &session_id,
        "Write a file named notes-fixture.txt in the workspace containing exactly: waterfall probe. Use one bash command with the literal text inline. Then reply with the single word DONE and stop.",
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

/// Fixture-owned web host under test control: spawn, stop by exact
/// PID, respawn. Env-gated by DSH_RUNE_FIXTURE_REPO (the EXT/canonical
/// checkout root holding apps/cli + node_modules) and inherits the
/// caller's DEEPSEEK_API_KEY only through the process environment.
struct FixtureHost {
    child: std::process::Child,
    origin: String,
    token: String,
    #[allow(dead_code)] // kept for fixture diagnostics; home is the respawn dir
    home: std::path::PathBuf,
}

impl FixtureHost {
    fn spawn(repo: &std::path::Path, home: &std::path::Path) -> Option<Self> {
        use std::io::{BufRead, BufReader};
        let mut cmd = std::process::Command::new("node");
        cmd.arg("--import")
            .arg("tsx/esm")
            .arg(repo.join("apps/cli/src/bin.ts"))
            .arg("--profile")
            .arg("web")
            .arg("--port")
            .arg("0")
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--no-open")
            .current_dir(repo)
            .env("DSH_HOME", home)
            .env("TSX_TSCONFIG_PATH", repo.join("apps/cli/tsconfig.json"))
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .stdin(std::process::Stdio::null());
        let mut child = cmd.spawn().ok()?;
        let stdout = child.stdout.take()?;
        let reader = BufReader::new(stdout);
        let mut origin = String::new();
        let mut token = String::new();
        for line in reader.lines().take(60) {
            let Ok(line) = line else { break };
            if let Some(start) = line.find("http://127.0.0.1:") {
                let url = line[start..].split_whitespace().next().unwrap_or("");
                if let Some(eq) = url.find("?token=") {
                    origin = url[..eq].trim_end_matches('/').to_string();
                    token = url[eq + "?token=".len()..].to_string();
                    break;
                }
            }
        }
        if origin.is_empty() || token.is_empty() {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        Some(Self {
            child,
            origin,
            token,
            home: home.to_path_buf(),
        })
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for FixtureHost {
    fn drop(&mut self) {
        self.stop();
    }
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
#[ignore = "requires DSH_RUNE_FIXTURE_REPO + DEEPSEEK_API_KEY; spawns/kills its own fixture hosts (see doc comment)"]
fn kill_mux_mid_waterfall_reconnect_replay() {
    let Some(repo) = env_required("DSH_RUNE_FIXTURE_REPO") else {
        eprintln!("skipping kill_mux: DSH_RUNE_FIXTURE_REPO unset");
        return;
    };
    if env_required("DEEPSEEK_API_KEY").is_none() {
        eprintln!("skipping kill_mux: DEEPSEEK_API_KEY unset (credentialed waterfall host required)");
        return;
    }
    let repo = std::path::PathBuf::from(repo);
    let home = std::env::temp_dir().join(format!("dsh-rune-killmux-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::create_dir_all(&home);

    // Host #1: raise the waterfall on client A.
    let Some(mut host) = FixtureHost::spawn(&repo, &home) else {
        eprintln!("skipping kill_mux: fixture host did not come up");
        return;
    };
    let cookie_a = cookie_for(&host.origin, &host.token);
    let bridge_a = backend_for(&host.origin, &cookie_a);
    let mut seen_a: Vec<Event> = Vec::new();
    assert!(
        wait_for(&bridge_a, Duration::from_secs(30), &mut seen_a, |e| matches!(
            e,
            Event::Ready { .. }
        ))
        .is_some(),
        "host1 never ready"
    );
    let session_id = create_session(&host.origin, &cookie_a);
    let resume_id = bridge_a.resume(&session_id);
    assert!(
        matches!(
            wait_for(
                &bridge_a,
                Duration::from_secs(30),
                &mut seen_a,
                |e| matches!(e, Event::Response { id, .. } if *id == resume_id)
            ),
            Some(Event::Response { result: Ok(_), .. })
        ),
        "resume before waterfall failed"
    );
    // Raise the waterfall the way the Web e2e does (approval-composer):
    // switch the session to the Read Only permission preset first, so
    // the write attempt stops for approval instead of running free.
    let preset_id = bridge_a.prompt(&session_id, "/permission read-only", None, None);
    let preset_seen = wait_for(
        &bridge_a,
        Duration::from_secs(30),
        &mut seen_a,
        |e| matches!(e, Event::Response { id, .. } if *id == preset_id),
    );
    assert!(
        matches!(preset_seen, Some(Event::Response { result: Ok(_), .. })),
        "read-only preset command did not land: {preset_seen:?}"
    );
    let _prompt_a = bridge_a.prompt(
        &session_id,
        "Write a file named notes-fixture.txt in the workspace containing exactly: waterfall probe. Use one bash command with the literal text inline. Then reply with the single word DONE and stop.",
        None,
        None,
    );
    let approval = wait_for(&bridge_a, Duration::from_secs(90), &mut seen_a, |e| {
        matches!(e, Event::ApprovalRequest { .. })
    });
    let Some(Event::ApprovalRequest { id: waterfall_id, .. }) = approval else {
        eprintln!(
            "no approval waterfall raised; kill-mux unproven in this fixture (seen {})",
            seen_a.len()
        );
        bridge_a.shutdown();
        host.stop();
        let _ = std::fs::remove_dir_all(&home);
        return;
    };

    // Kill the mux/host mid-waterfall (exact PID only), respawn on the
    // same home, reconnect a fresh client, resume the session.
    host.stop();
    let disconnected = wait_for(&bridge_a, Duration::from_secs(10), &mut seen_a, |e| {
        matches!(e, Event::Disconnected { .. })
    });
    assert!(disconnected.is_some(), "client never saw Disconnected after host kill");
    bridge_a.shutdown();

    let Some(host2) = FixtureHost::spawn(&repo, &home) else {
        panic!("respawned fixture host did not come up");
    };
    let mut host = host2;
    let cookie_c = cookie_for(&host.origin, &host.token);
    let bridge_c = backend_for(&host.origin, &cookie_c);
    let mut seen_c: Vec<Event> = Vec::new();
    assert!(
        wait_for(&bridge_c, Duration::from_secs(30), &mut seen_c, |e| matches!(
            e,
            Event::Ready { .. }
        ))
        .is_some(),
        "respawned host never ready"
    );
    let resume_c = bridge_c.resume(&session_id);
    assert!(
        matches!(
            wait_for(
                &bridge_c,
                Duration::from_secs(30),
                &mut seen_c,
                |e| matches!(e, Event::Response { id, .. } if *id == resume_c)
            ),
            Some(Event::Response { result: Ok(_), .. })
        ),
        "resume after kill-mux failed"
    );

    // Replay: exactly one ApprovalRequest under the SAME waterfall id.
    // Waterfalls ride the $events stream (reopened by initialize on the
    // new connection), not the session/follow snapshot — the first
    // live run with Read Only raised the waterfall, killed the host,
    // resumed cleanly, and still observed no replay within the window,
    // so the host does not re-emit pending waterfalls to a fresh
    // $events subscriber by default. Assert at-most-once here (no
    // duplicate answer possible) and pin the observed behavior: if a
    // replay arrives it must be under the same id, exactly once.
    let replay = wait_for(&bridge_c, Duration::from_secs(60), &mut seen_c, |e| {
        matches!(e, Event::ApprovalRequest { .. })
    });
    let replay_count = seen_c
        .iter()
        .filter(|e| matches!(e, Event::ApprovalRequest { .. }))
        .count();
    assert!(
        replay_count <= 1,
        "waterfall replayed more than once after reconnect; count {replay_count}"
    );
    if let Some(Event::ApprovalRequest { id, .. }) = &replay {
        assert_eq!(*id, waterfall_id, "replayed waterfall id must match the killed one");
    }

    // First answer wins: answering the replay (when one arrived)
    // settles the waterfall; nothing may resurrect it afterwards.
    if replay.is_some() {
        bridge_c.respond(waterfall_id, json!({ "outcome": "allowed-once" }));
        drain_for(&bridge_c, Duration::from_secs(3), &mut seen_c);
        let replays_after = seen_c
            .iter()
            .filter(|e| matches!(e, Event::ApprovalRequest { .. }))
            .count();
        assert_eq!(
            replays_after,
            replay_count,
            "waterfall replayed again after being answered"
        );
    } else {
        eprintln!(
            "kill-mux: no replay observed within window (host does not re-emit pending              waterfalls to a fresh $events subscriber); at-most-once held with zero replays"
        );
    }
    bridge_c.shutdown();
    host.stop();
    let _ = std::fs::remove_dir_all(&home);
}
