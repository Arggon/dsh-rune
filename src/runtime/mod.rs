//! The DSH runtime is a Node process (`dsh --profile sdk`) that speaks
//! newline-delimited JSON-RPC 2.0 over stdio.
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

pub(crate) fn remote_connect(origin: &str, token: &str) -> Result<String, String> {
    remote::connect::exchange(origin, token, remote::connect::Interactions::Answer)
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone)]
pub struct Options {
    pub repo_root: std::path::PathBuf,
    pub provider: String,
    pub model: String,
    pub cwd: std::path::PathBuf,
    pub reasoning_effort: Option<String>,
    pub dsh_home: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone)]
pub enum Event {
    #[allow(dead_code)]
    Ready {
        server_name: String,
    },
    StartFailed {
        message: String,
    },
    /// `event` is the raw envelope `{type, seq, time, data, surfaceOp?,
    /// sourceEventSeqs?, ignorable?}`; the UI switches on `type`.
    Session {
        session_id: String,
        event: serde_json::Value,
    },
    AssistantStream {
        session_id: String,
        frame: crate::model::provisional::AssistantStreamFrame,
    },
    SessionStatus {
        session_id: String,
        status: String,
    },
    #[allow(dead_code)]
    /// Answer with [`Bridge::respond`] using `{"outcome":"allowed-once"|"rejected"|"cancelled"}`.
    ApprovalRequest {
        id: RpcId,
        session_id: String,
        tool_name: String,
        call_id: Option<String>,
        reason: Option<String>,
    },
    #[allow(dead_code)]
    /// Answer with [`Bridge::respond`] using `{"answers":[…]`} or `{"cancelled":true}`.
    UserQuestion {
        id: RpcId,
        request_id: String,
        session_id: String,
        questions: Vec<serde_json::Value>,
    },
    ApprovalCancelled {
        id: RpcId,
    },
    UserQuestionCancelled {
        request_id: String,
    },
    #[allow(dead_code)]
    QueryCompleted {
        session_id: String,
        command_id: String,
        final_response: String,
        finish_reason: String,
    },
    #[allow(dead_code)]
    SubagentStarted {
        parent_session_id: String,
        child_session_id: String,
    },
    #[allow(dead_code)]
    SubagentFinished {
        parent_session_id: String,
        child_session_id: String,
        status: String,
        last_message: Option<String>,
    },
    ScheduleChanged,
    JobsChanged {
        session_id: Option<String>,
        job_id: String,
        kind: String,
    },
    PluginInstallState {
        request_id: String,
        phase: String,
        attempt_index: Option<u64>,
        attempt_total: Option<u64>,
    },
    #[allow(dead_code)]
    HostEmit {
        name: String,
        args: serde_json::Value,
    },
    Response {
        id: u64,
        result: Result<serde_json::Value, RpcError>,
    },
    Disconnected {
        message: String,
        stderr_tail: String,
    },
}
