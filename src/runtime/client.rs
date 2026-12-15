use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use serde_json::{Value, json};

use super::backend::Backend;
use super::launch::{self, LaunchError, ProcessEnvironment};
use super::protocol::RpcId;
use super::transport;
use super::{Event, Options};

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("cannot launch the DSH runtime: {0}")]
    Launch(#[from] LaunchError),
    #[error("failed to start {program}: {source}")]
    Spawn {
        program: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("runtime process has no piped {0}")]
    MissingPipe(&'static str),
}

pub struct Bridge {
    backend: Box<dyn Backend>,
    events: std::sync::mpsc::Receiver<Event>,
    next_id: AtomicU64,
    shutting_down: AtomicBool,
}

impl Bridge {
    pub(crate) fn from_backend(
        backend: Box<dyn Backend>,
        events: std::sync::mpsc::Receiver<Event>,
    ) -> Self {
        Self {
            backend,
            events,
            next_id: AtomicU64::new(1),
            shutting_down: AtomicBool::new(false),
        }
    }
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

    #[test]
    #[ignore = "spawns the real DSH runtime; run with: cargo test -- --ignored"]
    fn spawns_initializes_and_shuts_down_a_real_runtime() {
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
            other => panic!("runtime did not become ready: {other:?}"),
        }
        bridge.shutdown();
        let disconnected = wait_for(&bridge, Duration::from_secs(15), |event| {
            matches!(event, Event::Disconnected { .. })
        });
        assert!(disconnected.is_some(), "no disconnect after shutdown");
        let _ = std::fs::remove_dir_all(&home);
    }
}
