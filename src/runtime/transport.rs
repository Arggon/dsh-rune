//! Worker threads behind [`super::Bridge`]: frame I/O, stderr capture, timers,
//! and process reaping.
//!
//! Everything here is internal to the runtime module. The public surface is
//! [`super::Bridge`]; this file exists so the transport stays readable and each
//! file stays small.

use std::collections::{HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::Event;
use super::backend::{Backend, INITIALIZE_TIMEOUT, Route};
use super::protocol::{
    self, Frame, LineRead, MAX_FRAME_BYTES, RpcId, request_frame, response_frame,
};

/// Number of stderr lines retained for diagnostics.
pub const STDERR_RING_LINES: usize = 200;
/// Grace for the runtime to exit after its stdin closes.
const EOF_GRACE: Duration = Duration::from_secs(6);
/// Grace after `SIGTERM` before forcing termination.
const TERM_GRACE: Duration = Duration::from_secs(3);
/// Grace after `SIGKILL` before giving up on the exit edge.
const KILL_GRACE: Duration = Duration::from_secs(3);
/// Exit polling interval during the shutdown ladder.
const POLL: Duration = Duration::from_millis(25);
/// Idle poll interval while the runtime is healthy. Reaping latency is not
/// user-visible: the reader reports a disconnect on stdout EOF.
const IDLE_POLL: Duration = Duration::from_millis(250);

/// A frame queued for the writer thread.
pub(super) enum WriteJob {
    /// One JSON-RPC frame.
    Frame(Value),
    /// Close the child's stdin so the runtime observes EOF.
    Close,
}

/// A timer request.
pub(super) enum TimerMsg {
    /// Fail this request id if its response has not arrived within `after`.
    Arm { id: u64, after: Duration },
}

/// State shared by the bridge threads.
pub(super) struct Shared {
    pub(super) events: Sender<Event>,
    pub(super) wake: Arc<dyn Fn() + Send + Sync>,
    pub(super) stderr: Arc<Mutex<VecDeque<String>>>,
    pub(super) dead: Arc<AtomicBool>,
    /// Id of the in-flight `initialize`, or `0` when none is pending.
    pub(super) initialize_id: Arc<AtomicU64>,
    /// Signals the owner thread to reap the child.
    pub(super) shutdown: Sender<()>,
}

impl Shared {
    /// Enqueue one event and wake the UI exactly once per event.
    pub(super) fn emit(&self, event: Event) {
        if self.events.send(event).is_ok() {
            (self.wake)();
        }
    }

    /// Mark the transport dead once; later calls are no-ops.
    fn mark_dead(&self) -> bool {
        self.dead
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// Emit a single [`Event::Disconnected`] carrying the stderr tail.
    pub(super) fn disconnect(&self, message: impl Into<String>) {
        if self.mark_dead() {
            // A handshake that can no longer be answered must not time out later.
            self.initialize_id.store(0, Ordering::SeqCst);
            self.emit(Event::Disconnected {
                message: message.into(),
                stderr_tail: self.stderr_text(),
            });
        }
    }

    pub(super) fn stderr_text(&self) -> String {
        join_stderr_ring(&self.stderr)
    }
}

/// The stdio backend: five worker threads around one spawned child.
///
/// The reader and writer loops are generic over their byte streams. The
/// child owner and stderr loops stay concrete here because only a local
/// child process has a pid to reap and a stderr pipe to drain.
pub(super) struct StdioBackend {
    writer: Sender<WriteJob>,
    timers: Sender<TimerMsg>,
    owner: Sender<()>,
    /// Clone of the shared stderr ring, read by `stderr_tail` (Backend trait).
    #[allow(dead_code)]
    stderr: Arc<Mutex<VecDeque<String>>>,
    initialize_id: Arc<AtomicU64>,
    dead: Arc<AtomicBool>,
    ignored_ids: Arc<Mutex<HashSet<u64>>>,
    route: Route,
}

impl StdioBackend {
    /// Start every worker thread around an already-spawned child.
    ///
    /// Returns the backend plus the event receiver Bridge owns.
    ///
    /// # Errors
    /// Returns the first thread-spawn failure; a child that was already spawned is
    /// left for the caller's error path.
    pub(super) fn start(
        child: Child,
        stdin: ChildStdin,
        stdout: ChildStdout,
        stderr: ChildStderr,
        wake: Arc<dyn Fn() + Send + Sync>,
        route: Route,
    ) -> std::io::Result<(Self, Receiver<Event>)> {
        let ignored_ids = Arc::new(Mutex::new(HashSet::new()));
        let (writer_tx, writer_rx) = mpsc::channel::<WriteJob>();
        let (event_tx, event_rx) = mpsc::channel::<Event>();
        let (timer_tx, timer_rx) = mpsc::channel::<TimerMsg>();
        let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();

        let shared = Arc::new(Shared {
            events: event_tx,
            wake,
            stderr: Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_RING_LINES))),
            dead: Arc::new(AtomicBool::new(false)),
            initialize_id: Arc::new(AtomicU64::new(0)),
            shutdown: shutdown_tx.clone(),
        });

        let reader_shared = Arc::clone(&shared);
        let reader_writer = writer_tx.clone();
        let reader_ignored = Arc::clone(&ignored_ids);
        thread::Builder::new()
            .name("dsh-runtime-reader".to_owned())
            .spawn(move || reader_loop(stdout, reader_shared, reader_writer, reader_ignored))?;

        thread::Builder::new()
            .name("dsh-runtime-writer".to_owned())
            .spawn(move || writer_loop(stdin, writer_rx))?;

        let stderr_ring = Arc::clone(&shared.stderr);
        thread::Builder::new()
            .name("dsh-runtime-stderr".to_owned())
            .spawn(move || stderr_loop(stderr, stderr_ring))?;

        let timer_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("dsh-runtime-timer".to_owned())
            .spawn(move || timer_loop(timer_rx, timer_shared))?;

        let owner_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("dsh-runtime-owner".to_owned())
            .spawn(move || owner_loop(child, shutdown_rx, owner_shared))?;

        let backend = Self {
            writer: writer_tx,
            timers: timer_tx,
            owner: shutdown_tx,
            stderr: Arc::clone(&shared.stderr),
            initialize_id: Arc::clone(&shared.initialize_id),
            dead: Arc::clone(&shared.dead),
            ignored_ids,
            route,
        };
        Ok((backend, event_rx))
    }

    fn send_frame(&self, frame: Value) {
        let _ = self.writer.send(WriteJob::Frame(frame));
    }
}

impl Backend for StdioBackend {
    fn dispatch(&self, id: u64, method: &str, params: Value) {
        self.send_frame(request_frame(id, method, Some(params)));
    }

    fn respond(&self, id: RpcId, result: Value) {
        self.send_frame(response_frame(&id, result));
    }

    fn initialize(&self, id: u64, approval_requests: bool, user_questions: bool) {
        let mut params = json!({
            "cwd": self.route.cwd.to_string_lossy(),
            "provider": self.route.provider,
            "model": self.route.model,
            "approvalRequests": approval_requests,
            "capabilities": { "userQuestions": user_questions, "assistantStream": true },
        });
        if let Some(effort) = &self.route.effort {
            params["reasoningEffort"] = json!(effort);
        }
        self.initialize_id.store(id, Ordering::SeqCst);
        if self.dead.load(Ordering::SeqCst) {
            // The transport already reported its disconnect; do not arm a timer
            // that would report a second, misleading failure ten seconds later.
            self.initialize_id.store(0, Ordering::SeqCst);
            return;
        }
        let _ = self.timers.send(TimerMsg::Arm {
            id,
            after: INITIALIZE_TIMEOUT,
        });
        self.dispatch(id, "initialize", params);
    }

    fn shutdown(&self, id: u64) {
        if let Ok(mut ignored) = self.ignored_ids.lock() {
            ignored.insert(id);
        }
        self.send_frame(request_frame(id, "shutdown", None));
        let _ = self.writer.send(WriteJob::Close);
        let _ = self.owner.send(());
    }
}

/// Read loop: classify frames, emit events, fail closed on violations.
fn reader_loop<R: Read + Send + 'static>(
    stdout: R,
    shared: Arc<Shared>,
    writer: Sender<WriteJob>,
    ignored_ids: Arc<Mutex<HashSet<u64>>>,
) {
    let mut reader = BufReader::new(stdout);
    let mut buffer = Vec::new();
    loop {
        match protocol::read_bounded_line(&mut reader, &mut buffer, MAX_FRAME_BYTES) {
            Ok(LineRead::Line(line)) => {
                if line.trim().is_empty() {
                    continue;
                }
                match protocol::classify(&line) {
                    Ok(frame) => handle_frame(frame, &shared, &writer, &ignored_ids),
                    Err(error) => {
                        let preview: String = line.chars().take(200).collect();
                        shared.disconnect(format!(
                            "protocol violation, non-JSON runtime output ({error}): {preview}"
                        ));
                        break;
                    }
                }
            }
            Ok(LineRead::TooLong) => {
                shared.disconnect(format!(
                    "protocol violation, runtime frame exceeded {MAX_FRAME_BYTES} bytes"
                ));
                break;
            }
            Ok(LineRead::Eof { .. }) => {
                shared.disconnect("runtime closed its stdout");
                break;
            }
            Err(error) => {
                shared.disconnect(format!("failed to read runtime output: {error}"));
                break;
            }
        }
    }
    // Stop the child if the stream ended for any reason; the owner thread reaps.
    let _ = writer.send(WriteJob::Close);
    let _ = shared.shutdown.send(());
}

/// Handle one frame: answer server requests, map notifications, correlate
/// responses. Never blocks on the UI.
fn handle_frame(
    frame: Frame,
    shared: &Shared,
    writer: &Sender<WriteJob>,
    ignored_ids: &Mutex<HashSet<u64>>,
) {
    match frame {
        Frame::Response { id, result, error } => {
            let RpcId::Num(id) = id else {
                return;
            };
            if shared.initialize_id.load(Ordering::SeqCst) == id {
                shared.initialize_id.store(0, Ordering::SeqCst);
                match error {
                    Some(error) => {
                        let mut message = format!("initialize failed: {error}");
                        if let Some(data) = &error.data {
                            let detail: String = data.to_string().chars().take(400).collect();
                            message.push_str(&format!(" · {detail}"));
                        }
                        shared.emit(Event::StartFailed { message });
                    }
                    None => match protocol::validate_initialize(&result) {
                        Err(message) => shared.emit(Event::StartFailed { message }),
                        Ok(()) => shared.emit(Event::Ready {
                            server_name: protocol::server_name(&result),
                        }),
                    },
                }
                return;
            }
            let ignored = ignored_ids
                .lock()
                .map(|mut ids| ids.remove(&id))
                .unwrap_or(false);
            if !ignored {
                shared.emit(Event::Response {
                    id,
                    result: match error {
                        Some(error) => Err(error),
                        None => Ok(result),
                    },
                });
            }
        }
        Frame::Request { id, method, params } => match protocol::server_call(&id, &method, &params)
        {
            protocol::ServerCall::Event(event) => shared.emit(event),
            protocol::ServerCall::Unsupported(method) => {
                let _ = writer.send(WriteJob::Frame(protocol::error_frame(
                    &id,
                    -32601,
                    &format!("method not found: {method}"),
                )));
            }
            protocol::ServerCall::Invalid(message) => {
                let _ = writer.send(WriteJob::Frame(protocol::error_frame(
                    &id,
                    -32602,
                    &format!("invalid params: {message}"),
                )));
            }
        },
        Frame::Notification { method, params } => {
            if let Some(event) = protocol::notification_event(&method, &params) {
                shared.emit(event);
            }
        }
        Frame::Ignored => {}
    }
}

/// Writer loop: serialize frames, drop stdin on close so the runtime sees EOF.
fn writer_loop<W: Write + Send + 'static>(mut stdin: W, jobs: Receiver<WriteJob>) {
    while let Ok(job) = jobs.recv() {
        match job {
            WriteJob::Frame(frame) => {
                let Ok(mut line) = serde_json::to_vec(&frame) else {
                    continue;
                };
                line.push(b'\n');
                if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
            WriteJob::Close => break,
        }
    }
    // Dropping stdin closes the pipe: the runtime treats EOF as shutdown.
}

/// Stderr loop: keep a bounded ring of diagnostic lines.
fn stderr_loop(stderr: ChildStderr, ring: Arc<Mutex<VecDeque<String>>>) {
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let text = line.trim_end().chars().take(2_000).collect::<String>();
                if let Ok(mut ring) = ring.lock() {
                    push_bounded(&mut ring, text, STDERR_RING_LINES);
                }
            }
        }
    }
}

/// Timer loop: fail a silent `initialize` after its deadline.
fn timer_loop(timers: Receiver<TimerMsg>, shared: Arc<Shared>) {
    let mut entries: Vec<(u64, Instant)> = Vec::new();
    loop {
        let next = entries.iter().map(|(_, at)| *at).min();
        let message = match next {
            None => match timers.recv() {
                Ok(message) => message,
                Err(_) => return,
            },
            Some(at) => {
                let wait = at.saturating_duration_since(Instant::now());
                match timers.recv_timeout(wait) {
                    Ok(message) => message,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let due = due_ids(Instant::now(), &entries);
                        entries.retain(|(id, _)| !due.contains(id));
                        for id in due {
                            if shared
                                .initialize_id
                                .compare_exchange(id, 0, Ordering::SeqCst, Ordering::SeqCst)
                                .is_ok()
                            {
                                shared.emit(Event::StartFailed {
                                    message:
                                        "initialize timed out waiting for the runtime handshake"
                                            .to_owned(),
                                });
                            }
                        }
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        };
        match message {
            TimerMsg::Arm { id, after } => entries.push((id, Instant::now() + after)),
        }
    }
}

/// Ids whose deadline has passed.
fn due_ids(now: Instant, entries: &[(u64, Instant)]) -> Vec<u64> {
    entries
        .iter()
        .filter(|(_, at)| *at <= now)
        .map(|(id, _)| *id)
        .collect()
}

/// Append to a ring, dropping the oldest entries past `capacity`.
fn push_bounded(ring: &mut VecDeque<String>, line: String, capacity: usize) {
    if capacity == 0 {
        return;
    }
    while ring.len() >= capacity {
        ring.pop_front();
    }
    ring.push_back(line);
}

/// Owner loop: reap the child and run the shutdown ladder on request.
fn owner_loop(mut child: Child, shutdown: Receiver<()>, shared: Arc<Shared>) {
    let mut requested = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                shared.disconnect(format!("runtime exited ({status})"));
                return;
            }
            Ok(None) => {}
            Err(error) => {
                shared.disconnect(format!("runtime status unavailable: {error}"));
                return;
            }
        }
        if !requested {
            match shutdown.try_recv() {
                Ok(()) | Err(mpsc::TryRecvError::Disconnected) => requested = true,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if requested {
            break;
        }
        thread::sleep(IDLE_POLL);
    }

    if wait_exit(&mut child, EOF_GRACE) {
        shared.disconnect("runtime exited after stdin closed");
        return;
    }
    signal(&child, "-TERM");
    if wait_exit(&mut child, TERM_GRACE) {
        shared.disconnect("runtime exited after SIGTERM");
        return;
    }
    let _ = child.kill();
    if wait_exit(&mut child, KILL_GRACE) {
        shared.disconnect("runtime exited after SIGKILL");
        return;
    }
    shared.disconnect("runtime did not exit after SIGKILL");
}

/// Poll for the exit edge within `grace`.
fn wait_exit(child: &mut Child, grace: Duration) -> bool {
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => thread::sleep(POLL),
            Err(_) => return true,
        }
    }
    false
}

/// Send `SIGTERM` without `unsafe`: the POSIX `kill` utility, no shell.
#[cfg(unix)]
fn signal(child: &Child, signal: &str) {
    let _ = Command::new("kill")
        .arg(signal)
        .arg(child.id().to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Non-Unix hosts have no portable graceful signal; the ladder falls through to
/// forced termination.
#[cfg(not(unix))]
fn signal(_child: &Child, _signal: &str) {}

fn join_stderr_ring(stderr: &Arc<Mutex<std::collections::VecDeque<String>>>) -> String {
    stderr
        .lock()
        .map(|ring| ring.iter().cloned().collect::<Vec<_>>().join("\n"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_keeps_the_last_lines() {
        let mut ring = VecDeque::new();
        for index in 0..5 {
            push_bounded(&mut ring, format!("line {index}"), 3);
        }
        assert_eq!(
            ring.iter().cloned().collect::<Vec<_>>(),
            vec!["line 2", "line 3", "line 4"]
        );
        push_bounded(&mut ring, "ignored".to_owned(), 0);
        assert_eq!(ring.len(), 3);
    }

    #[test]
    fn timer_reports_due_ids_only() {
        let now = Instant::now();
        let entries = vec![
            (1, now - Duration::from_millis(1)),
            (2, now + Duration::from_secs(5)),
            (3, now),
        ];
        assert_eq!(due_ids(now, &entries), vec![1, 3]);
    }

    #[test]
    fn disconnect_is_reported_once() {
        let (tx, rx) = mpsc::channel();
        let shared = Shared {
            events: tx,
            wake: Arc::new(|| {}),
            stderr: Arc::new(Mutex::new(VecDeque::from(["boom".to_owned()]))),
            dead: Arc::new(AtomicBool::new(false)),
            initialize_id: Arc::new(AtomicU64::new(7)),
            shutdown: mpsc::channel().0,
        };
        shared.disconnect("first");
        shared.disconnect("second");
        assert_eq!(shared.initialize_id.load(Ordering::SeqCst), 0);
        let events: Vec<Event> = rx.try_iter().collect();
        assert_eq!(events.len(), 1, "only one disconnect may be emitted");
        match &events[0] {
            Event::Disconnected {
                message,
                stderr_tail,
            } => {
                assert_eq!(message, "first");
                assert_eq!(stderr_tail, "boom");
            }
            other => panic!("expected disconnect, got {other:?}"),
        }
    }

    #[test]
    fn classifies_handled_frames_without_a_process() {
        // The dispatch helpers are exercised by protocol tests; this covers the
        // correlation rule that routes a response by numeric id only.
        assert!(matches!(
            protocol::classify(r#"{"id":3,"result":{}}"#),
            Ok(Frame::Response {
                id: RpcId::Num(3),
                ..
            })
        ));
    }
}
