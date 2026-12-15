use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunStatus {
    #[default]
    Idle,
    Starting,
    Running,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogEntry {
    pub time: u64,
    pub kind: String,
    pub summary: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TurnStatus {
    #[default]
    Running,
    Completed,
    Error(String),
    Aborted(String),
    Interrupted,
    MaxTokens,
    Blocked(String),
}

impl TurnStatus {
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolStatus {
    #[default]
    Running,
    Ok,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkflowRunStatus {
    #[default]
    Running,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl WorkflowRunStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Running => crate::t!("workflow.member_status_running"),
            Self::Completed => crate::t!("workflow.member_status_completed"),
            Self::Failed => crate::t!("workflow.member_status_failed"),
            Self::Cancelled => crate::t!("workflow.member_status_cancelled"),
            Self::Interrupted => crate::t!("workflow.member_status_interrupted"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkflowMember {
    pub seq: u64,
    pub label: String,
    pub phase: Option<String>,
    pub child_id: String,
    pub status: WorkflowRunStatus,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkflowRun {
    pub run_id: String,
    pub name: String,
    pub status: WorkflowRunStatus,
    pub members: Vec<WorkflowMember>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubCall {
    pub call_id: String,
    pub name: String,
    pub arguments: String,
    pub status: ToolStatus,
    pub result: Option<String>,
    pub error: Option<String>,
    pub started_ms: Option<u64>,
    pub finished_ms: Option<u64>,
    pub sub_calls: Vec<SubCall>,
}

#[derive(Clone, Debug)]
pub enum Item {
    User {
        id: String,
        text: String,
    },
    Assistant {
        id: String,
        text: String,
        reasoning: Option<String>,
        interrupted: bool,
        at_ms: u64,
    },
    Tool {
        call_id: String,
        name: String,
        arguments: String,
        status: ToolStatus,
        result: Option<String>,
        error: Option<String>,
        started_ms: Option<u64>,
        finished_ms: Option<u64>,
        sub_calls: Vec<SubCall>,
    },
    Notice {
        level: NoticeLevel,
        text: String,
    },
    Attempt {
        text: String,
    },
    WorkflowRun {
        run: WorkflowRun,
    },
    Compaction {
        compaction_id: String,
        status: String,
        summary: Option<String>,
        shadowed_messages: usize,
        shadowed_tokens: u64,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub input: u64,
    pub output: u64,
    pub total: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    pub provider: String,
    pub model: String,
    pub effort: Option<String>,
}

impl Route {
    pub fn label(&self) -> String {
        model_label(&self.model)
    }
}

pub fn model_label(model: &str) -> String {
    if model.is_empty() {
        return "Model".to_string();
    }
    model
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            if part.eq_ignore_ascii_case("deepseek") {
                return "DeepSeek".to_string();
            }
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut word = String::with_capacity(part.len());
                    word.extend(first.to_uppercase());
                    word.push_str(chars.as_str());
                    word
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Debug, Default)]
pub struct Turn {
    pub index: u32,
    pub step: u32,
    pub status: TurnStatus,
    pub started_at: u64,
    pub ended_at: Option<u64>,
    pub end_seq: Option<u64>,
    pub running_commands: u32,
    pub prompt: Option<String>,
    pub items: Vec<Item>,
    pub changed_files: Vec<String>,
    pub presented_files: Vec<String>,
}

impl Turn {
    pub fn is_running(&self) -> bool {
        self.status.is_running()
    }

    pub fn thought_secs(&self) -> Option<f64> {
        let at = self.items.iter().rev().find_map(|item| match item {
            Item::Assistant { at_ms, .. } => Some(*at_ms),
            _ => None,
        })?;
        (at > self.started_at).then(|| (at - self.started_at) as f64 / 1000.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideChild {
    pub id: String,
    pub created_at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreatedWorktree {
    pub path: String,
    pub branch: String,
    pub base_commit: String,
    pub repository_root: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnteredWorktree {
    pub path: String,
    pub branch: Option<String>,
    pub repository_root: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorktreeCreation {
    pub worktree: CreatedWorktree,
    pub owned: bool,
    pub seq: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub workspace: String,
    pub turns: Vec<Turn>,
    pub status: RunStatus,
    pub route: Option<Route>,
    pub permission: Option<String>,
    pub sandbox: Option<String>,
    pub plan: bool,
    pub seq: u64,
    pub usage: Usage,
    pub queued: Option<String>,
    pub unsupported: u32,
    pub updated_at: u64,
    pub review: crate::review::Review,
    pub todos: Vec<TodoItem>,
    pub card_decisions: std::collections::BTreeMap<String, CardDecision>,
    pub trajectory: crate::trajectory::Trajectory,
    pub log: Vec<LogEntry>,
    pub provisional: super::provisional::ProvisionalAttempt,
    pub preset: Option<String>,
    pub context_pressure: Option<super::context_meter::ContextPressure>,
    pub side_children: Vec<SideChild>,
    pub worktree_creations: Vec<WorktreeCreation>,
    pub worktree_entered: Vec<EnteredWorktree>,
    pub inherited_cut: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TodoStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardDecision {
    pub phase: String,
    pub error: Option<String>,
    pub pending_builds: Vec<String>,
    pub slot: Option<String>,
    pub custom_location: Option<String>,
    pub bundle_name: Option<String>,
}

impl CardDecision {
    pub fn from_event(data: &serde_json::Value) -> Self {
        let field = |key: &str| {
            data.get("data")
                .and_then(|data| data.get(key))
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        };
        Self {
            phase: data
                .get("phase")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string(),
            error: field("errorCode"),
            pending_builds: data
                .get("data")
                .and_then(|data| data.get("pendingBuilds"))
                .and_then(serde_json::Value::as_array)
                .map(|builds| {
                    builds
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            slot: field("slot"),
            custom_location: field("customLocation"),
            bundle_name: field("bundleName"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodoItem {
    pub content: String,
    pub status: TodoStatus,
}

impl Session {
    pub fn push_log(&mut self, entry: LogEntry) {
        const MAX_LOG: usize = 2_000;
        if self.log.len() >= MAX_LOG {
            self.log.remove(0);
        }
        self.log.push(entry);
    }
}

impl Session {
    pub fn new(id: impl Into<String>, workspace: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            workspace: workspace.into(),
            status: RunStatus::Starting,
            ..Self::default()
        }
    }

    pub fn turn_mut(&mut self, index: u32, at_ms: u64) -> &mut Turn {
        if let Some(pos) = self.turns.iter().position(|turn| turn.index == index) {
            return &mut self.turns[pos];
        }
        self.turns.push(Turn {
            index,
            started_at: at_ms,
            status: TurnStatus::Running,
            ..Turn::default()
        });
        let last = self.turns.len() - 1;
        &mut self.turns[last]
    }

    pub fn has_running_turn(&self) -> bool {
        self.turns.iter().any(Turn::is_running)
    }

    pub fn ensure_title(&mut self) {
        if !self.title.trim().is_empty() {
            return;
        }
        let text = self
            .turns
            .iter()
            .flat_map(|turn| &turn.items)
            .find_map(|item| match item {
                Item::User { text, .. } => Some(text.as_str()),
                _ => None,
            });
        if let Some(text) = text {
            let line = text
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or(text);
            self.title = clip(line.trim(), 56);
        }
    }

    pub fn workspace_label(&self) -> String {
        workspace_label(&self.workspace, "No workspace")
    }
}

pub fn workspace_label(path: &str, fallback: &str) -> String {
    let parts: Vec<&str> = path
        .trim_end_matches('/')
        .rsplit('/')
        .filter(|part| !part.is_empty())
        .take(2)
        .collect();
    match parts.as_slice() {
        [a, b] => format!("{b}/{a}"),
        [a] => (*a).to_string(),
        _ => fallback.to_string(),
    }
}

pub fn submitted_plan(arguments: &str) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_str(arguments).ok()?;
    let markdown = value.get("plan")?.as_str()?;
    let title = markdown
        .trim()
        .lines()
        .find(|line| line.starts_with("# "))?
        .trim_start_matches("# ")
        .trim();
    if title.is_empty() {
        return None;
    }
    Some((title.to_string(), markdown.to_string()))
}

pub fn clip(text: &str, max: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max + 1));
    for (count, ch) in text.chars().enumerate() {
        if count >= max {
            out.push('…');
            return out;
        }
        out.push(ch);
    }
    out
}

pub fn format_quote_text(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                normalized.push('\n');
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            _ => normalized.push(ch),
        }
    }
    normalized
        .split('\n')
        .map(|line| format!("> {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

impl fmt::Display for RunStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Idle => "idle",
            Self::Starting => "starting",
            Self::Running => "working",
            Self::Failed => "offline",
        };
        f.write_str(label)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct DraftQuote {
    pub offset: u32,
    pub length: u32,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

impl DraftQuote {
    pub fn end(&self) -> u32 {
        self.offset.saturating_add(self.length)
    }

    pub fn formatted(&self) -> String {
        format_quote_text(&self.text)
    }

    pub fn matches(&self, draft: &str) -> bool {
        draft_slice(draft, self.offset, self.end()) == Some(self.formatted().as_str())
    }

    pub fn preview(&self) -> String {
        let line = self
            .text
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("");
        clip(line.trim(), 48)
    }
}

pub fn utf16_len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

pub fn draft_slice(draft: &str, start: u32, end: u32) -> Option<&str> {
    if end < start {
        return None;
    }
    let a = byte_at_unit(draft, start)?;
    let b = byte_at_unit(draft, end)?;
    draft.get(a..b)
}

pub fn byte_at_unit(text: &str, units: u32) -> Option<usize> {
    let mut seen = 0u32;
    for (byte, ch) in text.char_indices() {
        if seen == units {
            return Some(byte);
        }
        if seen > units {
            return None;
        }
        seen += ch.len_utf16() as u32;
    }
    (seen == units).then_some(text.len())
}

pub fn shift_quotes(
    quotes: &mut Vec<DraftQuote>,
    edit_start: u32,
    edit_end: u32,
    delta_units: i64,
) {
    quotes.retain_mut(|quote| {
        if quote.offset >= edit_end {
            quote.offset = (i64::from(quote.offset) + delta_units).max(0) as u32;
            return true;
        }
        quote.end() <= edit_start
    });
}

pub fn valid_quotes(draft: &str, quotes: &[DraftQuote]) -> Vec<DraftQuote> {
    quotes
        .iter()
        .filter(|q| q.matches(draft))
        .cloned()
        .collect()
}

#[cfg(test)]
mod quote_tests;
