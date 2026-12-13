//! Native bridge to the DeepSeek Harness SDK runtime.
//!
//! The DSH runtime is a Node process (`dsh --profile sdk`) that speaks
//! newline-delimited JSON-RPC 2.0 over stdio. This module owns that process:
//! [`Bridge::spawn`] launches it, [`Bridge::initialize`] performs the
//! handshake, [`Bridge::prompt`] queues turns, and [`Bridge::try_recv`] drains
//! [`Event`]s for the UI. Nothing here blocks the UI thread: frames go through
//! worker threads and approvals are answered later with [`Bridge::respond`].
//!
mod assistant_stream;
pub(crate) mod backend;
mod client;
pub(crate) mod launch;
pub(crate) mod launch_bundle;
mod protocol;
mod remote;
mod transport;

pub use client::Bridge;
pub use protocol::{
    RpcError, RpcId, bool_or, opt_str, req_str, rows_req, str_or, u64_field, u64_or,
};

/// Exchange one launch token for the signed cookie pair (pairing UI path).
/// The error text never carries the token or the cookie.
pub(crate) fn remote_connect(origin: &str, token: &str) -> Result<String, String> {
    remote::connect::exchange(origin, token, remote::connect::Interactions::Answer)
        .map_err(|error| error.to_string())
}

/// Everything the bridge needs to launch and address one runtime.
#[derive(Debug, Clone)]
pub struct Options {
    /// Checkout root that contains `apps/cli/src/bin.ts` and `node_modules`.
    ///
    /// The caller's hint is used when it is a complete checkout; otherwise the
    /// bridge falls back to `DSH_RUNE_REPO`, `DSH_INSTALL_DIR`, and an ancestor
    /// walk from [`Options::cwd`].
    pub repo_root: std::path::PathBuf,
    /// Provider route recorded for every session this runtime creates.
    ///
    /// `deepseek-official` is the profile's default route; the mounted adapters
    /// in the shipped `sdk` profile are `deepseek-official` and
    /// `deepseek-account`.
    pub provider: String,
    /// Provider-owned model id, for example `deepseek-flash` or
    /// `deepseek-v4-pro`.
    pub model: String,
    /// Absolute session working directory; must exist before the first turn.
    pub cwd: std::path::PathBuf,
    /// Adapter-owned reasoning effort (`off`, `low`, `high`, `max` for the
    /// DeepSeek routes). Omitted from the handshake when `None`.
    pub reasoning_effort: Option<String>,
    /// Harness home override; when `Some`, exported as `DSH_HOME` for the child
    /// so sessions and credentials come from that directory.
    pub dsh_home: Option<std::path::PathBuf>,
}

/// One observation from the runtime, drained with [`Bridge::try_recv`].
///
/// Events are best-effort ordered: session notifications can precede the
/// response of the request that caused them, and a disconnect terminates the
/// stream.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum Event {
    /// The `initialize` handshake succeeded.
    Ready {
        /// Wire-stable runtime identity (`deepseek-harness-sdk-runtime`).
        server_name: String,
    },
    /// The handshake failed or timed out. The child stays alive so the caller can
    /// retry with another route.
    StartFailed {
        /// Error detail, already user-readable.
        message: String,
    },
    /// One durable session-log event for `session_id`.
    ///
    /// `event` is the raw envelope `{type, seq, time, data, surfaceOp?,
    /// sourceEventSeqs?, ignorable?}`; the UI switches on `type`.
    Session {
        /// Session the event belongs to (any session in the runtime).
        session_id: String,
        /// Raw session event envelope.
        event: serde_json::Value,
    },
    /// One transient live assistant-stream frame for `session_id`.
    AssistantStream {
        /// Session the frame belongs to (any session in the runtime).
        session_id: String,
        frame: crate::model::provisional::AssistantStreamFrame,
    },
    /// Whole-agent lifecycle transition (`idle` or `running`).
    SessionStatus {
        /// Session whose agent changed state.
        session_id: String,
        /// `idle` or `running`.
        status: String,
    },
    /// The runtime asks for an approval decision. Answer with
    /// [`Bridge::respond`] using `{"outcome":"allowed-once"|"rejected"|"cancelled"}`.
    ApprovalRequest {
        /// JSON-RPC request id to echo in the response.
        id: RpcId,
        /// Session owning the operation (may be a subagent session).
        session_id: String,
        /// Tool whose operation needs the decision.
        tool_name: String,
        /// Exact tool call, when the asker had one.
        call_id: Option<String>,
        /// Asker-supplied explanation.
        reason: Option<String>,
    },
    /// The runtime asks the user a structured question. Answer with
    /// [`Bridge::respond`] using `{"answers":[…]}` or `{"cancelled":true}`.
    UserQuestion {
        /// JSON-RPC request id to echo in the response.
        id: RpcId,
        /// Runtime-minted question identity, also used by
        /// [`Event::UserQuestionCancelled`].
        request_id: String,
        /// Session whose tool is waiting.
        session_id: String,
        /// Question items: `{id, question, detail?, header?, options?, multiSelect?, intent?}`.
        questions: Vec<serde_json::Value>,
    },
    /// Another answering client settled this approval first; drop the dialog
    /// without answering. Mirrors [`Event::UserQuestionCancelled`].
    ApprovalCancelled {
        /// JSON-RPC request id from the original [`Event::ApprovalRequest`].
        id: RpcId,
    },
    /// The runtime stopped waiting for a question; drop the dialog.
    UserQuestionCancelled {
        /// Identity from the original [`Event::UserQuestion`].
        request_id: String,
    },
    /// A native command (`/compact`, `/goal`, …) finished.
    QueryCompleted {
        /// Session the command ran on.
        session_id: String,
        /// Command execution identity.
        command_id: String,
        /// Final assistant or handler text.
        final_response: String,
        /// Terminal reason (`completed`, `error`, …).
        finish_reason: String,
    },
    /// An in-process subagent child session was created.
    SubagentStarted {
        /// Delegating session.
        parent_session_id: String,
        /// New child session.
        child_session_id: String,
    },
    /// An in-process subagent run ended.
    SubagentFinished {
        /// Delegating session.
        parent_session_id: String,
        /// Child session.
        child_session_id: String,
        /// `ok` or `error`.
        status: String,
        /// Child's final assistant text, when it produced any.
        last_message: Option<String>,
    },
    /// The Host schedule task set changed (`schedule.changed`); refetch the catalog.
    ScheduleChanged,
    /// One background-job registry commit (`jobs.changed`).
    JobsChanged {
        /// Owning session; `None` for an unowned job.
        session_id: Option<String>,
        /// Job the commit touched.
        job_id: String,
        /// Commit kind (`registered`, `progress`, `stopping`, `settled`, `removed`, `output`).
        kind: String,
    },
    /// One bundle installation moved between Host phases (`plugins.install-state`).
    PluginInstallState {
        /// Installation the progress belongs to.
        request_id: String,
        /// Host phase (`installing`, `cancelling`, or `applying`).
        phase: String,
        /// One-based registry attempt position while installing.
        attempt_index: Option<u64>,
        /// Registry attempts the installation may ask while installing.
        attempt_total: Option<u64>,
    },
    /// One host `$events` notification forwarded by the remote backend
    /// (`DownlinkFrame::Emit`): a Cordis event `name` plus its `args`.
    /// The stdio backend never produces this variant; its notifications
    /// are the already-typed [`Event::ScheduleChanged`],
    /// [`Event::JobsChanged`], and [`Event::PluginInstallState`] above,
    /// and stdio has no generic path carrying these names.
    HostEmit {
        /// Cordis event name (for example `settings/document-updated`).
        name: String,
        /// Event arguments as sent by the host.
        args: serde_json::Value,
    },
    /// Response to a bridge request. The `initialize` id is reported as
    /// [`Event::Ready`]/[`Event::StartFailed`] instead.
    Response {
        /// Id returned by the request method.
        id: u64,
        /// Decoded result, or the JSON-RPC error.
        result: Result<serde_json::Value, RpcError>,
    },
    /// The transport is gone; the message carries the cause and the stderr tail.
    Disconnected {
        /// Cause, including any offending protocol line.
        message: String,
        /// Last stderr lines, for the UI's diagnostics panel.
        stderr_tail: String,
    },
}
