//! The runtime bridge: one DSH SDK subprocess owned by the app.
//!
//! [`Bridge`] is the only public type here. It queues frames for a writer
//! thread, drains [`Event`]s produced by the reader thread, and exposes the
//! handshake and turn entry points. Worker threads live in
//! [`super::transport`]; wire decoding lives in [`super::protocol`].
//!
//! The bridge never blocks the UI: every method either enqueues a frame or
//! reads an already-queued event. Answers to runtime requests (approvals, user
//! questions) are sent later with [`Bridge::respond`], so the reader never waits
//! on the UI.

use std::collections::HashSet;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::launch::{self, LaunchError, ProcessEnvironment};
use super::protocol::RpcId;
use super::transport::{self, TimerMsg, WriteJob};
use super::{Event, Options};

/// Bound on the `initialize` handshake; a silent runtime fails the handshake.
pub const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(10);
/// Number of stderr lines retained for diagnostics.
pub use super::transport::STDERR_RING_LINES;

/// Why a bridge could not be created.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// Repository, entry point, or Node executable is missing.
    #[error("cannot launch the DSH runtime: {0}")]
    Launch(#[from] LaunchError),
    /// The process or one of its worker threads could not be started.
    #[error("failed to start {program}: {source}")]
    Spawn {
        /// Program (or thread) that was attempted.
        program: PathBuf,
        /// Underlying failure.
        #[source]
        source: std::io::Error,
    },
    /// A piped standard stream is unavailable after spawn.
    #[error("runtime process has no piped {0}")]
    MissingPipe(&'static str),
}

/// The running SDK runtime: queue frames, drain events, shut down cleanly.
///
/// `Bridge` is intentionally single-owner: it holds the event receiver, so it
/// is [`Send`] but not [`Sync`]. Keep it on the UI thread and call
/// [`Bridge::try_recv`] when [`Bridge::spawn`]'s wake callback fires.
pub struct Bridge {
    writer: Sender<WriteJob>,
    events: std::sync::mpsc::Receiver<Event>,
    stderr: Arc<Mutex<std::collections::VecDeque<String>>>,
    next_id: AtomicU64,
    initialize_id: Arc<AtomicU64>,
    ignored_ids: Arc<Mutex<HashSet<u64>>>,
    timers: Sender<TimerMsg>,
    shutdown: Sender<()>,
    dead: Arc<AtomicBool>,
    shutting_down: AtomicBool,
    cwd: PathBuf,
    provider: String,
    model: String,
    reasoning_effort: Option<String>,
}


impl Drop for Bridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}


mod lifecycle;
mod requests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Drain events until one matches or the deadline passes.
    fn wait_for(
        bridge: &Bridge,
        timeout: Duration,
        predicate: impl Fn(&Event) -> bool,
    ) -> Option<Event> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            while let Some(event) = bridge.try_recv() {
                if predicate(&event) {
                    return Some(event);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    /// Manual end-to-end smoke: real Node runtime, real handshake, real shutdown.
    ///
    /// Ignored by default because it needs a complete DSH checkout with
    /// `node_modules` plus a Node executable; every other test in this module is
    /// pure. Run it explicitly when the fixture above is available:
    /// `DSH_RUNE_REPO=/path/to/deepseek-harness cargo test -- --ignored`.
    #[test]
    #[ignore = "spawns the real DSH runtime; run with: cargo test -- --ignored"]
    fn spawns_initializes_and_shuts_down_a_real_runtime() {
        // Let production resolution find the checkout: the caller's hint is the
        // worktree root, which may lack `node_modules`; `DSH_RUNE_REPO` can point
        // at another checkout of the same revision.
        let worktree = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("repository root above apps/rune")
            .to_path_buf();
        let home = std::env::temp_dir().join(format!("dsh-rune-smoke-{}", std::process::id()));
        let options = Options {
            repo_root: worktree.clone(),
            provider: "deepseek-official".to_owned(),
            model: "deepseek-flash".to_owned(),
            cwd: worktree,
            reasoning_effort: None,
            dsh_home: Some(home.clone()),
        };
        let bridge = match Bridge::spawn(options, Box::new(|| {})) {
            Ok(bridge) => bridge,
            Err(StartError::Launch(error)) => {
                eprintln!("skipping: no launchable checkout ({error})");
                return;
            }
            Err(error) => panic!("spawn failed: {error}"),
        };
        let _handshake = bridge.initialize(true, true);
        let ready = wait_for(&bridge, Duration::from_secs(30), |event| {
            matches!(
                event,
                Event::Ready { .. } | Event::StartFailed { .. } | Event::Disconnected { .. }
            )
        });
        match ready {
            Some(Event::Ready { server_name }) => {
                assert_eq!(server_name, "deepseek-harness-sdk-runtime");
            }
            other => panic!(
                "runtime did not become ready: {other:?}; stderr: {}",
                bridge.stderr_tail()
            ),
        }
        bridge.shutdown();
        let disconnected = wait_for(&bridge, Duration::from_secs(15), |event| {
            matches!(event, Event::Disconnected { .. })
        });
        assert!(disconnected.is_some(), "no disconnect after shutdown");
        let _ = std::fs::remove_dir_all(&home);
    }
}
