use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;

use super::protocol::RpcId;

pub const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct Route {
    pub cwd: PathBuf,
    pub provider: String,
    pub model: String,
    pub effort: Option<String>,
}

pub trait Backend: Send {
    fn dispatch(&self, id: u64, method: &str, params: Value);

    fn respond(&self, id: RpcId, result: Value);

    fn initialize(&self, id: u64, approval_requests: bool, user_questions: bool);

    fn shutdown(&self, id: u64);
}
