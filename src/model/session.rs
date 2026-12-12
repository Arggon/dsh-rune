//! Long-lived session state for the transcript.

use std::fmt;

/// Appearance preference; `Auto` follows the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    /// Follow the system appearance.
    #[default]
    Auto,
    /// Force the light palette.
    Light,
    /// Force the dark palette.
    Dark,
}

/// Whole-agent activity for one session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunStatus {
    /// No turn is executing.
    #[default]
    Idle,
    /// The runtime is starting or reconnecting.
    Starting,
    /// A turn is executing (or queued input is waiting to run).
    Running,
    /// The runtime died; the session is readable but cannot continue until restart.
    Failed,
}

/// One retained session event, shown in the Activity step drill-down.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LogEntry {
    /// Event time in milliseconds since the epoch.
    pub time: u64,
    /// Event discriminator, such as `tool/result`.
    pub kind: String,
    /// One-line, bounded description.
    pub summary: String,
}

/// The terminal state of one turn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TurnStatus {
    /// The turn opened and is still executing.
    #[default]
    Running,
    /// The model finished the turn normally.
    Completed,
    /// The turn failed; carries the visible reason.
    Error(String),
    /// The user or a parent agent stopped the turn.
    Aborted(String),
    /// The turn was cut off by process loss and repaired on resume.
    Interrupted,
    /// The turn stopped at the output-token cap.
    MaxTokens,
    /// The turn stopped because a dependency rejected it.
    Blocked(String),
}

impl TurnStatus {
    /// Whether the turn is still open.
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }
}

/// Whether an assistant tool invocation is still executing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolStatus {
    /// The model requested the call and no result has arrived.
    #[default]
    Running,
    /// The tool returned without `isError`.
    Ok,
    /// The tool returned `isError` or an error identity.
    Error,
}

/// Notice severity for inline timeline rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    /// Neutral context: command output, compactions, queue notices.
    Info,
    /// Recoverable warning: retries, degraded features.
    Warning,
    /// Failure: turn errors, disconnects, rejected operations.
    Error,
}

/// Settlement status of a workflow run or one of its members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkflowRunStatus {
    /// Still executing.
    #[default]
    Running,
    /// Finished successfully.
    Completed,
    /// Finished with a failure.
    Failed,
    /// Cancelled by the caller.
    Cancelled,
    /// The owning turn was abandoned before settlement.
    Interrupted,
}

impl WorkflowRunStatus {
    /// Short label for cards and exports.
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

/// One member agent of a workflow run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkflowMember {
    /// 1-based sequence within the run.
    pub seq: u64,
    /// Display label from the workflow script.
    pub label: String,
    /// Phase identity, or None when the start event omitted it.
    pub phase: Option<String>,
    /// Child session id published at start.
    pub child_id: String,
    /// Settlement state.
    pub status: WorkflowRunStatus,
}

/// One durable workflow run folded from tool-workflow events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkflowRun {
    /// Stable run identity from the events.
    pub run_id: String,
    /// Display name from run-start.
    pub name: String,
    /// Run settlement state.
    pub status: WorkflowRunStatus,
    /// Members in start order.
    pub members: Vec<WorkflowMember>,
}

/// One nested PTC sub-call dispatched inside a parent tool call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubCall {
    /// Provider-issued sub-call correlation id.
    pub call_id: String,
    /// Tool name as dispatched.
    pub name: String,
    /// JSON arguments exactly as dispatched, stringified by the reducer.
    pub arguments: String,
    /// Execution state.
    pub status: ToolStatus,
    /// Result text, capped by the reducer.
    pub result: Option<String>,
    /// Failure reason when the sub-call failed.
    pub error: Option<String>,
    /// Dispatch start time in milliseconds, when a start event was folded.
    pub started_ms: Option<u64>,
    /// Settlement time in milliseconds.
    pub finished_ms: Option<u64>,
    /// Nested sub-calls dispatched by this sub-call, in dispatch order.
    pub sub_calls: Vec<SubCall>,
}

/// One renderable row inside a turn.
#[derive(Clone, Debug)]
pub enum Item {
    /// A human prompt (chat bubble).
    User {
        /// Durable message id.
        id: String,
        /// Prompt text.
        text: String,
    },
    /// One committed assistant message (one step).
    Assistant {
        /// Durable message id.
        id: String,
        /// Visible prose.
        text: String,
        /// Reasoning content, when the route returned any.
        reasoning: Option<String>,
        /// The turn was cancelled after this prefix was delivered.
        interrupted: bool,
        /// Event time in milliseconds (used for relative labels).
        at_ms: u64,
    },
    /// One tool invocation and its result.
    Tool {
        /// Provider-issued correlation id.
        call_id: String,
        /// Tool name as called.
        name: String,
        /// Raw JSON arguments, exactly as the model produced them.
        arguments: String,
        /// Execution state.
        status: ToolStatus,
        /// Result text, capped by the reducer.
        result: Option<String>,
        /// Failure reason when the tool failed.
        error: Option<String>,
        /// Call time in milliseconds; the duration source for tool cards.
        started_ms: Option<u64>,
        /// Result time in milliseconds, when settled.
        finished_ms: Option<u64>,
        /// Nested PTC sub-calls dispatched inside this call, in dispatch order.
        sub_calls: Vec<SubCall>,
    },
    /// A system row: errors, retries, commands, compaction.
    Notice {
        /// Severity.
        level: NoticeLevel,
        /// One-line account.
        text: String,
    },
    /// A model attempt that committed no message.
    Attempt {
        /// Short account for the disclosure.
        text: String,
    },
    /// One durable workflow run and its member agents.
    WorkflowRun {
        /// Folded run state keyed by run_id.
        run: WorkflowRun,
    },
    /// One context compaction and its summary.
    Compaction {
        /// Compaction identity from the events.
        compaction_id: String,
        /// Lifecycle label: running, compacted, or failed.
        status: String,
        /// Summary text from the summary event, when it arrived.
        summary: Option<String>,
        /// Messages shadowed by the summary.
        shadowed_messages: usize,
        /// Tokens shadowed by the summary.
        shadowed_tokens: u64,
    },
}

/// Token counts for one assistant step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Uncached input tokens.
    pub input: u64,
    /// Output tokens.
    pub output: u64,
    /// Provider-reported total, when present.
    pub total: Option<u64>,
}

/// The model route a session runs on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    /// Provider id, such as `deepseek-official`.
    pub provider: String,
    /// Model id, such as `deepseek-flash`.
    pub model: String,
    /// Adapter-owned reasoning effort, when selected.
    pub effort: Option<String>,
}

impl Route {
    /// Short model label for chips and menus.
    pub fn label(&self) -> String {
        model_label(&self.model)
    }
}

/// Turn a model id into a sentence-case label: `deepseek-flash` → `DeepSeek Flash`.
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

/// One turn of the session: a user prompt and everything the agent did in response.
#[derive(Clone, Debug, Default)]
pub struct Turn {
    /// Turn number from the session log.
    pub index: u32,
    /// Current step (one model call plus its tools).
    pub step: u32,
    /// Terminal state, or `Running` while the turn executes.
    pub status: TurnStatus,
    /// Event time when the turn opened, in milliseconds.
    pub started_at: u64,
    /// Event time when the turn closed, in milliseconds.
    pub ended_at: Option<u64>,
    /// Inclusive session seq of the closing `turn/end` event.
    pub end_seq: Option<u64>,
    /// Slash commands started on this turn and not yet settled by `command/done`.
    pub running_commands: u32,
    /// First user prompt text, when the turn has one.
    pub prompt: Option<String>,
    /// Renderable rows in commit order.
    pub items: Vec<Item>,
    /// Files changed by this turn's tool results, first-seen order.
    pub changed_files: Vec<String>,
    /// Files this turn presented as deliverables, first-seen order.
    pub presented_files: Vec<String>,
}

impl Turn {
    /// Whether the turn is still open.
    pub fn is_running(&self) -> bool {
        self.status.is_running()
    }

    /// Reasoning duration for the latest assistant message, when both ends are known.
    pub fn thought_secs(&self) -> Option<f64> {
        let at = self.items.iter().rev().find_map(|item| match item {
            Item::Assistant { at_ms, .. } => Some(*at_ms),
            _ => None,
        })?;
        (at > self.started_at).then(|| (at - self.started_at) as f64 / 1000.0)
    }
}

/// One in-memory session and its transcript.
#[derive(Clone, Debug, Default)]
pub struct Session {
    /// Durable session id (the SDK mints it client-side).
    pub id: String,
    /// Durable or derived title.
    pub title: String,
    /// Absolute workspace directory recorded on the session header.
    pub workspace: String,
    /// Turns in log order.
    pub turns: Vec<Turn>,
    /// Whole-agent status.
    pub status: RunStatus,
    /// Resolved model route, when the runtime reported one.
    pub route: Option<Route>,
    /// Permission preset name, when known.
    pub permission: Option<String>,
    /// Sandbox mode, when known.
    pub sandbox: Option<String>,
    /// Whether plan mode is active.
    pub plan: bool,
    /// Highest committed event sequence observed.
    pub seq: u64,
    /// Accumulated usage across steps.
    pub usage: Usage,
    /// Prompt text queued while a turn runs.
    pub queued: Option<String>,
    /// Number of known event types the reducer skipped.
    pub unsupported: u32,
    /// Event time of the latest append, milliseconds.
    pub updated_at: u64,
    /// File changes announced by write/edit tool results, for the Review panel.
    pub review: crate::review::Review,
    /// Latest whole-list todo snapshot.
    pub todos: Vec<TodoItem>,
    /// Recorded action-card decisions by card id.
    pub card_decisions: std::collections::BTreeMap<String, CardDecision>,
    /// Turns, steps, tools, and host records derived from the same events.
    pub trajectory: crate::trajectory::Trajectory,
    /// Bounded event log shown in the Activity drill-down and filtered there.
    pub log: Vec<LogEntry>,
    /// Transient live assistant-stream state; never part of committed items.
    pub provisional: super::provisional::ProvisionalAttempt,
    /// Agent preset this session composes, when one was named or selected.
    pub preset: Option<String>,
    /// Latest Host token-meter context pressure, when the runtime reported one.
    pub context_pressure: Option<super::context_meter::ContextPressure>,
}

/// Lifecycle state of one todo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TodoStatus {
    /// Not started.
    #[default]
    Pending,
    /// Being worked on now.
    InProgress,
    /// Finished.
    Completed,
}

/// Recorded outcome of one action card.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardDecision {
    /// Host-recorded phase.
    pub phase: String,
    /// Optional failure code from the decision data.
    pub error: Option<String>,
    /// Install scripts awaiting approval, recorded by a failed plugin install.
    pub pending_builds: Vec<String>,
    /// Placement slot recorded by a personalized-page decision.
    pub slot: Option<String>,
    /// Custom placement text recorded by a personalized-page decision.
    pub custom_location: Option<String>,
    /// Reserved bundle name recorded by a personalized-page decision.
    pub bundle_name: Option<String>,
}

impl CardDecision {
    /// Fold one decision event payload into the recorded outcome fields.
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

/// One item of the agent's todo list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodoItem {
    /// Short imperative description.
    pub content: String,
    /// Lifecycle state.
    pub status: TodoStatus,
}

impl Session {
    /// Append one event to the bounded inspector log.
    pub fn push_log(&mut self, entry: LogEntry) {
        const MAX_LOG: usize = 2_000;
        if self.log.len() >= MAX_LOG {
            self.log.remove(0);
        }
        self.log.push(entry);
    }
}

impl Session {
    /// Create an empty live session with a durable id and workspace.
    pub fn new(id: impl Into<String>, workspace: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            workspace: workspace.into(),
            status: RunStatus::Starting,
            ..Self::default()
        }
    }

    /// Open a turn, or reuse the one already opened for `index`.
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

    /// Whether any turn is still open.
    pub fn has_running_turn(&self) -> bool {
        self.turns.iter().any(Turn::is_running)
    }

    /// Derive a title from the first human prompt when no title event arrives.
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

    /// Human-readable workspace label: the last two path components.
    pub fn workspace_label(&self) -> String {
        workspace_label(&self.workspace, "No workspace")
    }
}

/// Human-readable workspace label for `path`: its last two components,
/// or `fallback` when the path has none.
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

/// Read a submitted plan from raw exit_plan_mode tool arguments.
///
/// Returns the heading title and the complete Markdown, or None when the
/// arguments are not a JSON object with a text plan whose first heading
/// line starts with `# `.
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

/// Clip `text` to at most `max` characters, appending an ellipsis when shortened.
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

/// Project visible text as an ordinary Markdown blockquote, mirroring
/// Web `formatQuoteText` (`quote-text.ts`): normalize CRLF/CR to LF,
/// then prefix every line — including empty lines and lines already
/// starting with `>` — with `> `. A trailing newline yields a final
/// bare `> ` line, and the empty string yields `> `.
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

/// One atomic quote annotation over the draft text, mirroring Web
/// `DraftQuote` (`draft-editor.ts`) in UTF-16 code-unit coordinates
/// (clipboard-text projection): `text` is the selected text before
/// Markdown quote prefixes, `offset`/`length` point at the formatted
/// blockquote inside the draft, and `summary` is display-only (Rune
/// leaves it `None`; the first line drives the pill preview).
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct DraftQuote {
    /// UTF-16 offset of the formatted quote block in the draft.
    pub offset: u32,
    /// UTF-16 length of the formatted quote block.
    pub length: u32,
    /// Selected text before Markdown quote prefixes.
    pub text: String,
    /// Display-only summary; `None` previews the first line of `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

impl DraftQuote {
    /// Inclusive UTF-16 end offset.
    pub fn end(&self) -> u32 {
        self.offset.saturating_add(self.length)
    }

    /// The formatted block exactly as it sits in the draft.
    pub fn formatted(&self) -> String {
        format_quote_text(&self.text)
    }

    /// Whether the draft slice at this span still equals the formatted
    /// text. Spans failing this check are stale (edited or restored
    /// against different text) and are dropped silently.
    pub fn matches(&self, draft: &str) -> bool {
        draft_slice(draft, self.offset, self.end()) == Some(self.formatted().as_str())
    }

    /// One-line pill preview: the first non-empty line of `text`,
    /// clipped. Display-only; the draft text carries the full block.
    pub fn preview(&self) -> String {
        let line = self
            .text
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("");
        clip(line.trim(), 48)
    }
}

/// Length of `text` in UTF-16 code units (the Web clipboard-text unit).
pub fn utf16_len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

/// The `&str` slice at UTF-16 `[start, end)`, or `None` when either
/// bound falls inside a surrogate pair or past the text.
pub fn draft_slice(draft: &str, start: u32, end: u32) -> Option<&str> {
    if end < start {
        return None;
    }
    let (mut units, mut start_byte) = (0u32, None);
    for (byte, ch) in draft.char_indices() {
        if units == start {
            start_byte = Some(byte);
        }
        if units == end {
            return start_byte.map(|s| &draft[s..byte]);
        }
        units += ch.len_utf16() as u32;
    }
    if units == start {
        start_byte = Some(draft.len());
    }
    if units == end {
        start_byte.map(|s| &draft[s..])
    } else {
        None
    }
}

/// Byte offset of UTF-16 `units` in `text`, or `None` when it lands
/// inside a surrogate pair or past the text.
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

/// Conservative span maintenance after one text change. Keeps the
/// spans the Web Lexical editor keeps atomically, without tracking
/// every edit kind: a span wholly after the change shifts by
/// `delta_units`; a span the edit begins inside is dropped (its bytes
/// no longer form the formatted block); a span wholly before the
/// change, or one the edit ends exactly at its end, is kept. The
/// result is re-validated against `new_text` by the caller.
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
        if quote.end() <= edit_start {
            return true;
        }
        false
    });
}

/// Drop spans whose formatted text no longer matches the draft slice
/// at their offset (edited, restored, or hand-corrupted drafts).
/// Sent text is never affected: it is the draft text regardless.
pub fn valid_quotes(draft: &str, quotes: &[DraftQuote]) -> Vec<DraftQuote> {
    quotes.iter().filter(|q| q.matches(draft)).cloned().collect()
}

#[cfg(test)]
mod quote_tests {
    use super::*;

    fn draft_quote(offset: u32, text: &str) -> DraftQuote {
        DraftQuote {
            offset,
            length: utf16_len(&format_quote_text(text)),
            text: text.to_string(),
            summary: None,
        }
    }

    #[test]
    fn single_line() {
        assert_eq!(format_quote_text("hello"), "> hello");
    }

    #[test]
    fn multi_line_prefixes_every_line() {
        assert_eq!(format_quote_text("a\nb\nc"), "> a\n> b\n> c");
    }

    #[test]
    fn trailing_newline_yields_a_final_bare_prefix() {
        assert_eq!(format_quote_text("a\n"), "> a\n> ");
    }

    #[test]
    fn empty_lines_inside_get_a_bare_prefix() {
        assert_eq!(format_quote_text("a\n\nb"), "> a\n> \n> b");
    }

    #[test]
    fn empty_string_is_one_bare_prefix() {
        assert_eq!(format_quote_text(""), "> ");
    }

    #[test]
    fn lines_already_starting_with_gt_are_double_prefixed() {
        assert_eq!(format_quote_text("> quoted"), "> > quoted");
        assert_eq!(format_quote_text(">a\n>>b"), "> >a\n> >>b");
    }

    #[test]
    fn crlf_and_cr_normalize_to_lf() {
        assert_eq!(format_quote_text("a\r\nb\rc"), "> a\n> b\n> c");
        assert_eq!(format_quote_text("a\r\n"), "> a\n> ");
    }

    #[test]
    fn utf16_len_counts_astral_chars_as_two_units() {
        assert_eq!(utf16_len(""), 0);
        assert_eq!(utf16_len("abc"), 3);
        assert_eq!(utf16_len("é"), 1);
        assert_eq!(utf16_len("😀"), 2);
        assert_eq!(utf16_len("a😀b"), 4);
    }

    #[test]
    fn draft_slice_resolves_utf16_ranges_including_astral() {
        let draft = "a😀> hi";
        assert_eq!(draft_slice(draft, 0, 1), Some("a"));
        assert_eq!(draft_slice(draft, 1, 3), Some("😀"));
        assert_eq!(draft_slice(draft, 3, 8), Some("> hi"));
        assert_eq!(draft_slice(draft, 8, 8), Some(""));
        assert_eq!(draft_slice(draft, 2, 3), None, "inside a surrogate pair");
        assert_eq!(draft_slice(draft, 0, 99), None, "past the text");
        assert_eq!(draft_slice(draft, 5, 4), None, "inverted range");
    }

    #[test]
    fn byte_at_unit_maps_utf16_offsets_to_bytes() {
        let draft = "a😀b";
        assert_eq!(byte_at_unit(draft, 0), Some(0));
        assert_eq!(byte_at_unit(draft, 1), Some(1));
        assert_eq!(byte_at_unit(draft, 2), None, "inside a surrogate pair");
        assert_eq!(byte_at_unit(draft, 3), Some(5));
        assert_eq!(byte_at_unit(draft, 4), Some(6));
        assert_eq!(byte_at_unit(draft, 5), None);
    }

    #[test]
    fn quote_matches_only_its_exact_slice() {
        let draft = "hi > one\n> two tail";
        let quote = draft_quote(3, "one\ntwo");
        assert!(quote.matches(draft));
        let shifted = DraftQuote { offset: 4, ..quote.clone() };
        assert!(!shifted.matches(draft), "off-by-one span is stale");
        let edited = "hi > one\n> TWO tail";
        assert!(!quote.matches(edited), "edited bytes invalidate the span");
    }

    #[test]
    fn quote_preview_is_the_clipped_first_nonempty_line() {
        assert_eq!(draft_quote(0, "hello\nworld").preview(), "hello");
        assert_eq!(draft_quote(0, "\n\n  spaced  \nrest").preview(), "spaced");
        assert_eq!(
            draft_quote(0, &"x".repeat(80)).preview(),
            format!("{}…", "x".repeat(48))
        );
        assert_eq!(draft_quote(0, "").preview(), "");
    }

    #[test]
    fn shift_quotes_shifts_after_and_drops_overlapping() {
        // Draft: "> a" (0..3) then " mid " then "> b" (8..11).
        let mut quotes = vec![draft_quote(0, "a"), draft_quote(8, "b")];
        // Insert two chars at offset 3 (right after the first quote):
        // the first span ends exactly at the edit start and survives;
        // the second shifts by +2.
        shift_quotes(&mut quotes, 3, 3, 2);
        assert_eq!(quotes.len(), 2);
        assert_eq!(quotes[0].offset, 0);
        assert_eq!(quotes[1].offset, 10);
        // Deleting inside the first span drops it; the second shifts -1.
        shift_quotes(&mut quotes, 1, 2, -1);
        let remaining: Vec<u32> = quotes.iter().map(|q| q.offset).collect();
        assert_eq!(remaining, [9], "overlap dropped, later span shifted");
        // An edit covering a span wholesale drops it too.
        shift_quotes(&mut quotes, 0, 20, -20);
        assert!(quotes.is_empty());
    }

    #[test]
    fn valid_quotes_drops_mismatched_spans() {
        let good = draft_quote(0, "a");
        let bad = draft_quote(0, "b");
        let valid = valid_quotes("> a", &[good.clone(), bad]);
        assert_eq!(valid, vec![good]);
    }

    #[test]
    fn draft_quote_serde_round_trips_and_summary_is_optional() {
        let quote = draft_quote(4, "one\ntwo");
        let text = serde_json::to_string(&quote).expect("serialize");
        let loaded: DraftQuote = serde_json::from_str(&text).expect("round trip");
        assert_eq!(loaded, quote);
        assert!(!text.contains("summary"), "absent summary stays out of the wire");
        let bare: DraftQuote =
            serde_json::from_str(r#"{"offset":1,"length":2,"text":"x"}"#).expect("legacy");
        assert_eq!(bare.summary, None);
    }
}
