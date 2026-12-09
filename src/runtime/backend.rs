//! Backend seam behind Bridge: one frame-oriented request surface, two transports.
//!
//! Bridge owns request-id allocation and the Event receiver. A backend owns
//! how dispatch reaches a runtime, how server-initiated requests are answered
//! with respond, how initialize is synthesized, and what shutdown means.
//! The stdio backend (super::transport::StdioBackend) speaks JSON-RPC to a
//! child process. A gateway backend speaks the Host gateway protocol instead.
//! Both feed the same Event stream, so callers above Bridge stay neutral.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use super::protocol::RpcId;

/// Bound on the stdio initialize handshake; a silent runtime fails it.
pub const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(10);

/// Route recorded for sessions a backend creates or resumes.
#[derive(Debug, Clone)]
pub struct Route {
    /// Absolute session working directory.
    pub cwd: PathBuf,
    /// Provider route, for example deepseek-official.
    pub provider: String,
    /// Provider-owned model id.
    pub model: String,
    /// Adapter-owned reasoning effort (off, low, high, max where supported).
    pub effort: Option<String>,
}

/// One runtime transport behind Bridge.
///
/// Implementations must never block the caller: dispatch and respond enqueue
/// work for backend threads or connections, and results arrive as
/// Event::Response (or Ready/StartFailed for the initialize id) on the
/// receiver Bridge owns.
pub trait Backend: Send {
    /// Queue one request under a Bridge-allocated id.
    fn dispatch(&self, id: u64, method: &str, params: Value);

    /// Answer one server-initiated request (approval or user question),
    /// echoing its id, string ids included.
    fn respond(&self, id: RpcId, result: Value);

    /// Run the handshake for the Bridge-allocated id. Success produces
    /// Event::Ready; failure produces Event::StartFailed.
    fn initialize(&self, id: u64, approval_requests: bool, user_questions: bool);

    /// Shut this backend down. The id is a Bridge-allocated frame id a stdio
    /// backend uses for its best-effort shutdown frame (its response is
    /// ignored); a gateway backend ignores it and only disconnects. A remote
    /// backend must never shut down the host process.
    fn shutdown(&self, id: u64);

    /// Diagnostic tail (stdio stderr lines; empty for a gateway backend).
    fn stderr_tail(&self) -> String;
}
