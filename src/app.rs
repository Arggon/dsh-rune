//! Application state, runtime wiring, and the view entry point.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc;

use rune::{TextEdit, Tx, Waker};
use serde_json::{Value, json};

use crate::model::{ColorScheme, Item, RunStatus, Session};
use crate::runtime::{Bridge, Event, Options, RpcId};
use crate::theme::Theme;

/// Review page surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewTab {
    /// Local session changes.
    #[default]
    Changes,
    /// GitHub pull requests from the workspace repository.
    PullRequests,
}

/// The main surface shown inside the content card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// The active session transcript and composer.
    #[default]
    Session,
    /// Host workspace registry.
    Workspaces,
    /// Host automation (schedule) tasks.
    Automation,
    /// Composed profile plugins.
    Plugins,
    /// Configured plugin market indexes and search.
    Discover,
    /// Host skill inventory.
    Skills,
    /// File changes announced by the active session.
    Review,
    /// Embedded Chromium browser.
    Browser,
}

impl View {
    /// Sentence-case title for the panel header.
    pub fn title(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Workspaces => "Workspaces",
            Self::Automation => "Automation tasks",
            Self::Plugins => "Plugins",
            Self::Discover => "Discover",
            Self::Skills => "Skills",
            Self::Review => "Review changes",
            Self::Browser => "Browser",
        }
    }
}

/// Body shown under the session tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionTab {
    /// Transcript and composer.
    #[default]
    Chat,
    /// Turns, steps, and tool calls.
    Trajectory,
    /// Per-turn token, time, and speed table.
    Statistics,
}

impl SessionTab {
    /// Tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Trajectory => "Trajectory",
            Self::Statistics => "Statistics",
        }
    }
}

/// Panel selected inside the right inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    /// Workspace file tree and preview.
    #[default]
    Files,
    /// Goals and timeline reports.
    Timeline,
    /// Raw session event log.
    Log,
    /// Git facts, subagents, team tasks, and jobs.
    Environment,
    /// Interactive shell in the session workspace.
    Terminal,
}

impl InspectorTab {
    /// Tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Timeline => "Timeline",
            Self::Log => "Log",
            Self::Environment => "Env",
            Self::Terminal => "Term",
        }
    }
}

/// Selected page in the Settings dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    /// Appearance and paths.
    #[default]
    General,
    /// Provider routes and reasoning.
    Models,
    /// Permission, sandbox, and plan state.
    Permissions,
    /// Profile plugin summary.
    Plugins,
    /// Host plugin configuration forms.
    Config,
    /// DeepSeek account state and profile.
    Account,
    /// Runtime and launch details.
    Runtime,
    /// Profile patch and connectors.
    Profile,
}

impl SettingsTab {
    /// Tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Models => "Models",
            Self::Permissions => "Permissions",
            Self::Plugins => "Plugins",
            Self::Config => "Config",
            Self::Account => "Account",
            Self::Runtime => "Runtime",
            Self::Profile => "Profile",
        }
    }
}

/// One loaded file preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePreview {
    /// Workspace-relative path.
    pub relative: String,
    /// Decoded text.
    pub text: String,
    /// Whether the preview was cut at the size cap.
    pub truncated: bool,
}

/// Results produced by the background session-history reader.
enum HistoryEvent {
    Scanned(Vec<crate::history::SessionSummary>),
    Loaded(Box<Session>),
    Failed(String),
}

/// Results produced by the inspector reader.
enum InspectorEvent {
    Loaded {
        root: PathBuf,
        files: Vec<crate::workspace_files::FileEntry>,
        environment: crate::workspace_files::Environment,
    },
    Preview {
        relative: String,
        result: Result<(crate::workspace_files::Preview, Option<std::sync::Arc<[u8]>>), String>,
    },
}

/// Results produced by the background panel reader and plugin commands.
enum PanelEvent {
    Loaded {
        workspaces: Vec<crate::dsh_state::Workspace>,
        automation: Vec<crate::dsh_state::AutomationTask>,
        profile: Option<crate::dsh_state::ProfileInventory>,
        plugin_versions: BTreeMap<String, String>,
        connectors: Vec<crate::connectors::Connector>,
        profile_files: Option<crate::connectors::ProfileFiles>,
    },
    PluginFinished {
        action: crate::dsh_state::PluginAction,
        package: String,
        result: Result<String, String>,
    },
    /// The profile inventory could not be read.
    Failed(String),
}

/// Results produced by profile patch workers.
enum ProfileEvent {
    Loaded(Result<crate::profile_config::Patch, String>),
    Applied(Result<Option<PathBuf>, String>),
}

/// One profile patch operation executed on a worker thread.
enum ProfileJob {
    Save(String),
    Override {
        id: String,
        package: String,
        enabled: bool,
    },
    Connector(crate::profile_config::ConnectorSpec),
}

/// Transport selected in the connector dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectorTransport {
    /// Local command over stdio.
    #[default]
    Stdio,
    /// Streamable HTTP endpoint.
    Http,
}

/// Lifecycle of the SDK runtime process.
#[derive(Clone, Debug, Default)]
pub enum RuntimePhase {
    /// No runtime was started (scenes, or a headless run).
    #[default]
    Idle,
    /// The process is spawning or completing `initialize`.
    Starting,
    /// The handshake succeeded; requests may be sent.
    Ready,
    /// The process could not start, or the transport closed.
    Failed {
        /// User-facing reason, including the stderr tail when available.
        message: String,
    },
}

impl RuntimePhase {
    /// Whether prompts can be sent.
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

/// The single modal surface that may be open, plus its data.
#[derive(Clone, Debug, Default)]
pub enum Overlay {
    /// No overlay.
    #[default]
    None,
    /// A tool operation is waiting for one decision.
    Approval(ApprovalRequest),
    /// The agent asked the user a structured question.
    Question(QuestionRequest),
    /// Model route picker.
    Model,
    /// Appearance and runtime details.
    Settings,
    /// Composer action list.
    Actions,
    /// Install or remove a profile plugin by package name.
    InstallPlugin {
        /// Whether the confirmed command adds or removes the package.
        action: crate::dsh_state::PluginAction,
    },
    /// Raw profile patch editor.
    ProfileEditor,
    /// Add an MCP connector to the profile patch.
    AddConnector,
    /// Browser authorization progress for one MCP connector.
    ConnectorAuth,
    /// Confirm deletion of one scheduled task.
    DeleteSchedule {
        /// Task identity.
        id: String,
        /// Task title.
        title: String,
        /// Stored revision to send with the delete.
        updated_at: Option<String>,
    },
    /// Edit the selected workspace file.
    FileEditor,
    /// Context actions for one session.
    SessionMenu {
        /// Session identity.
        id: String,
        /// Display title.
        title: String,
    },
    /// Rename one session.
    RenameSession {
        /// Session identity.
        id: String,
    },
    /// Rename one workspace.
    RenameWorkspace {
        /// Workspace identity.
        id: String,
    },
    /// Confirm DeepSeek account sign-out.
    SignOutAccount,
    /// Optional details for one message rating.
    Feedback {
        /// `positive` or `negative`.
        rating: String,
    },
    /// Attach one image file to the next prompt.
    AttachImage,
    /// Attach one non-image file to the next prompt.
    AttachFile,
    /// About DSH Rune and the active runtime.
    About,
    /// Confirm quitting while work is active.
    ConfirmQuit,
    /// Set one credential reference.
    Credential {
        /// Reference name.
        reference: String,
    },
    /// Edit the latest prompt and replay it on a fork of the prior prefix.
    EditPrompt,
    /// Market entry long description.
    MarketDetail,
    /// One pull request's unified diff.
    PullDiff,
    /// Submit an approve or comment review for one pull request.
    PrReview {
        /// Pull request number.
        number: u64,
        /// Whether this is an approval.
        approve: bool,
    },
    /// Add one line-level review comment to a pull request.
    PrInline {
        /// Pull request number.
        number: u64,
    },
    /// Edit one queued prompt.
    EditQueued {
        /// Queued message identity.
        item: String,
    },
}

/// Live OAuth attempt shown by the connector authorization dialog.
pub struct ConnectorAuth {
    /// Connector server key.
    pub server: String,
    /// Attempt identity used for cancellation, empty before the runtime answers.
    pub attempt: String,
    /// Current attempt phase.
    pub phase: String,
    /// Authorization page, present while waiting for the browser.
    pub url: Option<String>,
    /// Redacted failure, present when the attempt failed.
    pub error: Option<String>,
}

/// One approval request from the runtime.
#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    /// JSON-RPC id to answer.
    pub rpc: RpcId,
    /// Tool name.
    pub tool_name: String,
    /// Correlated tool call, when the runtime reported one.
    pub call_id: Option<String>,
    /// Why the tool needs approval.
    pub reason: Option<String>,
}

/// One image staged for the next prompt.
#[derive(Clone, Debug)]
pub struct ImageAttachment {
    /// Display name (file name only).
    pub name: String,
    /// Verified raster MIME type.
    pub mime: String,
    /// Canonical base64 bytes.
    pub data: String,
}

/// One uploaded non-image file staged for the next prompt.
#[derive(Clone, Debug)]
pub struct FileAttachment {
    /// Display name.
    pub name: String,
    /// Staged upload receipt.
    pub receipt_id: String,
    /// Exact byte length.
    pub bytes: u64,
}

/// One structured question batch from the runtime.
#[derive(Clone, Debug)]
pub struct QuestionRequest {
    /// JSON-RPC id to answer.
    pub rpc: RpcId,
    /// Correlates cancellation.
    pub request_id: String,
    /// Questions in the batch.
    pub questions: Vec<Question>,
}

/// One question and the selected option labels.
#[derive(Clone, Debug)]
pub struct Question {
    /// Question id echoed in the answer.
    pub id: String,
    /// Question text.
    pub question: String,
    /// Supporting detail.
    pub detail: Option<String>,
    /// Short header.
    pub header: Option<String>,
    /// Selectable options.
    pub options: Vec<QuestionOption>,
    /// Whether more than one option may be selected.
    pub multi: bool,
    /// Selected labels.
    pub selected: Vec<String>,
}

/// One selectable answer.
#[derive(Clone, Debug)]
pub struct QuestionOption {
    /// Label returned to the runtime.
    pub label: String,
    /// Explanation shown under the label.
    pub description: Option<String>,
}

/// The resolved runtime launch configuration.
#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    /// Repository root that contains `apps/cli` and `node_modules`.
    pub repo_root: PathBuf,
    /// Provider route id.
    pub provider: String,
    /// Model id.
    pub model: String,
    /// Session working directory.
    pub workspace: PathBuf,
    /// Provider-owned reasoning effort, when selected.
    pub effort: Option<String>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        let repo_root = std::env::var_os("DSH_RUNE_REPO")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("DSH_INSTALL_DIR")
                    .map(PathBuf::from)
                    .and_then(|install| {
                        install
                            .parent()
                            .and_then(|apps| apps.parent())
                            .map(PathBuf::from)
                    })
            })
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let workspace = std::env::var_os("DSH_RUNE_WORKSPACE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| repo_root.clone());
        Self {
            repo_root,
            provider: std::env::var("DSH_RUNE_PROVIDER")
                .unwrap_or_else(|_| "deepseek-official".into()),
            model: std::env::var("DSH_RUNE_MODEL").unwrap_or_else(|_| "deepseek-flash".into()),
            workspace,
            effort: std::env::var("DSH_RUNE_EFFORT").ok(),
        }
    }
}

/// App state. Feature-owned data lives in named fields; the view reads it without I/O.
pub struct App {
    /// Active transcript.
    pub session: Session,
    action_card_request: Option<(u64, String, String)>,
    /// Width of the inspector dock in points.
    pub inspector_width: f32,
    /// Set once the user confirms quitting with active work.
    pub allow_quit: bool,
    draft_owner: String,
    draft_seen: String,
    /// Selected review surface.
    pub review_tab: ReviewTab,
    /// Pull requests loaded from `gh`.
    pub pull_requests: Option<Vec<crate::review::PullRequest>>,
    /// Whether pull requests are loading.
    pub prs_busy: bool,
    /// Pull-request load failure.
    pub prs_error: Option<String>,
    prs_rx: Option<mpsc::Receiver<Result<Vec<crate::review::PullRequest>, String>>>,
    /// Pull request number whose diff is open.
    pub pr_diff_number: Option<u64>,
    /// Unified diff text.
    pub pr_diff: Option<String>,
    /// Diff-load error.
    pub pr_diff_error: Option<String>,
    pr_diff_rx: Option<mpsc::Receiver<Result<String, String>>>,
    /// Comment draft for a PR review.
    pub pr_review_body: TextEdit,
    /// Whether a PR review submission is running.
    pub pr_review_busy: bool,
    pr_review_rx: Option<mpsc::Receiver<Result<(), String>>>,
    /// Inline review body.
    pub pr_inline_body: TextEdit,
    /// Inline review file path.
    pub pr_inline_path: TextEdit,
    /// Inline review line number.
    pub pr_inline_line: TextEdit,
    /// Whether an inline comment is submitting.
    pub pr_inline_busy: bool,
    pr_inline_rx: Option<mpsc::Receiver<Result<(), String>>>,
    /// Session requested by a `dsh://session/...` launch link.
    pending_session: Option<String>,
    /// Local and registry DSH versions from the last update check.
    pub update_check: Option<(String, String)>,
    /// Whether an update check is running.
    pub update_busy: bool,
    /// Update-check failure.
    pub update_error: Option<String>,
    update_rx: Option<mpsc::Receiver<Result<(String, String), String>>>,
    /// Sessions opened earlier in this process.
    pub saved: Vec<Session>,
    /// Composer buffer.
    pub draft: TextEdit,
    /// Appearance preference.
    pub scheme: ColorScheme,
    /// Whether the sidebar is expanded.
    pub sidebar_open: bool,
    /// Runtime lifecycle.
    pub phase: RuntimePhase,
    /// Transport handle, when a runtime is alive.
    pub bridge: Option<Bridge>,
    /// Launch configuration.
    pub config: RuntimeConfig,
    /// Modal surface.
    pub overlay: Overlay,
    /// Approvals waiting behind the current overlay.
    pub approval_queue: Vec<ApprovalRequest>,
    /// Expanded disclosure rows, keyed by item id.
    pub expanded: BTreeSet<String>,
    /// Transient message and the runtime clock when it should disappear.
    pub toast: Option<(String, f64)>,
    /// Whether the last send produced a queued prompt (shown until claimed).
    pub awaiting_turn: bool,
    /// Runtime clock sampled by `poll`.
    pub now: f64,
    /// Latest stderr tail, retained for the failure banner.
    pub stderr_tail: String,
    /// Waker used by the bridge.
    pub wake: Option<Waker>,
    /// Resume this session once a restarted runtime is ready.
    pub resume_on_ready: Option<String>,
    /// ID of the in-flight `initialize` request.
    pub init_request: Option<u64>,
    /// ID of the in-flight prompt request.
    pub prompt_request: Option<u64>,
    /// ID of the in-flight resume request.
    pub resume_request: Option<u64>,
    /// Prompt waiting for a resume to complete before it is dispatched.
    pending_prompt: Option<String>,
    /// Whether the active transcript came from disk and needs `session/resume`.
    pub needs_resume: bool,
    /// Persisted sessions shown in the sidebar.
    pub history: Vec<crate::history::SessionSummary>,
    history_tx: Option<mpsc::Sender<HistoryEvent>>,
    history_rx: Option<mpsc::Receiver<HistoryEvent>>,
    /// Main surface.
    pub view: View,
    /// Host workspaces, newest first.
    pub workspaces: Vec<crate::dsh_state::Workspace>,
    /// Host automation tasks.
    pub automation: Vec<crate::dsh_state::AutomationTask>,
    /// Composed profile inventory, when the runtime checkout could be read.
    pub profile: Option<crate::dsh_state::ProfileInventory>,
    /// Installed package versions by package name.
    pub plugin_versions: BTreeMap<String, String>,
    /// Latest registry versions by package, when checked.
    pub plugin_updates: Option<BTreeMap<String, String>>,
    /// Whether a registry update check is running.
    pub updates_busy: bool,
    /// Registry check failure.
    pub updates_error: Option<String>,
    /// Configured plugin market indexes.
    pub market_indexes: Option<Vec<crate::market::MarketIndex>>,
    /// Current market search page.
    pub market_page: Option<crate::market::MarketPage>,
    /// Selected index URL.
    pub market_selected: Option<String>,
    /// Selected category filter.
    pub market_category: Option<String>,
    /// Market search text.
    pub market_query: TextEdit,
    /// New index URL draft.
    pub market_index_draft: TextEdit,
    /// Market failure message.
    pub market_error: Option<String>,
    /// Open market detail document.
    pub market_detail: Option<crate::market::MarketDetail>,
    /// Whether a market request is in flight.
    pub market_busy: bool,
    market_indexes_request: Option<u64>,
    market_search_request: Option<u64>,
    market_set_request: Option<u64>,
    market_detail_request: Option<u64>,
    market_detail_name: Option<String>,
    /// Credential statuses by reference.
    pub credential_info: Option<BTreeMap<String, crate::host_state::CredentialStatus>>,
    /// Credential value draft.
    pub credential_value: TextEdit,
    /// Latest prompt edit draft.
    pub prompt_edit: TextEdit,
    credential_target: Option<String>,
    credential_describe_request: Option<u64>,
    credential_write_request: Option<u64>,
    fork_boundary: Option<u64>,
    fork_prompt: Option<String>,
    updates_rx: Option<mpsc::Receiver<BTreeMap<String, String>>>,
    /// Human-readable panel read failure.
    pub panel_error: Option<String>,
    /// Whether a panel refresh or plugin command is in flight.
    pub panel_busy: bool,
    /// Selected file in the Review panel.
    pub review_file: usize,
    /// Package currently being installed or removed.
    pub plugin_busy: Option<String>,
    /// Plugin package input buffer.
    pub plugin_field: TextEdit,
    panel_tx: Option<mpsc::Sender<PanelEvent>>,
    panel_rx: Option<mpsc::Receiver<PanelEvent>>,
    /// Working directory to apply before the next prompt.
    pending_cwd: Option<String>,
    /// ID of the in-flight working-directory request.
    pub cwd_request: Option<u64>,
    /// Selected session body tab.
    pub session_tab: SessionTab,
    /// Whether the right inspector is open.
    pub inspector_open: bool,
    /// Selected inspector tab.
    pub inspector_tab: InspectorTab,
    /// Workspace tree for the inspector.
    pub files: Vec<crate::workspace_files::FileEntry>,
    /// Git environment for the inspector.
    pub environment: crate::workspace_files::Environment,
    /// Loaded preview, when a file is selected.
    pub file_preview: Option<FilePreview>,
    /// Embedded browser host, created lazily.
    pub browser: Option<browser_pane::BrowserHost>,
    /// Active browser tab.
    pub browser_tab: Option<u64>,
    /// Browser address field.
    pub browser_url: TextEdit,
    /// Filter text for the inspector event log.
    pub log_filter: TextEdit,
    /// Decoded bytes of the selected image preview.
    pub file_image: Option<std::sync::Arc<[u8]>>,
    /// Image decoder backed by the window waker.
    pub image_cache: Option<std::sync::Arc<rune::ImageCache>>,
    /// Workspace file editor buffer.
    pub file_editor: TextEdit,
    /// Workspace-relative path being edited.
    pub file_editor_path: Option<String>,
    /// Root the edited file belongs to.
    pub file_editor_root: Option<PathBuf>,
    /// Save failure shown in the editor.
    pub file_editor_error: Option<String>,
    /// Rename dialog draft.
    pub rename_field: TextEdit,
    /// Workspace rename input.
    pub workspace_rename_field: TextEdit,
    workspace_rename_target: Option<String>,
    /// Feedback note draft.
    pub feedback_note: TextEdit,
    /// Selected feedback category.
    pub feedback_category: Option<String>,
    /// Image staged for the next prompt.
    pub attachment: Option<ImageAttachment>,
    /// Uploaded file staged for the next prompt.
    pub file_attachment: Option<FileAttachment>,
    /// Attach-image path draft.
    pub attachment_path: TextEdit,
    /// Attach-image validation error.
    pub attachment_error: Option<String>,
    /// Attach-file path draft.
    pub attach_file_path: TextEdit,
    /// Attach-file validation error.
    pub attach_file_error: Option<String>,
    file_upload_request: Option<u64>,
    pending_file_name: Option<String>,
    pending_attachment: Option<ImageAttachment>,
    pending_file_attachment: Option<FileAttachment>,
    /// Identity of the displayed queued prompt.
    pub(crate) queued_id: Option<String>,
    /// Queued-prompt editor draft.
    pub queued_edit: TextEdit,
    queued_edit_item: Option<String>,
    queued_request: Option<u64>,
    retry_request: Option<u64>,
    pub(crate) feedback_target: Option<(String, String)>,
    rename_target: Option<String>,
    rename_request: Option<u64>,
    /// Selected workspace-relative file path.
    pub selected_file: Option<String>,
    /// Root the current inspector data belongs to.
    pub inspector_root: Option<PathBuf>,
    /// Whether an inspector read is in flight.
    pub inspector_busy: bool,
    /// Configured MCP connectors from the composed profile.
    pub connectors: Vec<crate::connectors::Connector>,
    /// Profile configuration file paths.
    pub profile_files: Option<crate::connectors::ProfileFiles>,
    /// Selected Settings page.
    pub settings_tab: SettingsTab,
    /// Live PTY sessions.
    pub terminals: Vec<crate::terminal::TerminalSession>,
    /// Active terminal tab.
    pub terminal_active: usize,
    /// Static terminal screen for scenes.
    pub terminal_screen: Option<crate::terminal::Screen>,
    /// Terminal spawn failure.
    pub terminal_error: Option<String>,
    /// Live plugin inventory returned by the SDK host methods.
    pub sdk_plugins: Option<Vec<crate::host_state::SdkPlugin>>,
    /// Live connector inventory returned by the SDK host methods.
    pub sdk_connectors: Option<Vec<crate::host_state::SdkConnector>>,
    /// Live bundle inventory returned by the SDK host methods.
    pub sdk_bundles: Option<Vec<crate::host_state::SdkBundle>>,
    /// Agent preset roster returned by the SDK host methods.
    pub sdk_presets: Option<Vec<crate::host_state::SdkPreset>>,
    /// Redacted settings namespaces from the Host settings controller.
    pub settings_namespaces: Option<Vec<crate::settings_form::SettingsNamespace>>,
    /// Sidebar session search query.
    pub session_query: TextEdit,
    /// Pins, archive marks, and read positions.
    pub session_state: crate::session_state::SessionState,
    /// Terminal shell draft.
    pub terminal_shell_draft: TextEdit,
    /// Terminal scrollback draft.
    pub terminal_scrollback_draft: TextEdit,
    /// Selected namespace index.
    pub settings_selected: usize,
    /// Field drafts keyed by namespace and path.
    pub settings_edits: BTreeMap<String, TextEdit>,
    /// Settings load or save error.
    pub settings_error: Option<String>,
    /// Whether a settings write is in flight.
    pub settings_busy: bool,
    /// Schedule catalog load error.
    pub schedule_error: Option<String>,
    /// Whether a schedule action is in flight.
    pub schedule_busy: bool,
    /// DeepSeek account status.
    pub account_state: Option<crate::host_state::AccountState>,
    /// Account profile, when signed in.
    pub account_profile: Option<crate::host_state::AccountProfile>,
    /// Account wallet balances, when available.
    pub account_balance: Option<crate::host_state::AccountBalance>,
    /// Account read or sign-out error.
    pub account_error: Option<String>,
    /// Whether an account request is in flight.
    pub account_busy: bool,
    /// Unconsumed account notifications.
    pub account_notifications: Vec<crate::host_state::AccountNotification>,
    /// Slash commands for the current session.
    pub commands: Vec<crate::host_state::CommandInfo>,
    /// Message feedback for the current session.
    pub feedback: BTreeMap<String, crate::host_state::FeedbackItem>,
    /// Host skill inventory.
    pub skills: Option<Vec<crate::host_state::SkillInfo>>,
    plugins_request: Option<u64>,
    connectors_request: Option<u64>,
    bundles_request: Option<u64>,
    presets_request: Option<u64>,
    bundle_toggle_request: Option<u64>,
    plugin_toggle_request: Option<u64>,
    plugin_install_request: Option<u64>,
    plugin_remove_request: Option<u64>,
    connector_restart_request: Option<u64>,
    connector_auth_request: Option<u64>,
    connector_auth_cancel_request: Option<u64>,
    connector_signout_request: Option<u64>,
    settings_describe_request: Option<u64>,
    settings_save_request: Option<u64>,
    schedule_catalog_request: Option<u64>,
    schedule_action_request: Option<u64>,
    account_state_request: Option<u64>,
    account_profile_request: Option<u64>,
    account_balance_request: Option<u64>,
    account_signout_request: Option<u64>,
    account_signin_request: Option<u64>,
    account_cancel_request: Option<u64>,
    account_notifications_request: Option<u64>,
    commands_request: Option<u64>,
    commands_session: Option<String>,
    feedback_list_request: Option<u64>,
    feedback_action_request: Option<u64>,
    pub(crate) skills_request: Option<u64>,
    fork_request: Option<u64>,
    fork_child: Option<String>,
    /// Authorization dialog state.
    pub connector_auth: Option<ConnectorAuth>,
    /// Raw profile patch draft.
    pub profile_draft: TextEdit,
    /// Profile patch error, retained while the editor is open.
    pub profile_error: Option<String>,
    /// Whether a profile read or apply is in flight.
    pub profile_busy: bool,
    /// Connector server name field.
    pub connector_server: TextEdit,
    /// Connector stdio command field.
    pub connector_command: TextEdit,
    /// Connector stdio arguments field.
    pub connector_args: TextEdit,
    /// Connector HTTP URL field.
    pub connector_url: TextEdit,
    /// Connector environment pairs field (`KEY=VALUE, …`).
    pub connector_env: TextEdit,
    /// Selected connector transport.
    pub connector_transport: ConnectorTransport,
    profile_tx: Option<mpsc::Sender<ProfileEvent>>,
    profile_rx: Option<mpsc::Receiver<ProfileEvent>>,
    inspector_tx: Option<mpsc::Sender<InspectorEvent>>,
    inspector_rx: Option<mpsc::Receiver<InspectorEvent>>,
}

impl Default for App {
    fn default() -> Self {
        let config = RuntimeConfig::default();
        let mut session = Session::default();
        session.workspace = config.workspace.display().to_string();
        let session_state = crate::session_state::SessionState::load();
        let inspector_width = session_state.inspector_width;
        Self {
            session,
            inspector_width,
            allow_quit: false,
            draft_owner: String::new(),
            draft_seen: String::new(),
            action_card_request: None,
            review_tab: ReviewTab::Changes,
            pull_requests: None,
            prs_busy: false,
            prs_error: None,
            prs_rx: None,
            pr_diff_number: None,
            pr_diff: None,
            pr_diff_error: None,
            pr_diff_rx: None,
            pr_review_body: TextEdit::new(""),
            pr_review_busy: false,
            pr_review_rx: None,
            pr_inline_body: TextEdit::new(""),
            pr_inline_path: TextEdit::new(""),
            pr_inline_line: TextEdit::new(""),
            pr_inline_busy: false,
            pr_inline_rx: None,
            pending_session: None,
            update_check: None,
            update_busy: false,
            update_error: None,
            update_rx: None,
            saved: Vec::new(),
            draft: TextEdit::new(""),
            scheme: ColorScheme::Auto,
            sidebar_open: true,
            phase: RuntimePhase::Idle,
            bridge: None,
            config,
            overlay: Overlay::None,
            approval_queue: Vec::new(),
            expanded: BTreeSet::new(),
            toast: None,
            awaiting_turn: false,
            now: 0.0,
            stderr_tail: String::new(),
            wake: None,
            resume_on_ready: None,
            init_request: None,
            prompt_request: None,
            resume_request: None,
            pending_prompt: None,
            needs_resume: false,
            history: Vec::new(),
            history_tx: None,
            history_rx: None,
            view: View::Session,
            workspaces: Vec::new(),
            automation: Vec::new(),
            profile: None,
            plugin_versions: BTreeMap::new(),
            plugin_updates: None,
            updates_busy: false,
            updates_error: None,
            market_indexes: None,
            market_page: None,
            market_selected: None,
            market_category: None,
            market_query: TextEdit::new(""),
            market_index_draft: TextEdit::new(""),
            market_error: None,
            market_detail: None,
            market_busy: false,
            market_indexes_request: None,
            market_search_request: None,
            market_set_request: None,
            market_detail_request: None,
            market_detail_name: None,
            credential_info: None,
            credential_value: TextEdit::new(""),
            prompt_edit: TextEdit::new(""),
            credential_target: None,
            credential_describe_request: None,
            credential_write_request: None,
            fork_boundary: None,
            fork_prompt: None,
            updates_rx: None,
            panel_error: None,
            panel_busy: false,
            review_file: 0,
            plugin_busy: None,
            plugin_field: TextEdit::new(""),
            panel_tx: None,
            panel_rx: None,
            pending_cwd: None,
            cwd_request: None,
            session_tab: SessionTab::Chat,
            inspector_open: false,
            inspector_tab: InspectorTab::Files,
            files: Vec::new(),
            environment: crate::workspace_files::Environment::default(),
            file_preview: None,
            browser: None,
            browser_tab: None,
            browser_url: TextEdit::new(""),
            log_filter: TextEdit::new(""),
            file_image: None,
            image_cache: None,
            file_editor: TextEdit::new(""),
            file_editor_path: None,
            file_editor_root: None,
            file_editor_error: None,
            rename_field: TextEdit::new(""),
            workspace_rename_field: TextEdit::new(""),
            workspace_rename_target: None,
            feedback_note: TextEdit::new(""),
            feedback_category: None,
            attachment: None,
            file_attachment: None,
            attachment_path: TextEdit::new(""),
            attachment_error: None,
            attach_file_path: TextEdit::new(""),
            attach_file_error: None,
            file_upload_request: None,
            pending_file_name: None,
            pending_attachment: None,
            pending_file_attachment: None,
            queued_id: None,
            queued_edit: TextEdit::new(""),
            queued_edit_item: None,
            queued_request: None,
            retry_request: None,
            feedback_target: None,
            rename_target: None,
            rename_request: None,
            selected_file: None,
            inspector_root: None,
            inspector_busy: false,
            connectors: Vec::new(),
            profile_files: None,
            settings_tab: SettingsTab::General,
            terminals: Vec::new(),
            terminal_active: 0,
            terminal_screen: None,
            terminal_error: None,
            sdk_plugins: None,
            sdk_connectors: None,
            sdk_bundles: None,
            sdk_presets: None,
            settings_namespaces: None,
            session_query: TextEdit::new(""),
            session_state,
            terminal_shell_draft: TextEdit::new(""),
            terminal_scrollback_draft: TextEdit::new(""),
            settings_selected: 0,
            settings_edits: BTreeMap::new(),
            settings_error: None,
            settings_busy: false,
            schedule_error: None,
            schedule_busy: false,
            account_state: None,
            account_profile: None,
            account_balance: None,
            account_error: None,
            account_busy: false,
            account_notifications: Vec::new(),
            commands: Vec::new(),
            feedback: BTreeMap::new(),
            skills: None,
            plugins_request: None,
            connectors_request: None,
            bundles_request: None,
            presets_request: None,
            bundle_toggle_request: None,
            plugin_toggle_request: None,
            plugin_install_request: None,
            plugin_remove_request: None,
            connector_restart_request: None,
            connector_auth_request: None,
            connector_auth_cancel_request: None,
            connector_signout_request: None,
            settings_describe_request: None,
            settings_save_request: None,
            schedule_catalog_request: None,
            schedule_action_request: None,
            account_state_request: None,
            account_profile_request: None,
            account_balance_request: None,
            account_signout_request: None,
            account_signin_request: None,
            account_cancel_request: None,
            account_notifications_request: None,
            commands_request: None,
            commands_session: None,
            feedback_list_request: None,
            feedback_action_request: None,
            skills_request: None,
            fork_request: None,
            fork_child: None,
            connector_auth: None,
            profile_draft: TextEdit::new(""),
            profile_error: None,
            profile_busy: false,
            connector_server: TextEdit::new(""),
            connector_command: TextEdit::new(""),
            connector_args: TextEdit::new(""),
            connector_url: TextEdit::new(""),
            connector_env: TextEdit::new(""),
            connector_transport: ConnectorTransport::Stdio,
            profile_tx: None,
            profile_rx: None,
            inspector_tx: None,
            inspector_rx: None,
        }
    }
}

impl App {
    /// The appearance for this frame.
    pub fn theme(&self, system_dark: bool) -> Theme {
        let mut theme = Theme::resolve(self.scheme, system_dark);
        let accent = match self.session_state.accent {
            1 => Some(("#8b5cf6", "#7c3aed")),
            2 => Some(("#10b981", "#059669")),
            3 => Some(("#f59e0b", "#d97706")),
            _ => None,
        };
        if let Some((accent, hover)) = accent {
            if let Some(accent) = rune::color::hex(accent) {
                theme.accent = accent;
            }
            if let Some(hover) = rune::color::hex(hover) {
                theme.accent_hover = hover;
            }
        }
        theme
    }

    /// Switch the accent preset and persist it.
    pub fn set_accent(&mut self, accent: u8, tx: &mut Tx) {
        self.session_state.accent = accent;
        self.session_state.save();
        tx.instant();
    }

    /// Open a fresh session, keeping the current one when it has content.
    pub fn new_session(&mut self) {
        if !self.session.turns.is_empty() {
            let previous = std::mem::replace(&mut self.session, Session::default());
            self.saved.insert(0, previous);
        } else {
            self.session = Session::default();
        }
        self.session.workspace = self.config.workspace.display().to_string();
        self.session.status = if self.phase.is_ready() {
            RunStatus::Idle
        } else {
            RunStatus::Starting
        };
        self.draft = TextEdit::new("");
        self.feedback.clear();
        self.feedback_list_request = None;
        self.feedback_action_request = None;
        self.overlay = Overlay::None;
        self.awaiting_turn = false;
        self.needs_resume = false;
        self.feedback.clear();
        self.feedback_list_request = None;
        self.feedback_action_request = None;
        self.pending_cwd = None;
        self.pending_prompt = None;
        self.pending_attachment = None;
        self.pending_file_attachment = None;
        self.session_tab = SessionTab::Chat;
    }

    /// Switch to a session from this process's history.
    pub fn open_saved(&mut self, index: usize) {
        if index >= self.saved.len() {
            return;
        }
        let mut next = self.saved.remove(index);
        std::mem::swap(&mut self.session, &mut next);
        if !next.turns.is_empty() {
            self.saved.insert(0, next);
        }
        self.overlay = Overlay::None;
        self.awaiting_turn = false;
        self.needs_resume = false;
    }

    /// Start the SDK runtime (called from `setup`, never from the view).
    pub fn start_runtime(&mut self) {
        let Some(wake) = self.wake.clone() else {
            self.phase = RuntimePhase::Failed {
                message: "No UI waker was installed".into(),
            };
            return;
        };
        let opts = Options {
            repo_root: self.config.repo_root.clone(),
            provider: self.config.provider.clone(),
            model: self.config.model.clone(),
            cwd: self.config.workspace.clone(),
            reasoning_effort: self.config.effort.clone(),
            dsh_home: std::env::var_os("DSH_HOME").map(PathBuf::from),
        };
        match Bridge::spawn(opts, Box::new(move || wake())) {
            Ok(bridge) => {
                let init = bridge.initialize(true, true);
                self.bridge = Some(bridge);
                self.init_request = Some(init);
                self.phase = RuntimePhase::Starting;
            }
            Err(error) => {
                self.phase = RuntimePhase::Failed {
                    message: error.to_string(),
                };
            }
        }
    }

    /// Scan persisted sessions on a worker thread; the sidebar fills in when it lands.
    pub fn start_history(&mut self) {
        let Some(home) = crate::history::home() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        self.history_tx = Some(tx.clone());
        self.history_rx = Some(rx);
        let wake = self.wake.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-history-scan".into())
            .spawn(move || {
                let summaries = crate::history::scan(&home);
                let _ = tx.send(HistoryEvent::Scanned(summaries));
                if let Some(wake) = wake {
                    wake();
                }
            });
    }

    /// Open a `dsh://session/<id>` launch link once the history scan reaches it.
    pub fn open_deep_link(&mut self, link: &str) {
        let id = link
            .strip_prefix("dsh://session/")
            .or_else(|| link.strip_prefix("dsh://sessions/"))
            .unwrap_or(link)
            .trim();
        if id.is_empty() {
            return;
        }
        self.pending_session = Some(id.to_string());
        self.try_open_pending_session();
    }

    fn try_open_pending_session(&mut self) {
        let Some(id) = self.pending_session.clone() else {
            return;
        };
        if let Some(index) = self.history.iter().position(|summary| summary.id == id) {
            self.pending_session = None;
            self.open_history(index);
        } else if let Some(index) = self.saved.iter().position(|session| session.id == id) {
            self.pending_session = None;
            self.open_saved(index);
        }
    }

    /// Load one persisted session on a worker thread.
    pub fn open_history(&mut self, index: usize) {
        let Some(summary) = self.history.get(index) else {
            return;
        };
        self.session_state.mark_read(&summary.id, summary.modified_at);
        let (Some(tx), Some(wake)) = (self.history_tx.clone(), self.wake.clone()) else {
            return;
        };
        let path = summary.path.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-history-load".into())
            .spawn(move || {
                let event = match crate::history::load(&path) {
                    Ok(session) => HistoryEvent::Loaded(Box::new(session)),
                    Err(error) => HistoryEvent::Failed(error.to_string()),
                };
                let _ = tx.send(event);
                wake();
            });
    }


    /// Open one persisted session in a separate Rune process.
    pub fn open_session_window(&mut self, id: &str) {
        if id.is_empty() {
            return;
        }
        if let Ok(executable) = std::env::current_exe() {
            let _ = std::process::Command::new(executable)
                .arg("--session")
                .arg(id)
                .spawn();
        }
    }

    /// Toggle a session pin.
    pub fn toggle_session_pin(&mut self, id: &str) {
        self.session_state.toggle_pin(id);
    }

    /// Toggle a session archive mark; the active session cannot be archived.
    pub fn toggle_session_archive(&mut self, id: &str) {
        if id == self.session.id {
            return;
        }
        self.session_state.toggle_archive(id);
    }

    /// Write the active session to a Markdown export.
    pub fn export_session(&mut self, tx: &mut Tx) {
        if self.session.id.is_empty() {
            self.notify("There is no session to export yet", tx);
            return;
        }
        match crate::export::write(&self.session) {
            Ok(path) => self.notify(format!("Exported to {}", path.display()), tx),
            Err(error) => self.notify(format!("Export · {error}"), tx),
        }
    }

    /// Copy the persisted session log into the export directory.
    pub fn export_session_archive(&mut self, tx: &mut Tx) {
        if self.session.id.is_empty() {
            self.notify("There is no session to export yet", tx);
            return;
        }
        match crate::export::archive(&self.session.id) {
            Ok(path) => self.notify(format!("Archive exported to {}", path.display()), tx),
            Err(error) => self.notify(format!("Archive export · {error}"), tx),
        }
    }

    /// Toggle desktop notifications and persist the choice.
    pub fn toggle_notifications(&mut self) {
        self.session_state.notifications = !self.session_state.notifications;
        self.session_state.save();
    }

    /// Dismiss the first-run onboarding card.
    pub fn dismiss_onboarding(&mut self) {
        self.session_state.onboarding_done = true;
        self.session_state.save();
    }

    /// Toggle attention sounds and persist the choice.
    pub fn toggle_sounds(&mut self) {
        self.session_state.sounds = !self.session_state.sounds;
        self.session_state.save();
    }

    /// Persist terminal shell and scrollback settings for new tabs.
    pub fn save_terminal_settings(&mut self, tx: &mut Tx) {
        let shell = self.terminal_shell_draft.text.trim().to_string();
        let scrollback = self
            .terminal_scrollback_draft
            .text
            .trim()
            .parse::<usize>()
            .unwrap_or(self.session_state.terminal_scrollback)
            .clamp(500, 50_000);
        self.session_state.terminal_shell = shell;
        self.session_state.terminal_scrollback = scrollback;
        self.session_state.save();
        self.notify("Terminal settings saved for new tabs", tx);
    }

    fn desktop_notification(&self, summary: &str, body: &str) {
        if !self.session_state.notifications {
            return;
        }
        let _ = std::process::Command::new("notify-send")
            .args([summary, body])
            .spawn();
        if self.session_state.sounds {
            let _ = std::process::Command::new("canberra-gtk-play")
                .args(["--id=message-new-instant"])
                .spawn();
        }
    }

    /// Open the rename dialog for one session.
    pub fn open_rename_session(&mut self, id: &str, title: &str, tx: &mut Tx) {
        self.rename_field = TextEdit::new(title);
        self.rename_target = Some(id.to_string());
        self.overlay = Overlay::RenameSession { id: id.to_string() };
        tx.focus("rename-session", true);
    }

    /// Submit the rename dialog.
    pub fn save_rename_session(&mut self, tx: &mut Tx) {
        let Some(id) = self.rename_target.clone() else {
            return;
        };
        let title = self.rename_field.text.trim().to_string();
        if title.is_empty() {
            self.notify("A session title is required", tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.rename_request = Some(bridge.rename_session(&id, &title));
        }
    }

    /// Fork the active session and prepare to open its persisted prefix.
    pub fn fork_session(&mut self, tx: &mut Tx) {
        if self.session.id.is_empty() {
            self.notify("Start a session before forking it", tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.fork_request = Some(bridge.fork_session(&self.session.id));
            self.notify("Forking session…", tx);
        }
    }


    /// Boundary seq before one turn: the prior turn's closing event, or 0.
    fn turn_boundary(&self, position: usize) -> Option<u64> {
        let turn = self.session.turns.get(position)?;
        if turn.is_running() {
            return None;
        }
        Some(
            position
                .checked_sub(1)
                .and_then(|previous| self.session.turns.get(previous))
                .and_then(|previous| previous.end_seq)
                .unwrap_or(0),
        )
    }

    /// Edit one turn's prompt and replay it on a fork of the prior prefix.
    pub fn edit_prompt_at(&mut self, position: usize, tx: &mut Tx) {
        let Some(text) = self
            .session
            .turns
            .get(position)
            .and_then(|turn| turn.prompt.clone())
        else {
            self.notify("This turn has no editable prompt", tx);
            return;
        };
        let Some(boundary) = self.turn_boundary(position) else {
            self.notify("Wait for the current turn to finish", tx);
            return;
        };
        self.prompt_edit = TextEdit::new(&text);
        self.fork_boundary = Some(boundary);
        self.overlay = Overlay::EditPrompt;
        tx.focus("prompt-edit", true);
    }

    /// Regenerate one completed turn on a fork of the prior prefix.
    pub fn regenerate_turn_at(&mut self, position: usize, tx: &mut Tx) {
        let Some(text) = self
            .session
            .turns
            .get(position)
            .and_then(|turn| turn.prompt.clone())
        else {
            self.notify("This turn has no prompt to regenerate", tx);
            return;
        };
        let Some(boundary) = self.turn_boundary(position) else {
            self.notify("Wait for the current turn to finish", tx);
            return;
        };
        self.start_fork_prompt(text, boundary, tx);
    }

    /// Submit the edited latest prompt on a fork.
    pub fn submit_prompt_edit(&mut self, tx: &mut Tx) {
        let text = self.prompt_edit.text.trim().to_string();
        if text.is_empty() {
            self.notify("Enter a prompt", tx);
            return;
        }
        let Some(boundary) = self.fork_boundary else {
            return;
        };
        self.overlay = Overlay::None;
        self.start_fork_prompt(text, boundary, tx);
    }

    fn start_fork_prompt(&mut self, text: String, boundary: u64, tx: &mut Tx) {
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            self.notify("Start a session before editing its prompt", tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.fork_prompt = Some(text);
            self.fork_request = Some(bridge.fork_session_at(&session_id, boundary));
            self.notify("Forking before the latest turn…", tx);
        }
    }

    /// Open the queued-prompt editor.
    pub fn open_edit_queued(&mut self, tx: &mut Tx) {
        let (Some(item), Some(text)) = (self.queued_id.clone(), self.session.queued.clone()) else {
            return;
        };
        self.queued_edit = TextEdit::new(text);
        self.queued_edit_item = Some(item.clone());
        self.overlay = Overlay::EditQueued { item };
        tx.focus("queued-edit", true);
    }

    /// Save the edited queued prompt.
    pub fn save_queued_edit(&mut self, tx: &mut Tx) {
        let Some(item) = self.queued_edit_item.clone() else {
            return;
        };
        let text = self.queued_edit.text.trim().to_string();
        if text.is_empty() {
            self.notify("Queued text cannot be empty", tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.queued_request = Some(bridge.queued_edit(&self.session.id, &item, &text));
        }
        self.session.queued = Some(text);
        self.overlay = Overlay::None;
    }

    /// Remove the queued prompt.
    pub fn remove_queued(&mut self, tx: &mut Tx) {
        let Some(item) = self.queued_id.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.queued_request = Some(bridge.queued_remove(&self.session.id, &item));
        }
        self.session.queued = None;
        self.queued_id = None;
        self.overlay = Overlay::None;
        self.notify("Queued prompt removed", tx);
    }

    /// Ask the Host to steer the running turn toward the queued prompt.
    pub fn steer_queued(&mut self, tx: &mut Tx) {
        let Some(item) = self.queued_id.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.queued_request = Some(bridge.queued_steer(&self.session.id, &item));
            self.notify("Steering the current turn…", tx);
        }
    }

    /// Refresh account status, then profile and balances when a grant is stored.
    pub fn request_account(&mut self) {
        if !self.phase.is_ready() || self.account_state_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.account_state_request = Some(bridge.account_state());
            self.account_busy = true;
            self.account_error = None;
        }
    }

    fn request_account_details(&mut self) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.account_profile_request.is_none() {
            self.account_profile_request = Some(bridge.account_profile("en", 0));
        }
        if self.account_balance_request.is_none() {
            self.account_balance_request = Some(bridge.account_balance("en", 0));
        }
        if self.account_notifications_request.is_none() {
            self.account_notifications_request = Some(bridge.account_notifications("en", 0));
        }
    }

    /// Remove the local account grant.
    pub fn sign_out_account(&mut self) {
        if let Some(bridge) = &self.bridge {
            self.account_signout_request = Some(bridge.account_sign_out("en", 0));
            self.account_busy = true;
        }
    }

    /// Start browser sign-in for the DeepSeek account.
    pub fn sign_in_account(&mut self) {
        if let Some(bridge) = &self.bridge {
            self.account_signin_request = Some(bridge.account_sign_in("en", 0));
            self.account_busy = true;
            self.account_error = None;
        }
    }

    /// Cancel the pending sign-in attempt.
    pub fn cancel_account_signin(&mut self) {
        let Some(attempt) = self
            .account_state
            .as_ref()
            .and_then(|state| state.attempt_id.as_deref())
        else {
            return;
        };
        let attempt = attempt.to_string();
        if let Some(bridge) = &self.bridge {
            self.account_cancel_request = Some(bridge.account_cancel_sign_in(&attempt));
            self.account_busy = true;
        }
    }

    /// Dismiss one account notification and report it.
    pub fn dismiss_account_notification(&mut self, id: &str) {
        if let Some(bridge) = &self.bridge {
            let _ = bridge.account_notification_event(id, "dismissed", "en", 0);
        }
        self.account_notifications.retain(|notification| notification.id != id);
    }

    /// Report one notification action and consume it locally.
    pub fn act_account_notification(&mut self, id: &str, target: &str, tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            let event = if target == "dismiss" {
                "dismissed"
            } else {
                "cta_clicked"
            };
            let _ = bridge.account_notification_event(id, event, "en", 0);
        }
        self.account_notifications.retain(|notification| notification.id != id);
        if target == "account" {
            self.settings_tab = SettingsTab::Account;
            self.overlay = Overlay::Settings;
            self.notify("Opened account settings", tx);
        }
    }

    /// Open an external URL in the desktop browser.
    pub fn open_url(&mut self, url: &str, tx: &mut Tx) {
        match std::process::Command::new("xdg-open").arg(url).spawn() {
            Ok(_) => self.notify("Opened in the browser", tx),
            Err(error) => self.notify(format!("Could not open the browser · {error}"), tx),
        }
    }

    /// Read one image path into a staged attachment.
    pub fn attach_image(&mut self, tx: &mut Tx) {
        let input = self.attachment_path.text.trim();
        if input.is_empty() {
            self.attachment_error = Some("Enter an image path".into());
            return;
        }
        let path = input
            .strip_prefix("~/")
            .and_then(|rest| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(rest)))
            .unwrap_or_else(|| std::path::PathBuf::from(input));
        let mime = match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png") => "image/png",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            _ => {
                self.attachment_error =
                    Some("Use a PNG, JPEG, WebP, or GIF image".into());
                return;
            }
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.attachment_error = Some(format!("Could not read the image · {error}"));
                return;
            }
        };
        if bytes.len() > 10 * 1024 * 1024 {
            self.attachment_error = Some("Images must be 10 MiB or smaller".into());
            return;
        }
        self.attachment = Some(ImageAttachment {
            name: path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("image")
                .to_string(),
            mime: mime.to_string(),
            data: base64_encode(&bytes),
        });
        self.file_attachment = None;
        self.attachment_error = None;
        self.overlay = Overlay::None;
        self.notify("Image attached", tx);
        tx.focus("composer", true);
    }

    /// Drop the staged attachment.
    pub fn clear_attachment(&mut self, tx: &mut Tx) {
        self.attachment = None;
        self.file_attachment = None;
        tx.instant();
    }

    /// Upload one non-image file for the next prompt.
    pub fn attach_file(&mut self, tx: &mut Tx) {
        let input = self.attach_file_path.text.trim();
        if input.is_empty() {
            self.attach_file_error = Some("Enter a file path".into());
            return;
        }
        let path = input
            .strip_prefix("~/")
            .and_then(|rest| {
                std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(rest))
            })
            .unwrap_or_else(|| std::path::PathBuf::from(input));
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.attach_file_error = Some(format!("Could not read the file · {error}"));
                return;
            }
        };
        if bytes.len() > 10 * 1024 * 1024 {
            self.attach_file_error = Some("Files must be 10 MiB or smaller".into());
            return;
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file")
            .to_string();
        if self.session.id.is_empty() {
            self.session.id = crate::entry::mint_session_id();
            self.session.workspace = self.config.workspace.display().to_string();
            self.session.status = RunStatus::Idle;
        }
        if let Some(bridge) = &self.bridge {
            let data = base64_encode(&bytes);
            self.file_upload_request = Some(bridge.upload_file(&self.session.id, &name, &data));
            self.pending_file_name = Some(name.clone());
            self.attach_file_error = None;
            self.attachment = None;
            self.file_attachment = None;
            self.overlay = Overlay::None;
            self.notify("Uploading file…", tx);
        } else {
            self.attach_file_error = Some("The runtime is not running".into());
        }
    }


    /// Query the npm registry for the latest version of every installed plugin package.
    pub fn check_plugin_updates(&mut self) {
        if self.updates_busy {
            return;
        }
        let Some(profile) = &self.profile else {
            return;
        };
        let packages: Vec<String> = {
            let mut names: Vec<String> = profile
                .plugins
                .iter()
                .map(|plugin| plugin.package.clone())
                .filter(|package| package.starts_with('@'))
                .collect();
            names.sort();
            names.dedup();
            names
        };
        if packages.is_empty() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.updates_rx = Some(rx);
        self.updates_busy = true;
        self.updates_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let payload = serde_json::to_string(&packages).unwrap_or_else(|_| "[]".into());
        let script = r#"const pkgs=JSON.parse(process.argv[1]); const out={}; let index=0;
async function worker(){ while(index<pkgs.length){ const name=pkgs[index++]; try { const response=await fetch(`https://registry.npmjs.org/${encodeURIComponent(name)}/latest`,{signal:AbortSignal.timeout(8000)}); if(!response.ok) continue; const body=await response.json(); if(typeof body.version==='string') out[name]=body.version; } catch {} } }
await Promise.all(Array.from({length:8},()=>worker())); console.log(JSON.stringify(out));"#;
        let _ = std::thread::Builder::new()
            .name("dsh-plugin-updates".into())
            .spawn(move || {
                let output = std::process::Command::new("node")
                    .args(["--input-type=module", "-e", script, "--", &payload])
                    .output();
                let map = match output {
                    Ok(output) if output.status.success() => {
                        serde_json::from_slice::<BTreeMap<String, String>>(&output.stdout)
                            .unwrap_or_default()
                    }
                    _ => BTreeMap::new(),
                };
                let _ = tx.send(map);
                wake();
            });
    }


    /// Compare the checkout's CLI version with the npm registry latest.
    pub fn check_update(&mut self) {
        if self.update_busy || self.update_rx.is_some() {
            return;
        }
        let local = std::fs::read_to_string(self.config.repo_root.join("apps/cli/package.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|value| value.get("version").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_busy = true;
        self.update_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let _ = std::thread::Builder::new()
            .name("dsh-update-check".into())
            .spawn(move || {
                let output = std::process::Command::new("node")
                    .args([
                        "--input-type=module",
                        "-e",
                        "const r=await fetch('https://registry.npmjs.org/@deepseek-ai%2Fdsh/latest',{signal:AbortSignal.timeout(8000)});if(!r.ok){console.error('HTTP '+r.status);process.exit(1)}const b=await r.json();console.log(b.version??'')",
                    ])
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        let latest = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if latest.is_empty() {
                            Err("the registry returned no version".to_string())
                        } else {
                            Ok(latest)
                        }
                    }
                    Ok(output) => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
                    Err(error) => Err(format!("cannot run node: {error}")),
                };
                let _ = tx.send(result.map(|latest| (local, latest)));
                wake();
            });
    }

    /// Install or repair a `dsh` launcher in the user's local bin directory.
    pub fn install_cli_command(&mut self, tx: &mut Tx) {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            self.notify("Cannot locate the home directory", tx);
            return;
        };
        let bin = home.join(".local/bin");
        if let Err(error) = std::fs::create_dir_all(&bin) {
            self.notify(format!("CLI install · {error}"), tx);
            return;
        }
        let path = bin.join("dsh");
        if path.exists() {
            let ours = std::fs::read_to_string(&path)
                .map(|text| text.contains("apps/cli/src/bin.ts"))
                .unwrap_or(false);
            if !ours {
                self.notify(format!("{} already exists and is not Rune's launcher", path.display()), tx);
                return;
            }
        }
        let repo = self.config.repo_root.display().to_string();
        let script = format!(
            "#!/bin/sh\n# Installed by DSH Rune.\nTSX_TSCONFIG_PATH=\"{repo}/apps/cli/tsconfig.json\" exec node --import tsx/esm \"{repo}/apps/cli/src/bin.ts\" \"$@\"\n"
        );
        if let Err(error) = std::fs::write(&path, script) {
            self.notify(format!("CLI install · {error}"), tx);
            return;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
        }
        self.notify(format!("Installed {}", path.display()), tx);
    }

    /// Copy a redacted diagnostics report to the clipboard.
    pub fn copy_diagnostics(&mut self, tx: &mut Tx) {
        let diagnostics = serde_json::json!({
            "app": "DSH Rune",
            "version": env!("CARGO_PKG_VERSION"),
            "phase": match &self.phase {
                RuntimePhase::Idle => "idle",
                RuntimePhase::Starting => "starting",
                RuntimePhase::Ready => "ready",
                RuntimePhase::Failed { .. } => "failed",
            },
            "provider": self.config.provider,
            "model": self.config.model,
            "effort": self.config.effort,
            "sessionId": self.session.id,
            "workspace": self.session.workspace,
            "repository": self.config.repo_root.display().to_string(),
            "dshHome": crate::history::home().map(|home| home.display().to_string()),
            "runtimeError": match &self.phase {
                RuntimePhase::Failed { message } => Some(message.clone()),
                _ => None,
            },
            "stderrTail": self.stderr_tail,
        });
        let text = serde_json::to_string_pretty(&diagnostics)
            .unwrap_or_else(|_| "diagnostics unavailable".into());
        tx.copy(text);
        self.notify("Diagnostics copied", tx);
    }

    /// Register Rune as the desktop handler for `dsh://` links.
    pub fn register_deep_links(&mut self, tx: &mut Tx) {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            self.notify("Cannot locate the home directory", tx);
            return;
        };
        let applications = home.join(".local/share/applications");
        if let Err(error) = std::fs::create_dir_all(&applications) {
            self.notify(format!("Link handler · {error}"), tx);
            return;
        }
        let Ok(binary) = std::env::current_exe() else {
            self.notify("Cannot locate the Rune binary", tx);
            return;
        };
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=DSH Rune\nComment=DeepSeek Harness desktop client\nExec=\"{}\" %u\nTerminal=false\nCategories=Development;\nMimeType=x-scheme-handler/dsh;\n",
            binary.display()
        );
        let path = applications.join("dsh-rune.desktop");
        if let Err(error) = std::fs::write(&path, entry) {
            self.notify(format!("Link handler · {error}"), tx);
            return;
        }
        let status = std::process::Command::new("xdg-mime")
            .args([
                "default",
                "dsh-rune.desktop",
                "x-scheme-handler/dsh",
            ])
            .status();
        match status {
            Ok(status) if status.success() => {
                self.notify("Registered dsh:// links", tx);
            }
            Ok(status) => {
                self.notify(format!("xdg-mime exited with {status}"), tx);
            }
            Err(error) => self.notify(format!("Cannot run xdg-mime: {error}"), tx),
        }
    }

    /// Load configured plugin market indexes.
    pub fn request_market_indexes(&mut self) {
        if self.market_indexes_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.market_busy = true;
            self.market_error = None;
            self.market_indexes_request = Some(bridge.market_indexes());
        }
    }

    /// Search the selected index with the current query.
    pub fn request_market_search(&mut self) {
        let Some(url) = self.market_selected.clone() else {
            return;
        };
        if self.market_search_request.is_some() {
            return;
        }
        let text = self.market_query.text.trim().to_string();
        if let Some(bridge) = &self.bridge {
            self.market_busy = true;
            self.market_error = None;
            self.market_search_request = Some(bridge.market_search(
                &url,
                &text,
                self.market_category.as_deref(),
                0,
                30,
            ));
        }
    }

    /// Select an index and search it.
    pub fn select_market_index(&mut self, url: &str) {
        self.market_selected = Some(url.to_string());
        self.market_category = None;
        self.request_market_search();
    }

    /// Select or clear the category filter and search again.
    pub fn select_market_category(&mut self, category: Option<String>) {
        self.market_category = category;
        self.request_market_search();
    }

    /// Open one market entry's long description.
    pub fn open_market_detail(&mut self, name: &str, version: &str, tx: &mut Tx) {
        let Some(url) = self.market_selected.clone() else {
            return;
        };
        if let Some(bridge) = &self.bridge {
            self.market_detail = None;
            self.market_detail_name = Some(name.to_string());
            self.market_detail_request =
                Some(bridge.market_detail(&url, name, version, "en"));
            self.overlay = Overlay::MarketDetail;
            self.notify(format!("Reading {name}…"), tx);
        }
    }

    /// Add the drafted index URL to the configured sources.
    pub fn add_market_index(&mut self, tx: &mut Tx) {
        let url = self.market_index_draft.text.trim().to_string();
        if url.is_empty() {
            self.notify("Enter an index URL", tx);
            return;
        }
        if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("git+") {
            self.notify("Index URLs use https://, http://, or git+", tx);
            return;
        }
        let mut urls: Vec<String> = self
            .market_indexes
            .as_ref()
            .map(|indexes| indexes.iter().map(|index| index.url.clone()).collect())
            .unwrap_or_default();
        if urls.iter().any(|existing| existing == &url) {
            self.notify("That index is already configured", tx);
            return;
        }
        urls.push(url);
        if let Some(bridge) = &self.bridge {
            self.market_set_request = Some(bridge.market_set_indexes(&urls));
            self.market_busy = true;
        }
    }

    /// Remove one configured index source.
    pub fn remove_market_index(&mut self, url: &str, _tx: &mut Tx) {
        let mut urls: Vec<String> = self
            .market_indexes
            .as_ref()
            .map(|indexes| {
                indexes
                    .iter()
                    .map(|index| index.url.clone())
                    .filter(|existing| existing != url)
                    .collect()
            })
            .unwrap_or_default();
        if urls.len()
            == self
                .market_indexes
                .as_ref()
                .map(Vec::len)
                .unwrap_or_default()
        {
            return;
        }
        if self.market_selected.as_deref() == Some(url) {
            self.market_selected = None;
        }
        urls.shrink_to_fit();
        if let Some(bridge) = &self.bridge {
            self.market_set_request = Some(bridge.market_set_indexes(&urls));
            self.market_busy = true;
        }
    }

    /// Install one market entry at its default version.
    pub fn install_market_entry(&mut self, spec: &str, tx: &mut Tx) {
        if self.phase.is_ready() {
            if let Some(bridge) = &self.bridge {
                self.plugin_install_request = Some(bridge.install_plugin(spec, true));
                self.panel_busy = true;
                self.plugin_busy = Some(spec.to_string());
                self.notify(format!("Installing {spec}"), tx);
                return;
            }
        }
        self.notify("The runtime is not ready yet", tx);
    }


    /// Load open GitHub pull requests for the repository on a worker thread.
    pub fn load_pull_requests(&mut self) {
        if self.prs_busy {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.prs_rx = Some(rx);
        self.prs_busy = true;
        self.prs_error = None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pull-requests".into())
            .spawn(move || {
                let output = std::process::Command::new("gh")
                    .args([
                        "pr",
                        "list",
                        "--json",
                        "number,title,author,headRefName,isDraft,reviewDecision,url",
                        "--limit",
                        "30",
                    ])
                    .current_dir(&repo)
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        serde_json::from_slice::<serde_json::Value>(&output.stdout)
                            .map(|value| crate::review::parse_pull_requests(&value))
                            .map_err(|error| format!("cannot parse gh output: {error}"))
                    }
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(format!("cannot run gh: {error}")),
                };
                let _ = tx.send(result);
                wake();
            });
    }

    /// Load one pull request's unified diff and open it.
    pub fn open_pull_diff(&mut self, number: u64, tx: &mut Tx) {
        if self.pr_diff_rx.is_some() {
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_diff_rx = Some(rx);
        self.pr_diff_number = Some(number);
        self.pr_diff = None;
        self.pr_diff_error = None;
        self.overlay = Overlay::PullDiff;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-diff".into())
            .spawn(move || {
                let output = std::process::Command::new("gh")
                    .args(["pr", "diff", &number.to_string()])
                    .current_dir(&repo)
                    .output();
                let result = match output {
                    Ok(output) if output.status.success() => {
                        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
                    }
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(format!("cannot run gh: {error}")),
                };
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(format!("Loading diff for #{number}…"), tx);
    }

    /// Open the approve or comment review dialog for one pull request.
    pub fn open_pr_review(&mut self, number: u64, approve: bool, tx: &mut Tx) {
        self.pr_review_body = TextEdit::new("");
        self.overlay = Overlay::PrReview { number, approve };
        if !approve {
            tx.focus("pr-review-body", true);
        }
    }

    /// Submit the pending PR review with `gh pr review`.
    pub fn submit_pr_review(&mut self, number: u64, approve: bool, tx: &mut Tx) {
        if self.pr_review_busy || self.pr_review_rx.is_some() {
            return;
        }
        let body = self.pr_review_body.text.trim().to_string();
        if !approve && body.is_empty() {
            self.notify("Enter a review comment", tx);
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_review_rx = Some(rx);
        self.pr_review_busy = true;
        self.overlay = Overlay::None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-review".into())
            .spawn(move || {
                let mut command = std::process::Command::new("gh");
                command.args(["pr", "review", &number.to_string()]);
                if approve {
                    command.arg("--approve");
                } else {
                    command.args(["--comment", "--body", &body]);
                }
                let result = match command.current_dir(&repo).output() {
                    Ok(output) if output.status.success() => Ok(()),
                    Ok(output) => {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        Err(stderr.trim().to_string())
                    }
                    Err(error) => Err(format!("cannot run gh: {error}")),
                };
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(
            if approve {
                format!("Approving #{number}…")
            } else {
                format!("Commenting on #{number}…")
            },
            tx,
        );
    }

    /// Open the inline review-comment dialog for one pull request.
    pub fn open_pr_inline(&mut self, number: u64, tx: &mut Tx) {
        self.pr_inline_body = TextEdit::new("");
        self.pr_inline_path = TextEdit::new("");
        self.pr_inline_line = TextEdit::new("");
        self.overlay = Overlay::PrInline { number };
        tx.focus("pr-inline-body", true);
    }

    /// Open the inline editor prefilled from a diff line.
    pub fn open_pr_inline_at(
        &mut self,
        number: u64,
        path: &str,
        line: u64,
        tx: &mut Tx,
    ) {
        self.open_pr_inline(number, tx);
        self.pr_inline_path = TextEdit::new(path);
        self.pr_inline_line = TextEdit::new(line.to_string());
    }

    /// Submit one line-level review comment through the GitHub API.
    pub fn submit_pr_inline(&mut self, number: u64, tx: &mut Tx) {
        if self.pr_inline_busy || self.pr_inline_rx.is_some() {
            return;
        }
        let body = self.pr_inline_body.text.trim().to_string();
        let path = self.pr_inline_path.text.trim().to_string();
        let line = self.pr_inline_line.text.trim().parse::<u64>();
        if body.is_empty() || path.is_empty() {
            self.notify("Enter a file path and comment", tx);
            return;
        }
        let Ok(line) = line else {
            self.notify("Line must be a positive number", tx);
            return;
        };
        if line == 0 {
            self.notify("Line must be a positive number", tx);
            return;
        }
        let (tx_channel, rx) = mpsc::channel();
        self.pr_inline_rx = Some(rx);
        self.pr_inline_busy = true;
        self.overlay = Overlay::None;
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let repo = self.config.repo_root.clone();
        let _ = std::thread::Builder::new()
            .name("dsh-pr-inline".into())
            .spawn(move || {
                let output = |args: &[&str]| {
                    std::process::Command::new("gh")
                        .args(args)
                        .current_dir(&repo)
                        .output()
                };
                let result = (|| -> Result<(), String> {
                    let sha = output(&[
                        "pr",
                        "view",
                        &number.to_string(),
                        "--json",
                        "headRefOid",
                        "--jq",
                        ".headRefOid",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if !sha.status.success() {
                        return Err(String::from_utf8_lossy(&sha.stderr).trim().to_string());
                    }
                    let sha = String::from_utf8_lossy(&sha.stdout).trim().to_string();
                    let repo_name = output(&[
                        "repo",
                        "view",
                        "--json",
                        "nameWithOwner",
                        "--jq",
                        ".nameWithOwner",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if !repo_name.status.success() {
                        return Err(String::from_utf8_lossy(&repo_name.stderr)
                            .trim()
                            .to_string());
                    }
                    let repo_name = String::from_utf8_lossy(&repo_name.stdout).trim().to_string();
                    let path_arg = format!("repos/{repo_name}/pulls/{number}/comments");
                    let line_arg = line.to_string();
                    let created = output(&[
                        "api",
                        &path_arg,
                        "-f",
                        &format!("body={body}"),
                        "-f",
                        &format!("commit_id={sha}"),
                        "-f",
                        &format!("path={path}"),
                        "-F",
                        &format!("line={line_arg}"),
                        "-f",
                        "side=RIGHT",
                    ])
                    .map_err(|error| format!("cannot run gh: {error}"))?;
                    if created.status.success() {
                        Ok(())
                    } else {
                        Err(String::from_utf8_lossy(&created.stderr).trim().to_string())
                    }
                })();
                let _ = tx_channel.send(result);
                wake();
            });
        self.notify(format!("Adding inline comment to #{number}…"), tx);
    }

    /// Open a pull request in the desktop browser.
    pub fn open_pull_request(&self, url: &str) {
        if !url.is_empty() {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }

    /// Start a session asking the agent to review one pull request.
    pub fn review_pull_request(&mut self, number: u64, title: &str) {
        self.new_session();
        self.draft = TextEdit::new(format!(
            "Review GitHub pull request #{number} ({title}). Check the diff for correctness, edge cases, and tests. List findings by file with severity."
        ));
        self.view = View::Session;
    }

    /// Refresh workspaces, automation tasks, and the profile inventory on a worker thread.
    pub fn refresh_panels(&mut self) {
        if self.panel_busy {
            return;
        }
        if self.panel_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.panel_tx = Some(tx);
            self.panel_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.panel_tx.clone(), self.wake.clone()) else {
            return;
        };
        let home = crate::history::home();
        let repo_root = self.config.repo_root.clone();
        self.panel_busy = true;
        self.panel_error = None;
        self.request_host_state();
        let _ = std::thread::Builder::new()
            .name("dsh-panel-read".into())
            .spawn(move || {
                let workspaces = home
                    .as_deref()
                    .map(crate::dsh_state::read_workspaces)
                    .unwrap_or_default();
                let automation = home
                    .as_deref()
                    .map(crate::dsh_state::read_automation)
                    .unwrap_or_default();
                let (profile, error) = match crate::dsh_state::read_profile(&repo_root, "sdk") {
                    Ok(profile) => (Some(profile), None),
                    Err(error) => (None, Some(error)),
                };
                let plugin_versions = profile
                    .as_ref()
                    .map(|profile| crate::dsh_state::read_plugin_versions(&repo_root, profile))
                    .unwrap_or_default();
                let connectors =
                    crate::connectors::read_connectors(&repo_root, "sdk").unwrap_or_default();
                let profile_files = crate::history::home()
                    .map(|home| crate::connectors::profile_files(&home, "sdk"));
                let _ = tx.send(PanelEvent::Loaded {
                    workspaces,
                    automation,
                    profile,
                    plugin_versions,
                    connectors,
                    profile_files,
                });
                wake();
                if let Some(error) = error {
                    let _ = tx.send(PanelEvent::Failed(error));
                }
            });
    }

    /// Ask the live runtime for plugin and connector inventories when it is ready.
    pub fn request_host_state(&mut self) {
        if !self.phase.is_ready() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        if self.plugins_request.is_none() {
            self.plugins_request = Some(bridge.plugins_list());
        }
        if self.connectors_request.is_none() {
            self.connectors_request = Some(bridge.connectors_list());
        }
        if self.bundles_request.is_none() {
            self.bundles_request = Some(bridge.plugins_bundles());
        }
        if self.presets_request.is_none() {
            self.presets_request = Some(bridge.presets_list());
        }
        if self.schedule_catalog_request.is_none() {
            self.schedule_catalog_request = Some(bridge.schedule_catalog());
        }
    }

    /// Toggle a plugin through the SDK manager, falling back to the profile patch.
    pub fn toggle_plugin_live(
        &mut self,
        entry_id: Option<&str>,
        profile_id: String,
        package: String,
        enabled: bool,
    ) {
        if self.phase.is_ready() {
            if let (Some(bridge), Some(entry_id)) = (&self.bridge, entry_id) {
                self.plugin_toggle_request = Some(bridge.set_plugin_enabled(entry_id, enabled));
                return;
            }
        }
        self.toggle_plugin(profile_id, package, enabled);
    }

    /// Restart one managed MCP connector through the SDK host method.
    pub fn restart_connector(&mut self, name: &str) {
        if let Some(bridge) = &self.bridge {
            self.connector_restart_request = Some(bridge.restart_connector(name));
        }
    }

    /// Start or join OAuth authorization for one connector.
    pub fn authorize_connector(&mut self, name: &str) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.connector_auth_request = Some(bridge.authorize_connector(name));
        self.connector_auth = Some(ConnectorAuth {
            server: name.to_string(),
            attempt: String::new(),
            phase: "starting".into(),
            url: None,
            error: None,
        });
        self.overlay = Overlay::ConnectorAuth;
    }

    /// Cancel the attempt shown by the authorization dialog.
    pub fn cancel_connector_auth(&mut self) {
        let Some(auth) = &self.connector_auth else {
            return;
        };
        if auth.attempt.is_empty() {
            return;
        }
        let (name, attempt) = (auth.server.clone(), auth.attempt.clone());
        if let Some(bridge) = &self.bridge {
            self.connector_auth_cancel_request =
                Some(bridge.cancel_connector_authorization(&name, &attempt));
        }
    }

    /// Delete the connector's local grant.
    pub fn sign_out_connector(&mut self) {
        let Some(auth) = &self.connector_auth else {
            return;
        };
        let name = auth.server.clone();
        if let Some(bridge) = &self.bridge {
            self.connector_signout_request = Some(bridge.sign_out_connector(&name));
        }
    }

    /// Open the authorization page in the desktop browser.
    pub fn open_connector_auth_url(&mut self, tx: &mut Tx) {
        let Some(url) = self
            .connector_auth
            .as_ref()
            .and_then(|auth| auth.url.as_deref())
        else {
            return;
        };
        match std::process::Command::new("xdg-open").arg(url).spawn() {
            Ok(_) => self.notify("Opened the authorization page", tx),
            Err(error) => self.notify(format!("Could not open the browser · {error}"), tx),
        }
    }

    /// Select or deselect one bundle through the SDK plugin manager.
    pub fn toggle_bundle(&mut self, name: &str, enabled: bool) {
        if !self.phase.is_ready() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.bundle_toggle_request = Some(bridge.set_bundle_enabled(name, enabled));
        }
    }

    /// Enable one plugin recommended by an action card.
    pub fn act_action_card(&mut self, card_id: &str, verb: &str, tx: &mut Tx) {
        if self.action_card_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify("The runtime is not ready yet", tx);
            return;
        };
        let request = bridge.action_card_act(&self.session.id, card_id, verb);
        self.action_card_request = Some((request, card_id.to_string(), verb.to_string()));
        self.notify(
            if verb == "enable" {
                "Enabling the recommended plugin…"
            } else {
                "Dismissing the recommendation…"
            },
            tx,
        );
    }

    /// Request the Host's redacted settings namespaces.
    pub fn request_settings(&mut self) {
        if !self.phase.is_ready() || self.settings_describe_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.settings_describe_request = Some(bridge.settings_describe());
            self.settings_error = None;
        }
    }

    /// Load credential presence for the references declared by the settings schemas.
    pub fn request_credentials(&mut self) {
        if !self.phase.is_ready() || self.credential_describe_request.is_some() {
            return;
        }
        let refs = self
            .settings_namespaces
            .as_deref()
            .map(crate::settings_form::credential_refs)
            .unwrap_or_default();
        if refs.is_empty() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.credential_describe_request = Some(bridge.credentials_describe(&refs));
        }
    }

    /// Open the write-only credential editor.
    pub fn open_credential(&mut self, reference: &str, tx: &mut Tx) {
        self.credential_value = TextEdit::new("");
        self.credential_target = Some(reference.to_string());
        self.overlay = Overlay::Credential {
            reference: reference.to_string(),
        };
        tx.focus("credential-value", true);
    }

    /// Store the credential draft.
    pub fn save_credential(&mut self, tx: &mut Tx) {
        let Some(reference) = self.credential_target.clone() else {
            return;
        };
        let value = self.credential_value.text.trim().to_string();
        if value.is_empty() {
            self.notify("Enter a credential value", tx);
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.credential_write_request = Some(bridge.credential_set(&reference, &value));
            self.overlay = Overlay::None;
            self.notify(format!("Saved {reference}"), tx);
        }
    }

    /// Remove one credential reference.
    pub fn remove_credential(&mut self, reference: &str, tx: &mut Tx) {
        if let Some(bridge) = &self.bridge {
            self.credential_write_request = Some(bridge.credential_unset(reference));
            self.notify(format!("Removed {reference}"), tx);
        }
    }

    /// Whether a settings describe request is in flight.
    pub fn settings_loading(&self) -> bool {
        self.settings_describe_request.is_some()
    }

    /// Select one settings namespace and seed its field drafts.
    pub fn select_settings(&mut self, index: usize) {
        self.settings_selected = index;
        self.seed_settings_edits();
        self.settings_error = None;
    }

    fn seed_settings_edits(&mut self) {
        self.settings_edits.clear();
        let Some(namespace) = self
            .settings_namespaces
            .as_ref()
            .and_then(|rows| rows.get(self.settings_selected))
        else {
            return;
        };
        let drafts = crate::settings_form::fields(namespace)
            .into_iter()
            .map(|field| {
                (
                    field.key.clone(),
                    TextEdit::new(&crate::settings_form::edit_text(&field.value)),
                )
            })
            .collect::<Vec<_>>();
        self.settings_edits.extend(drafts);
    }

    /// Apply the changed field drafts to the selected namespace.
    pub fn save_settings(&mut self, tx: &mut Tx) {
        let Some(namespace) = self
            .settings_namespaces
            .as_ref()
            .and_then(|rows| rows.get(self.settings_selected))
        else {
            return;
        };
        let mut ops = Vec::new();
        for field in crate::settings_form::fields(namespace) {
            let Some(draft) = self
                .settings_edits
                .get(&field.key)
                .map(|edit| edit.text.clone())
            else {
                continue;
            };
            if !field.secret && draft == crate::settings_form::edit_text(&field.value) {
                continue;
            }
            match crate::settings_form::set_op(&field, &draft) {
                Ok(Some(op)) => ops.push(op),
                Ok(None) => {}
                Err(error) => {
                    self.settings_error = Some(error);
                    return;
                }
            }
        }
        if ops.is_empty() {
            self.notify("No settings changes to save", tx);
            return;
        }
        let ns = namespace.ns.clone();
        let revision = namespace.revision;
        if let Some(bridge) = &self.bridge {
            self.settings_save_request = Some(bridge.settings_mutate(&ns, &ops, revision));
            self.settings_busy = true;
            self.settings_error = None;
        }
    }

    /// Pause or resume one scheduled task through the Host scheduler.
    pub fn set_schedule_active(&mut self, task: &str, active: bool, updated_at: Option<&str>) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        let patch = json!({ "active": active });
        self.schedule_action_request =
            Some(bridge.schedule_edit(task, "update", Some(patch), updated_at));
        self.schedule_busy = true;
    }

    /// Run one scheduled task now.
    pub fn run_schedule(&mut self, task: &str) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.schedule_action_request = Some(bridge.schedule_run(task));
        self.schedule_busy = true;
    }

    /// Delete one scheduled task.
    pub fn delete_schedule(&mut self, task: &str, updated_at: Option<&str>) {
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.schedule_action_request =
            Some(bridge.schedule_edit(task, "delete", None, updated_at));
        self.schedule_busy = true;
    }

    /// Open a new session in one Host workspace.
    pub fn start_in_workspace(&mut self, index: usize) {
        let Some(workspace) = self.workspaces.get(index).cloned() else {
            return;
        };
        self.start_in_directory(PathBuf::from(workspace.path));
    }

    /// Start a fresh session in an arbitrary directory.
    pub fn start_in_directory(&mut self, directory: PathBuf) {
        self.config.workspace = directory;
        self.new_session();
        self.session.workspace = self.config.workspace.display().to_string();
        self.pending_cwd = Some(self.session.workspace.clone());
        self.terminals.clear();
        self.terminal_active = 0;
        self.terminal_screen = None;
        self.terminal_error = None;
        self.view = View::Session;
        self.overlay = Overlay::None;
        self.inspector_root = None;
        self.files.clear();
        self.file_preview = None;
        self.selected_file = None;
        if self.inspector_open {
            self.refresh_inspector();
        }
    }

    /// Pick a workspace directory with the desktop file chooser.
    pub fn browse_workspace(&mut self, tx: &mut Tx) {
        let output = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Choose workspace"])
            .output();
        match output {
            Ok(output) if output.status.success() => {
                let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !path.is_empty() {
                    self.start_in_directory(PathBuf::from(path));
                    self.notify("Workspace changed", tx);
                }
            }
            Ok(_) => {}
            Err(error) => self.notify(format!("Could not open the file chooser · {error}"), tx),
        }
    }


    /// Open the previewed workspace file in the desktop's default application.
    pub fn open_inspector_file(&mut self, relative: &str, tx: &mut Tx) {
        let Some(root) = &self.inspector_root else {
            self.notify("The workspace file tree is not loaded", tx);
            return;
        };
        let path = root.join(relative);
        match std::process::Command::new("xdg-open").arg(&path).spawn() {
            Ok(_) => {}
            Err(error) => self.notify(format!("Could not open the file · {error}"), tx),
        }
    }

    /// Save a copy of the previewed workspace file through the native save dialog.
    pub fn save_inspector_file_as(&mut self, relative: &str, tx: &mut Tx) {
        let Some(root) = &self.inspector_root else {
            self.notify("The workspace file tree is not loaded", tx);
            return;
        };
        let name = std::path::Path::new(relative)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("download");
        let output = std::process::Command::new("zenity")
            .args(["--file-selection", "--save", "--confirm-overwrite", "--title=Save a copy"])
            .arg(format!("--filename={name}"))
            .output();
        let target = match output {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
            Ok(_) => return,
            Err(error) => {
                self.notify(format!("Could not open the save dialog · {error}"), tx);
                return;
            }
        };
        if target.is_empty() {
            return;
        }
        match std::fs::copy(root.join(relative), &target) {
            Ok(_) => self.notify("Saved a copy", tx),
            Err(error) => self.notify(format!("Could not save the file · {error}"), tx),
        }
    }

    /// Open the active workspace in the desktop file manager.
    pub fn open_workspace(&mut self, tx: &mut Tx) {
        let path = self.config.workspace.display().to_string();
        match std::process::Command::new("xdg-open").arg(&path).spawn() {
            Ok(_) => self.notify("Opened the workspace", tx),
            Err(error) => self.notify(format!("Could not open the workspace · {error}"), tx),
        }
    }


    /// Open the rename dialog for one workspace.
    pub fn open_workspace_rename(&mut self, id: &str, title: &str, tx: &mut Tx) {
        self.workspace_rename_field = TextEdit::new(title);
        self.workspace_rename_target = Some(id.to_string());
        self.overlay = Overlay::RenameWorkspace { id: id.to_string() };
        tx.focus("rename-workspace", true);
    }

    /// Submit the workspace rename dialog.
    pub fn save_workspace_rename(&mut self, tx: &mut Tx) {
        let Some(id) = self.workspace_rename_target.clone() else {
            return;
        };
        let Some(home) = crate::history::home() else {
            self.notify("The Harness home is unavailable", tx);
            return;
        };
        match crate::dsh_state::rename_workspace(&home, &id, &self.workspace_rename_field.text) {
            Ok(()) => {
                self.workspaces = crate::dsh_state::read_workspaces(&home);
                self.overlay = Overlay::None;
                self.notify("Workspace renamed", tx);
            }
            Err(error) => self.notify(format!("Workspace · {error}"), tx),
        }
    }

    /// Remove one workspace from the Host store.
    pub fn delete_workspace(&mut self, id: &str, tx: &mut Tx) {
        let Some(home) = crate::history::home() else {
            self.notify("The Harness home is unavailable", tx);
            return;
        };
        match crate::dsh_state::delete_workspace(&home, id) {
            Ok(()) => {
                self.workspaces = crate::dsh_state::read_workspaces(&home);
                self.notify("Workspace removed", tx);
            }
            Err(error) => self.notify(format!("Workspace · {error}"), tx),
        }
    }

    /// Pick a directory with the native chooser and add it to the Host workspace store.
    pub fn add_workspace(&mut self, tx: &mut Tx) {
        let output = std::process::Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=Add workspace"])
            .output();
        let path = match output {
            Ok(output) if output.status.success() => {
                String::from_utf8_lossy(&output.stdout).trim().to_string()
            }
            Ok(_) => return,
            Err(error) => {
                self.notify(format!("Could not open the file chooser · {error}"), tx);
                return;
            }
        };
        if path.is_empty() {
            return;
        }
        let Some(home) = crate::history::home() else {
            self.notify("The Harness home is unavailable", tx);
            return;
        };
        match crate::dsh_state::create_workspace(&home, std::path::Path::new(&path), "") {
            Ok(workspace) => {
                self.workspaces = crate::dsh_state::read_workspaces(&home);
                self.notify(format!("Added workspace {}", workspace.title), tx);
            }
            Err(error) => self.notify(format!("Workspace · {error}"), tx),
        }
    }

    /// Show the active session's review panel.
    pub fn open_review(&mut self) {
        self.view = View::Review;
    }

    /// Switch the inspector tab, starting the shell the first time Terminal opens.
    pub fn set_inspector_tab(&mut self, tab: InspectorTab) {
        self.inspector_tab = tab;
        if tab == InspectorTab::Terminal {
            self.ensure_terminal();
        }
    }

    /// Start the PTY shell for the session workspace when it is not running yet.
    pub fn ensure_terminal(&mut self) {
        if !self.terminals.is_empty() || self.terminal_screen.is_some() {
            return;
        }
        self.new_terminal();
    }

    /// Open one more PTY tab in the session workspace.
    pub fn new_terminal(&mut self) {
        let cwd = PathBuf::from(if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        });
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let wake_fn: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(move || wake());
        let shell = self.session_state.terminal_shell.trim().to_string();
        match crate::terminal::TerminalSession::spawn_configured(
            &cwd,
            (!shell.is_empty()).then_some(shell.as_str()),
            48,
            28,
            self.session_state.terminal_scrollback,
            wake_fn,
        ) {
            Ok(terminal) => {
                terminal.resize(48, 28);
                self.terminals.push(terminal);
                self.terminal_active = self.terminals.len() - 1;
                self.terminal_screen = None;
                self.terminal_error = None;
            }
            Err(error) => {
                self.terminal_error = Some(error);
            }
        }
    }

    /// Start the GitHub CLI sign-in flow in a terminal tab.
    pub fn github_sign_in(&mut self, tx: &mut Tx) {
        self.new_terminal();
        if let Some(terminal) = self.terminals.last() {
            let _ = terminal.write(b"gh auth login --web\n");
        }
        self.inspector_open = true;
        self.inspector_tab = InspectorTab::Terminal;
        self.notify("Complete GitHub sign-in in the terminal", tx);
    }

    /// Close one terminal tab and keep the active index in range.
    pub fn close_terminal(&mut self, index: usize) {
        if index >= self.terminals.len() {
            return;
        }
        self.terminals.remove(index);
        if index < self.terminal_active {
            self.terminal_active -= 1;
        } else if self.terminal_active >= self.terminals.len() {
            self.terminal_active = self.terminals.len().saturating_sub(1);
        }
    }

    /// Active terminal tab, when one is open.
    pub fn active_terminal(&self) -> Option<&crate::terminal::TerminalSession> {
        self.terminals.get(self.terminal_active)
    }

    /// Show or hide the right inspector.
    pub fn toggle_inspector(&mut self) {
        self.inspector_open = !self.inspector_open;
        if self.inspector_open {
            self.refresh_inspector();
        }
    }

    /// Read the workspace tree and git facts on a worker thread.
    pub fn refresh_inspector(&mut self) {
        if self.inspector_busy {
            return;
        }
        let root = PathBuf::from(if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        });
        let root = if root.as_os_str().is_empty() {
            self.config.workspace.clone()
        } else {
            root
        };
        if self.inspector_root.as_ref() == Some(&root) && !self.files.is_empty() {
            return;
        }
        if self.inspector_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.inspector_tx = Some(tx);
            self.inspector_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.inspector_tx.clone(), self.wake.clone()) else {
            return;
        };
        self.inspector_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-inspector-read".into())
            .spawn(move || {
                let files = crate::workspace_files::scan(&root, 2_000);
                let environment = crate::workspace_files::read_environment(&root);
                let _ = tx.send(InspectorEvent::Loaded {
                    root,
                    files,
                    environment,
                });
                wake();
            });
    }

    /// Load one workspace file preview.
    pub fn open_file(&mut self, relative: &str) {
        let Some(root) = self.inspector_root.clone() else {
            return;
        };
        let (Some(tx), Some(wake)) = (self.inspector_tx.clone(), self.wake.clone()) else {
            return;
        };
        self.selected_file = Some(relative.to_string());
        self.file_preview = None;
        self.file_image = None;
        let relative = relative.to_string();
        let _ = std::thread::Builder::new()
            .name("dsh-file-preview".into())
            .spawn(move || {
                let extension = std::path::Path::new(&relative)
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                let image = matches!(
                    extension.as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico" | "avif" | "svg"
                );
                let result = if image {
                    crate::workspace_files::read_image(&root, &relative, 20 * 1024 * 1024).map(
                        |bytes| {
                            let preview = crate::workspace_files::Preview {
                                text: String::new(),
                                bytes: bytes.len() as u64,
                                truncated: false,
                            };
                            (preview, Some(std::sync::Arc::from(bytes.into_boxed_slice())))
                        },
                    )
                } else {
                    crate::workspace_files::read_preview(&root, &relative, 64 * 1024)
                        .map(|preview| (preview, None))
                };
                let _ = tx.send(InspectorEvent::Preview { relative, result });
                wake();
            });
    }

    /// Open the selected file in a text editor overlay.
    pub fn open_file_editor(&mut self, tx: &mut Tx) {
        let Some(preview) = &self.file_preview else {
            self.notify("Select a text file first", tx);
            return;
        };
        if preview.truncated {
            self.notify("Truncated previews cannot be edited safely", tx);
            return;
        }
        self.file_editor = TextEdit::new(&preview.text);
        self.file_editor_path = Some(preview.relative.clone());
        self.file_editor_root = self
            .inspector_root
            .clone()
            .or_else(|| Some(self.config.workspace.clone()));
        self.file_editor_error = None;
        self.overlay = Overlay::FileEditor;
        tx.focus("file-editor", true);
    }

    /// Save the file editor buffer into the workspace.
    pub fn save_file_editor(&mut self, tx: &mut Tx) {
        let (Some(relative), Some(root)) =
            (self.file_editor_path.clone(), self.file_editor_root.clone())
        else {
            return;
        };
        if let Err(error) =
            crate::workspace_files::write_file(&root, &relative, &self.file_editor.text)
        {
            self.file_editor_error = Some(error);
            return;
        }
        if let Some(preview) = &mut self.file_preview {
            preview.text = self.file_editor.text.clone();
        }
        self.notify(format!("Saved {relative}"), tx);
        self.overlay = Overlay::None;
    }

    /// Send a native command such as `/compact` through the normal composer path.
    pub fn run_command(&mut self, command: &str, tx: &mut Tx) {
        self.draft = TextEdit::new(command);
        self.overlay = Overlay::None;
        self.send(tx);
    }

    /// Put a command prefix in the composer and focus it for completion.
    pub fn compose_command(&mut self, command: &str, tx: &mut Tx) {
        self.draft = TextEdit::new(command);
        self.overlay = Overlay::None;
        tx.focus("composer", true);
    }

    /// Request the command inventory when the composer enters slash-command mode.
    pub fn on_composer_changed(&mut self) {
        let text = self.draft.text.trim_start();
        if text
            .split_whitespace()
            .last()
            .is_some_and(|token| token.starts_with('@') && token.len() > 1)
        {
            self.refresh_inspector();
            return;
        }
        if !text.starts_with('/') || text.contains(char::is_whitespace) {
            return;
        }
        if self.commands_request.is_some() || self.commands_session.as_deref() == Some(&self.session.id) {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.commands_request = Some(bridge.commands_list(&self.session.id));
        }
    }

    /// Complete a slash command from the popup.
    pub fn complete_command(&mut self, name: &str, tx: &mut Tx) {
        self.draft = TextEdit::new(format!("/{name} "));
        self.commands = Vec::new();
        tx.focus("composer", true);
    }

    /// Files matching the active `@` reference prefix.
    pub fn matching_files(&self) -> Vec<&crate::workspace_files::FileEntry> {
        let Some(token) = self.draft.text.split_whitespace().last() else {
            return Vec::new();
        };
        let Some(prefix) = token.strip_prefix('@') else {
            return Vec::new();
        };
        if prefix.is_empty() {
            return Vec::new();
        }
        let prefix = prefix.to_lowercase();
        self.files
            .iter()
            .filter(|file| !file.dir)
            .filter(|file| {
                file.relative.to_lowercase().contains(&prefix)
                    || file.name.to_lowercase().starts_with(&prefix)
            })
            .take(6)
            .collect()
    }

    /// Replace the active `@` token with a workspace-relative path.
    pub fn complete_reference(&mut self, relative: &str, tx: &mut Tx) {
        let mut parts: Vec<String> = self
            .draft
            .text
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if let Some(last) = parts.last_mut() {
            if last.starts_with('@') {
                *last = format!("@{relative}");
            }
        }
        self.draft = TextEdit::new(format!("{} ", parts.join(" ")));
        tx.focus("composer", true);
    }

    /// Commands matching the current slash prefix.
    pub fn matching_commands(&self) -> Vec<&crate::host_state::CommandInfo> {
        let text = self.draft.text.trim_start();
        let Some(prefix) = text.strip_prefix('/') else {
            return Vec::new();
        };
        if prefix.contains(char::is_whitespace) {
            return Vec::new();
        }
        self.commands
            .iter()
            .filter(|command| command.name.starts_with(prefix))
            .take(6)
            .collect()
    }

    /// Refresh feedback for the current session.
    pub fn request_feedback(&mut self) {
        if self.feedback_list_request.is_some() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.feedback_list_request = Some(bridge.feedback_list(&self.session.id));
        }
    }

    /// Load the Host skill inventory for the active workspace.
    pub fn request_skills(&mut self) {
        if self.skills_request.is_some() || self.skills.is_some() {
            return;
        }
        let cwd = if self.session.workspace.is_empty() {
            self.config.workspace.display().to_string()
        } else {
            self.session.workspace.clone()
        };
        if let Some(bridge) = &self.bridge {
            self.skills_request = Some(bridge.skills_list(&cwd));
        }
    }

    /// Drop the cached skill inventory and fetch it again.
    pub fn refresh_skills(&mut self) {
        self.skills = None;
        self.skills_request = None;
        self.request_skills();
    }

    /// Rate one assistant message, or remove the rating when it is already active.
    pub fn rate_message(&mut self, message_id: &str, rating: &str, tx: &mut Tx) {
        if self.bridge.is_none() {
            self.notify("Feedback needs a live runtime", tx);
            return;
        }
        let existing = self.feedback.get(message_id);
        if existing.is_some_and(|item| item.rating == rating) {
            let version = existing.unwrap().version.clone();
            if let Some(bridge) = &self.bridge {
                self.feedback_action_request =
                    Some(bridge.feedback_delete(&self.session.id, message_id, &version));
            }
            return;
        }
        self.feedback_target = Some((message_id.to_string(), rating.to_string()));
        self.feedback_note = TextEdit::new("");
        self.feedback_category = None;
        self.overlay = Overlay::Feedback {
            rating: rating.to_string(),
        };
        tx.focus("feedback-note", true);
    }

    /// Save the pending rating, optionally with a note and category.
    pub fn submit_feedback(&mut self, details: bool) {
        let Some((message_id, rating)) = self.feedback_target.clone() else {
            return;
        };
        let note = if details {
            let note = self.feedback_note.text.trim().to_string();
            (!note.is_empty()).then_some(note)
        } else {
            None
        };
        let category = if details {
            self.feedback_category.clone()
        } else {
            None
        };
        let version = self
            .feedback
            .get(&message_id)
            .map(|item| item.version.clone());
        if let Some(bridge) = &self.bridge {
            self.feedback_action_request = Some(bridge.feedback_put(
                &self.session.id,
                &message_id,
                &rating,
                version.as_deref(),
                note.as_deref(),
                category.as_deref(),
            ));
        }
        self.overlay = Overlay::None;
    }

    /// Apply a provider route and restart the runtime so new sessions use it.
    pub fn apply_route(
        &mut self,
        provider: String,
        model: String,
        effort: Option<String>,
        tx: &mut Tx,
    ) {
        self.config.provider = provider;
        self.config.model = model;
        self.config.effort = effort;
        self.overlay = Overlay::None;
        self.restart_runtime(tx);
    }

    /// Install or remove a profile plugin, then restart the runtime when it lands.
    pub fn change_plugin(
        &mut self,
        action: crate::dsh_state::PluginAction,
        package: String,
        tx: &mut Tx,
    ) {
        if package.trim().is_empty() {
            self.notify("Enter a package name first", tx);
            return;
        }
        if self.phase.is_ready() {
            let request = self.bridge.as_ref().map(|bridge| match action {
                crate::dsh_state::PluginAction::Add => bridge.install_plugin(&package, true),
                crate::dsh_state::PluginAction::Remove => bridge.remove_plugin(&package),
            });
            if let Some(request) = request {
                match action {
                    crate::dsh_state::PluginAction::Add => {
                        self.plugin_install_request = Some(request);
                    }
                    crate::dsh_state::PluginAction::Remove => {
                        self.plugin_remove_request = Some(request);
                    }
                }
                self.panel_busy = true;
                self.plugin_busy = Some(package);
                self.overlay = Overlay::None;
                return;
            }
        }
        let (Some(tx_panel), Some(wake)) = (self.panel_tx.clone(), self.wake.clone()) else {
            self.notify("Panel channel is not ready", tx);
            return;
        };
        let repo_root = self.config.repo_root.clone();
        self.panel_busy = true;
        self.plugin_busy = Some(package.clone());
        self.overlay = Overlay::None;
        let _ = std::thread::Builder::new()
            .name("dsh-plugin-change".into())
            .spawn(move || {
                let result = crate::dsh_state::change_plugin(&repo_root, "sdk", action, &package);
                let _ = tx_panel.send(PanelEvent::PluginFinished {
                    action,
                    package,
                    result,
                });
                wake();
            });
    }

    /// Open the raw profile patch editor and load the current patch.
    pub fn open_profile_editor(&mut self) {
        self.overlay = Overlay::ProfileEditor;
        self.profile_error = None;
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.profile_error = Some("Profile channel is not ready".into());
            return;
        };
        let home = crate::history::home();
        self.profile_busy = true;
        let _ = std::thread::Builder::new()
            .name("dsh-profile-read".into())
            .spawn(move || {
                let result = match home {
                    Some(home) => crate::profile_config::read_patch(&home, "sdk"),
                    None => Err("DSH home is unavailable".to_string()),
                };
                let _ = tx.send(ProfileEvent::Loaded(result));
                wake();
            });
    }

    /// Write the draft, validate the profile, and restart the runtime.
    pub fn save_profile(&mut self) {
        let text = self.profile_draft.text.clone();
        self.spawn_profile_job(ProfileJob::Save(text));
    }

    /// Append an id-targeted enable/disable override for one plugin.
    pub fn toggle_plugin(&mut self, id: String, package: String, enabled: bool) {
        self.spawn_profile_job(ProfileJob::Override {
            id,
            package,
            enabled,
        });
    }

    /// Open the connector form with empty fields.
    pub fn open_connector_form(&mut self) {
        self.connector_server = TextEdit::new("");
        self.connector_command = TextEdit::new("");
        self.connector_args = TextEdit::new("");
        self.connector_url = TextEdit::new("");
        self.connector_env = TextEdit::new("");
        self.connector_transport = ConnectorTransport::Stdio;
        self.profile_error = None;
        self.overlay = Overlay::AddConnector;
    }

    /// Append the connector described by the form and validate the profile.
    pub fn add_connector(&mut self) {
        let env = self
            .connector_env
            .text
            .split(',')
            .filter_map(|pair| pair.split_once('='))
            .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
            .filter(|(key, _)| !key.is_empty())
            .collect();
        let spec = crate::profile_config::ConnectorSpec {
            server: self.connector_server.text.trim().to_string(),
            transport: match self.connector_transport {
                ConnectorTransport::Stdio => "stdio".into(),
                ConnectorTransport::Http => "streamable-http".into(),
            },
            command: Some(self.connector_command.text.trim().to_string())
                .filter(|command| !command.is_empty()),
            args: self
                .connector_args
                .text
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            url: Some(self.connector_url.text.trim().to_string()).filter(|url| !url.is_empty()),
            env,
        };
        self.spawn_profile_job(ProfileJob::Connector(spec));
    }

    fn spawn_profile_job(&mut self, job: ProfileJob) {
        if self.profile_rx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.profile_tx = Some(tx);
            self.profile_rx = Some(rx);
        }
        let (Some(tx), Some(wake)) = (self.profile_tx.clone(), self.wake.clone()) else {
            self.profile_error = Some("Profile channel is not ready".into());
            return;
        };
        let Some(home) = crate::history::home() else {
            self.profile_error = Some("DSH home is unavailable".into());
            return;
        };
        let repo_root = self.config.repo_root.clone();
        self.profile_busy = true;
        self.profile_error = None;
        let _ = std::thread::Builder::new()
            .name("dsh-profile-apply".into())
            .spawn(move || {
                let result = (|| {
                    let patch = crate::profile_config::read_patch(&home, "sdk")?;
                    let text = match job {
                        ProfileJob::Save(text) => text,
                        ProfileJob::Override {
                            id,
                            package,
                            enabled,
                        } => crate::profile_config::append_plugin_override(
                            &patch.text,
                            &id,
                            &package,
                            enabled,
                        )?,
                        ProfileJob::Connector(spec) => {
                            crate::profile_config::append_connector(&patch.text, &spec)?
                        }
                    };
                    crate::profile_config::apply(&repo_root, &home, "sdk", &text)
                })();
                let _ = tx.send(ProfileEvent::Applied(result));
                wake();
            });
    }

    /// Send the composer contents as the next prompt.
    pub fn send(&mut self, tx: &mut Tx) {
        let text = self.draft.text.trim().to_string();
        if text.is_empty() && self.attachment.is_none() && self.file_attachment.is_none() {
            return;
        }
        if !self.phase.is_ready() {
            self.notify("The runtime is not ready yet", tx);
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify("The runtime is not running", tx);
            return;
        };
        if self.session.id.is_empty() {
            self.session.id = crate::entry::mint_session_id();
            self.session.workspace = self.config.workspace.display().to_string();
            self.session.status = RunStatus::Idle;
        }
        let busy = matches!(self.session.status, RunStatus::Running) || self.awaiting_turn;
        if let Some(cwd) = self.pending_cwd.take() {
            let request = bridge.set_working_directory(&self.session.id, &cwd);
            self.cwd_request = Some(request);
            self.pending_prompt = Some(text.clone());
            self.pending_attachment = self.attachment.take();
            self.pending_file_attachment = self.file_attachment.take();
            self.session.queued = Some(text);
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
            self.draft.clear();
            tx.scroll_to_bottom("transcript");
            return;
        }
        if self.needs_resume {
            let request = bridge.resume(&self.session.id);
            self.resume_request = Some(request);
            self.pending_prompt = Some(text.clone());
            self.pending_attachment = self.attachment.take();
            self.pending_file_attachment = self.file_attachment.take();
            self.session.queued = Some(text);
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
            self.draft.clear();
            tx.scroll_to_bottom("transcript");
            return;
        }
        let attachment = self.attachment.take();
        let file_attachment = self.file_attachment.take();
        self.dispatch_prompt(text.clone(), attachment, file_attachment, tx);
        if busy {
            self.session.queued = Some(text);
        }
        self.draft.clear();
        tx.focus("composer", true);
        tx.scroll_to_bottom("transcript");
    }

    /// Retry the latest failed generation by submitting an empty prompt.
    pub fn retry_turn(&mut self, tx: &mut Tx) {
        if !self.phase.is_ready() || self.bridge.is_none() {
            self.notify("The runtime is not ready yet", tx);
            return;
        }
        let session_id = self.session.id.clone();
        if session_id.is_empty() {
            return;
        }
        if let Some(bridge) = &self.bridge {
            self.retry_request = Some(bridge.retry_session(&session_id));
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
        }
        tx.scroll_to_bottom("transcript");
    }

    /// Send an already-receipted prompt now.
    fn dispatch_prompt(
        &mut self,
        text: String,
        attachment: Option<ImageAttachment>,
        file_attachment: Option<FileAttachment>,
        tx: &mut Tx,
    ) {
        if let Some(bridge) = &self.bridge {
            let image = attachment
                .as_ref()
                .map(|attachment| (attachment.mime.as_str(), attachment.data.as_str(), attachment.name.as_str()));
            self.prompt_request = Some(bridge.prompt_blocks(
                &self.session.id,
                &text,
                image,
                file_attachment.as_ref().map(|file| file.receipt_id.as_str()),
                None,
            ));
            self.session.status = RunStatus::Running;
            self.awaiting_turn = true;
        }
        tx.scroll_to_bottom("transcript");
    }

    /// Stop the running turn by restarting the runtime; the session is resumed afterwards.
    pub fn stop(&mut self, tx: &mut Tx) {
        let Some(bridge) = self.bridge.take() else {
            return;
        };
        let resume = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        bridge.shutdown();
        self.resume_on_ready = resume;
        self.phase = RuntimePhase::Starting;
        self.init_request = None;
        self.prompt_request = None;
        self.notify("Restarting the runtime to stop the turn…", tx);
        self.start_runtime();
    }

    /// Restart the runtime so a changed route or profile takes effect.
    pub fn restart_runtime(&mut self, tx: &mut Tx) {
        if let Some(bridge) = self.bridge.take() {
            bridge.shutdown();
        }
        self.resume_on_ready = (!self.session.id.is_empty()).then(|| self.session.id.clone());
        self.init_request = None;
        self.prompt_request = None;
        self.phase = RuntimePhase::Starting;
        self.start_runtime();
        self.notify("Runtime restarted", tx);
    }

    /// Open a transient toast.
    pub fn notify(&mut self, message: impl Into<String>, tx: &mut Tx) {
        self.toast = Some((message.into(), self.now + 4.0));
        tx.instant();
    }


    /// Open the embedded browser, creating its host on first use.
    pub fn open_browser(&mut self, tx: &mut Tx) {
        self.ensure_browser();
        self.view = View::Browser;
        if self.browser_tab.is_none() {
            self.new_browser_tab(tx);
        }
        tx.instant();
    }

    fn ensure_browser(&mut self) {
        if self.browser.is_some() {
            return;
        }
        let mut host = browser_pane::BrowserHost::new();
        if let Some(wake) = &self.wake {
            host.set_waker(wake.clone());
        }
        host.fetch_in_background();
        self.browser = Some(host);
    }

    /// Open a URL in the embedded browser.
    pub fn open_browser_url(&mut self, url: &str, tx: &mut Tx) {
        self.open_browser_at(url);
        tx.focus("browser-url", true);
        tx.instant();
    }

    /// Navigate the browser without touching focus or the frame clock.
    pub fn open_browser_at(&mut self, url: &str) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else { return };
        let tab = match self.browser_tab.filter(|id| host.tab(*id).is_some()) {
            Some(tab) => {
                host.navigate(tab, url);
                tab
            }
            None => {
                let tab = host.open_tab(url);
                self.browser_tab = Some(tab);
                tab
            }
        };
        host.set_visible_tabs(&[tab]);
        self.browser_url = TextEdit::new(url);
        self.view = View::Browser;
    }

    /// Open a fresh browser tab.
    pub fn new_browser_tab(&mut self, tx: &mut Tx) {
        self.ensure_browser();
        let Some(host) = self.browser.as_mut() else { return };
        let tab = host.open_tab("about:blank");
        self.browser_tab = Some(tab);
        self.browser_url = TextEdit::new("");
        self.view = View::Browser;
        host.set_visible_tabs(&[tab]);
        tx.focus("browser-url", true);
        tx.instant();
    }

    /// Navigate the active tab from the address field.
    pub fn navigate_browser(&mut self, tx: &mut Tx) {
        let url = self.browser_url.text.trim().to_string();
        if url.is_empty() {
            return;
        }
        self.open_browser_url(&url, tx);
    }

    /// Select one browser tab.
    pub fn select_browser_tab(&mut self, id: u64, tx: &mut Tx) {
        if let Some(host) = self.browser.as_mut()
            && let Some(tab) = host.tab(id)
        {
            self.browser_url = TextEdit::new(tab.url.clone());
            self.browser_tab = Some(id);
            host.set_visible_tabs(&[id]);
            tx.instant();
        }
    }

    /// Close one browser tab.
    pub fn close_browser_tab(&mut self, id: u64, tx: &mut Tx) {
        let Some(host) = self.browser.as_mut() else { return };
        host.close_tab(id);
        let next = host.tabs().last().map(|tab| tab.id);
        self.browser_tab = next;
        if let Some(tab) = next.and_then(|id| host.tab(id)) {
            self.browser_url = TextEdit::new(tab.url.clone());
        }
        tx.instant();
    }

    /// Quit immediately when idle; confirm first while a turn is active.
    pub fn request_quit(&mut self, tx: &mut Tx) {
        if matches!(self.session.status, RunStatus::Running) || self.awaiting_turn {
            self.overlay = Overlay::ConfirmQuit;
            tx.instant();
        } else {
            self.allow_quit = true;
            tx.quit();
        }
    }

    /// Answer the open approval and show the next queued one.
    pub fn resolve_approval(&mut self, outcome: &str) {
        if let Overlay::Approval(request) = std::mem::take(&mut self.overlay) {
            if let Some(bridge) = &self.bridge {
                bridge.respond(request.rpc.clone(), json!({ "outcome": outcome }));
            }
        }
        self.open_next_approval();
    }

    /// Show the next queued approval when no overlay is open.
    pub fn open_next_approval(&mut self) {
        if matches!(self.overlay, Overlay::None) {
            if let Some(next) = self.approval_queue.pop() {
                self.overlay = Overlay::Approval(next);
            }
        }
    }

    /// Submit the open question batch, one answer per question.
    pub fn submit_questions(&mut self) {
        let Overlay::Question(request) = std::mem::take(&mut self.overlay) else {
            return;
        };
        let complete = request
            .questions
            .iter()
            .all(|question| !question.selected.is_empty());
        if !complete {
            self.overlay = Overlay::Question(request);
            return;
        }
        let answers: Vec<Value> = request
            .questions
            .iter()
            .map(|question| json!({ "id": question.id, "selected": question.selected }))
            .collect();
        if let Some(bridge) = &self.bridge {
            bridge.respond(request.rpc, json!({ "answers": answers }));
        }
    }

    /// Cancel the open question batch.
    pub fn cancel_questions(&mut self) {
        if let Overlay::Question(request) = std::mem::take(&mut self.overlay) {
            if let Some(bridge) = &self.bridge {
                bridge.respond(request.rpc, json!({ "cancelled": true }));
            }
        }
    }

    /// Toggle a disclosure row.
    pub fn toggle(&mut self, key: impl Into<String>) {
        let key = key.into();
        if !self.expanded.remove(&key) {
            self.expanded.insert(key);
        }
    }

    /// Drain bridge events and land them in state. Returns true when the view changed.

    /// Persist the composer draft per Session and restore it after navigation.
    fn sync_draft(&mut self) -> bool {
        let key = self.session.id.clone();
        let mut changed = false;
        if self.draft_owner != key {
            if !self.draft_owner.is_empty() && self.draft.text != self.draft_seen {
                if self.draft.text.is_empty() {
                    self.session_state.drafts.remove(&self.draft_owner);
                } else {
                    self.session_state
                        .drafts
                        .insert(self.draft_owner.clone(), self.draft.text.clone());
                }
                self.session_state.save();
            }
            self.draft_owner = key.clone();
            let restored = self.session_state.drafts.get(&key).cloned().unwrap_or_default();
            if self.draft.text != restored {
                self.draft = TextEdit::new(restored.clone());
                changed = true;
            }
            self.draft_seen = restored;
            return changed;
        }
        if self.draft.text != self.draft_seen {
            self.draft_seen = self.draft.text.clone();
            if self.draft_seen.is_empty() {
                self.session_state.drafts.remove(&key);
            } else {
                self.session_state
                    .drafts
                    .insert(key, self.draft_seen.clone());
            }
            self.session_state.save();
            changed = true;
        }
        changed
    }

    pub fn poll(&mut self, time: f64, tx: &mut Tx) -> bool {
        self.now = time;
        let mut changed = self.sync_draft();
        if let Some((_, until)) = &self.toast {
            if time >= *until {
                self.toast = None;
                changed = true;
            }
        }
        for terminal in &self.terminals {
            if terminal.take_dirty() {
                changed = true;
            }
        }
        if let Some(host) = self.browser.as_mut() {
            let visible: Vec<u64> = if self.view == View::Browser {
                self.browser_tab.into_iter().collect()
            } else {
                Vec::new()
            };
            host.set_visible_tabs(&visible);
            if host.poll() {
                changed = true;
            }
        }
        let mut events = Vec::new();
        if let Some(bridge) = &self.bridge {
            while let Some(event) = bridge.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            changed |= self.handle_bridge(event, tx);
        }
        let mut history = Vec::new();
        if let Some(rx) = &self.history_rx {
            while let Ok(event) = rx.try_recv() {
                history.push(event);
            }
        }
        for event in history {
            match event {
                HistoryEvent::Scanned(summaries) => {
                    self.history = summaries;
                    if let Some(child) = self.fork_child.clone() {
                        if let Some(index) =
                            self.history.iter().position(|summary| summary.id == child)
                        {
                            self.fork_child = None;
                            self.open_history(index);
                        }
                    }
                    self.try_open_pending_session();
                    changed = true;
                }
                HistoryEvent::Loaded(session) => {
                    let mut session = *session;
                    for turn in &mut session.turns {
                        if turn.is_running() {
                            turn.status = crate::model::TurnStatus::Interrupted;
                        }
                    }
                    session.status = RunStatus::Idle;
                    self.session = session;
                    self.needs_resume = true;
                    self.awaiting_turn = false;
                    self.prompt_request = None;
                    self.overlay = Overlay::None;
                    self.view = View::Session;
                    self.session_tab = SessionTab::Chat;
                    self.pending_cwd = None;
                    self.inspector_root = None;
                    self.files.clear();
                    self.file_preview = None;
                    self.selected_file = None;
                    self.terminals.clear();
                    self.terminal_active = 0;
                    self.terminal_screen = None;
                    self.terminal_error = None;
                    self.feedback.clear();
                    self.feedback_list_request = None;
                    self.feedback_action_request = None;
                    tx.scroll_to_bottom("transcript");
                    tx.focus("composer", true);
                    changed = true;
                    self.request_feedback();
                    if self.inspector_open {
                        self.refresh_inspector();
                    }
                }
                HistoryEvent::Failed(message) => {
                    self.notify(message, tx);
                    changed = true;
                }
            }
        }
        let mut panels = Vec::new();
        if let Some(rx) = &self.panel_rx {
            while let Ok(event) = rx.try_recv() {
                panels.push(event);
            }
        }
        for event in panels {
            match event {
                PanelEvent::Loaded {
                    workspaces,
                    automation,
                    profile,
                    plugin_versions,
                    connectors,
                    profile_files,
                } => {
                    self.workspaces = workspaces;
                    self.automation = automation;
                    self.profile = profile;
                    self.plugin_versions = plugin_versions;
                    self.connectors = connectors;
                    self.profile_files = profile_files;
                    self.panel_busy = false;
                    changed = true;
                }
                PanelEvent::PluginFinished {
                    action,
                    package,
                    result,
                } => {
                    self.panel_busy = false;
                    self.plugin_busy = None;
                    match result {
                        Ok(_) => {
                            let verb = match action {
                                crate::dsh_state::PluginAction::Add => "Installed",
                                crate::dsh_state::PluginAction::Remove => "Removed",
                            };
                            self.notify(format!("{verb} {package}"), tx);
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => {
                            self.notify(format!("{package}: {error}"), tx);
                        }
                    }
                    changed = true;
                }
                PanelEvent::Failed(error) => {
                    self.panel_error = Some(error);
                    self.panel_busy = false;
                    changed = true;
                }
            }
        }
        if let Some(rx) = &self.update_rx {
            if let Ok(result) = rx.try_recv() {
                self.update_rx = None;
                self.update_busy = false;
                match result {
                    Ok((local, latest)) => self.update_check = Some((local, latest)),
                    Err(error) => self.update_error = Some(error),
                }
                changed = true;
            }
        }
        if let Some(rx) = &self.prs_rx {
            if let Ok(result) = rx.try_recv() {
                self.prs_busy = false;
                self.prs_rx = None;
                match result {
                    Ok(prs) => self.pull_requests = Some(prs),
                    Err(error) => self.prs_error = Some(error),
                }
                changed = true;
            }
        }
        if let Some(rx) = &self.pr_diff_rx {
            if let Ok(result) = rx.try_recv() {
                self.pr_diff_rx = None;
                match result {
                    Ok(diff) => self.pr_diff = Some(diff),
                    Err(error) => {
                        self.pr_diff_error = Some(error);
                        self.overlay = Overlay::None;
                    }
                }
                changed = true;
            }
        }
        if let Some(rx) = &self.pr_review_rx {
            if let Ok(result) = rx.try_recv() {
                self.pr_review_rx = None;
                self.pr_review_busy = false;
                match result {
                    Ok(()) => {
                        self.notify("Pull-request review submitted", tx);
                        self.load_pull_requests();
                    }
                    Err(error) => self.notify(format!("PR review · {error}"), tx),
                }
                changed = true;
            }
        }
        if let Some(rx) = &self.pr_inline_rx {
            if let Ok(result) = rx.try_recv() {
                self.pr_inline_rx = None;
                self.pr_inline_busy = false;
                match result {
                    Ok(()) => {
                        self.notify("Inline review comment added", tx);
                        self.load_pull_requests();
                    }
                    Err(error) => self.notify(format!("Inline review · {error}"), tx),
                }
                changed = true;
            }
        }
        if let Some(rx) = &self.updates_rx {
            if let Ok(updates) = rx.try_recv() {
                self.plugin_updates = Some(updates);
                self.updates_busy = false;
                self.updates_rx = None;
                changed = true;
            }
        }
        let mut inspector = Vec::new();
        if let Some(rx) = &self.inspector_rx {
            while let Ok(event) = rx.try_recv() {
                inspector.push(event);
            }
        }
        for event in inspector {
            match event {
                InspectorEvent::Loaded {
                    root,
                    files,
                    environment,
                } => {
                    self.inspector_root = Some(root);
                    self.files = files;
                    self.environment = environment;
                    self.inspector_busy = false;
                    changed = true;
                }
                InspectorEvent::Preview { relative, result } => match result {
                    Ok((preview, image)) => {
                        if let (Some(cache), Some(bytes)) = (&self.image_cache, &image) {
                            let _ = cache.load(bytes.clone());
                        }
                        self.file_image = image;
                        self.file_preview = Some(FilePreview {
                            relative,
                            text: preview.text,
                            truncated: preview.truncated,
                        });
                    }
                    Err(error) => self.notify(error, tx),
                },
            }
        }
        let mut profile_events = Vec::new();
        if let Some(rx) = &self.profile_rx {
            while let Ok(event) = rx.try_recv() {
                profile_events.push(event);
            }
        }
        for event in profile_events {
            match event {
                ProfileEvent::Loaded(result) => {
                    self.profile_busy = false;
                    match result {
                        Ok(patch) => {
                            self.profile_draft = TextEdit::new(patch.text);
                            self.profile_error = None;
                        }
                        Err(error) => self.profile_error = Some(error),
                    }
                    changed = true;
                }
                ProfileEvent::Applied(result) => {
                    self.profile_busy = false;
                    match result {
                        Ok(_) => {
                            self.profile_error = None;
                            self.overlay = Overlay::None;
                            self.notify("Profile updated · restarting the runtime", tx);
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => {
                            self.profile_error = Some(error.clone());
                            self.notify(error, tx);
                        }
                    }
                    changed = true;
                }
            }
        }
        changed
    }

    /// Apply one runtime event.
    fn handle_bridge(&mut self, event: Event, tx: &mut Tx) -> bool {
        match event {
            Event::Ready { .. } => {
                self.phase = RuntimePhase::Ready;
                self.stderr_tail.clear();
                if let Some(session) = self.resume_on_ready.take() {
                    if let Some(bridge) = &self.bridge {
                        self.resume_request = Some(bridge.resume(&session));
                    }
                }
                if self.session.status == RunStatus::Starting {
                    self.session.status = RunStatus::Idle;
                }
                self.request_host_state();
                if self.settings_tab == SettingsTab::Config {
                    self.request_settings();
                }
                if self.settings_tab == SettingsTab::Account {
                    self.request_account();
                }
                tx.focus("composer", true);
                tx.instant();
                true
            }
            Event::StartFailed { message } => {
                self.phase = RuntimePhase::Failed { message };
                self.session.status = RunStatus::Failed;
                tx.instant();
                true
            }
            Event::SessionEvent { session_id, event } => {
                if session_id != self.session.id {
                    return false;
                }
                let changed = crate::model::events::apply_event(&mut self.session, &event);
                if self.session.queued.is_none() {
                    self.queued_id = None;
                }
                if changed {
                    tx.scroll_to_bottom("transcript");
                }
                if event.get("type").and_then(Value::as_str) == Some("assistant/message") {
                    self.request_feedback();
                }
                if event.get("type").and_then(Value::as_str) == Some("turn/end")
                    && event
                        .get("data")
                        .and_then(|data| data.get("reason"))
                        .and_then(|reason| reason.get("kind"))
                        .and_then(Value::as_str)
                        == Some("error")
                {
                    self.desktop_notification("Turn failed", &self.session.title);
                }
                changed
            }
            Event::SessionStatus { session_id, status } => {
                if session_id != self.session.id {
                    return false;
                }
                let changed = crate::model::events::apply_status(&mut self.session, &status);
                changed
            }
            Event::ApprovalRequest {
                id,
                tool_name,
                call_id,
                reason,
                ..
            } => {
                let request = ApprovalRequest {
                    rpc: id,
                    tool_name,
                    call_id,
                    reason,
                };
                self.desktop_notification(
                    "Approval needed",
                    &format!(
                        "{} · {}",
                        request.tool_name,
                        request.reason.as_deref().unwrap_or("")
                    ),
                );
                if matches!(self.overlay, Overlay::None) {
                    self.overlay = Overlay::Approval(request);
                } else {
                    self.approval_queue.push(request);
                }
                tx.instant();
                true
            }
            Event::UserQuestion {
                id,
                request_id,
                questions,
                ..
            } => {
                let questions = questions.iter().filter_map(parse_question).collect();
                self.overlay = Overlay::Question(QuestionRequest {
                    rpc: id,
                    request_id,
                    questions,
                });
                tx.instant();
                true
            }
            Event::UserQuestionCancelled { request_id } => {
                if let Overlay::Question(open) = &self.overlay {
                    if open.request_id == request_id {
                        self.overlay = Overlay::None;
                        return true;
                    }
                }
                false
            }
            Event::QueryCompleted { .. } => false,
            Event::SubagentStarted {
                child_session_id, ..
            } => {
                self.push_notice("Subagent started", Some(&child_session_id));
                true
            }
            Event::SubagentFinished {
                child_session_id,
                status,
                ..
            } => {
                let label = if status == "ok" {
                    "Subagent finished"
                } else {
                    "Subagent failed"
                };
                self.push_notice(label, Some(&child_session_id));
                true
            }
            Event::Response { id, result } => {
                if Some(id) == self.plugins_request {
                    self.plugins_request = None;
                    match result {
                        Ok(value) => match crate::host_state::parse_plugins(&value) {
                            Ok(plugins) => self.sdk_plugins = Some(plugins),
                            Err(error) => self.notify(error, tx),
                        },
                        Err(error) => self.notify(format!("Plugins inventory · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.connectors_request {
                    self.connectors_request = None;
                    match result {
                        Ok(value) => match crate::host_state::parse_connectors(&value) {
                            Ok(connectors) => self.sdk_connectors = Some(connectors),
                            Err(error) => self.notify(error, tx),
                        },
                        Err(error) => self.notify(format!("Connectors inventory · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.bundles_request {
                    self.bundles_request = None;
                    match result {
                        Ok(value) => match crate::host_state::parse_bundles(&value) {
                            Ok(bundles) => self.sdk_bundles = Some(bundles),
                            Err(error) => self.notify(error, tx),
                        },
                        Err(error) => self.notify(format!("Bundles inventory · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.presets_request {
                    self.presets_request = None;
                    match result {
                        Ok(value) => match crate::host_state::parse_presets(&value) {
                            Ok(presets) => self.sdk_presets = Some(presets),
                            Err(error) => self.notify(error, tx),
                        },
                        Err(error) => self.notify(format!("Preset inventory · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.bundle_toggle_request {
                    self.bundle_toggle_request = None;
                    match result {
                        Ok(value) => {
                            let application = value
                                .get("application")
                                .and_then(Value::as_str)
                                .unwrap_or("applied");
                            self.notify(format!("Bundle updated · {application}"), tx);
                            self.request_host_state();
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => self.notify(format!("Bundle change · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.plugin_toggle_request {
                    self.plugin_toggle_request = None;
                    match result {
                        Ok(value) => {
                            let application = value
                                .get("application")
                                .and_then(Value::as_str)
                                .unwrap_or("applied");
                            let enabled = value
                                .get("enabled")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                            self.notify(
                                format!(
                                    "Plugin {} · {application}",
                                    if enabled { "enabled" } else { "disabled" }
                                ),
                                tx,
                            );
                            self.request_host_state();
                            self.refresh_panels();
                        }
                        Err(error) => self.notify(format!("Plugin change · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.plugin_install_request || Some(id) == self.plugin_remove_request
                {
                    let installed = Some(id) == self.plugin_install_request;
                    if installed {
                        self.plugin_install_request = None;
                    } else {
                        self.plugin_remove_request = None;
                    }
                    self.plugin_busy = None;
                    self.panel_busy = false;
                    match result {
                        Ok(value) => {
                            let application = value
                                .get("application")
                                .and_then(Value::as_str)
                                .unwrap_or("applied");
                            let bundle = value
                                .get("bundle")
                                .and_then(Value::as_str)
                                .unwrap_or_default();
                            self.notify(
                                if installed {
                                    format!("Installed {bundle} · {application}")
                                } else {
                                    format!("Removed bundle · {application}")
                                },
                                tx,
                            );
                            self.request_host_state();
                            self.refresh_panels();
                            self.restart_runtime(tx);
                        }
                        Err(error) => self.notify(format!("Plugin change · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.connector_restart_request {
                    self.connector_restart_request = None;
                    match result {
                        Ok(_) => {
                            self.notify("Restarting connector…", tx);
                            self.request_host_state();
                        }
                        Err(error) => self.notify(format!("Connector restart · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.connector_auth_request {
                    self.connector_auth_request = None;
                    match result {
                        Ok(value) => {
                            if let Some(auth) = &mut self.connector_auth {
                                if let Some(attempt) = value.get("id").and_then(Value::as_str) {
                                    auth.attempt = attempt.to_string();
                                }
                                if let Some(phase) = value.get("phase").and_then(Value::as_str) {
                                    auth.phase = phase.to_string();
                                }
                                auth.url =
                                    value.get("url").and_then(Value::as_str).map(str::to_string);
                                auth.error = value
                                    .get("error")
                                    .and_then(Value::as_str)
                                    .map(str::to_string);
                            }
                            self.request_host_state();
                        }
                        Err(error) => {
                            if let Some(auth) = &mut self.connector_auth {
                                auth.phase = "failed".into();
                                auth.error = Some(error.to_string());
                            }
                        }
                    }
                    return true;
                }
                if Some(id) == self.connector_auth_cancel_request {
                    self.connector_auth_cancel_request = None;
                    match result {
                        Ok(_) => {
                            self.connector_auth = None;
                            self.overlay = Overlay::None;
                            self.notify("Authorization cancelled", tx);
                            self.request_host_state();
                        }
                        Err(error) => self.notify(format!("Cancel authorization · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.connector_signout_request {
                    self.connector_signout_request = None;
                    match result {
                        Ok(_) => {
                            self.connector_auth = None;
                            self.overlay = Overlay::None;
                            self.notify("Connector signed out", tx);
                            self.request_host_state();
                            self.refresh_panels();
                        }
                        Err(error) => self.notify(format!("Connector sign-out · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.market_indexes_request {
                    self.market_indexes_request = None;
                    self.market_busy = false;
                    match result {
                        Ok(value) => {
                            let indexes = crate::market::parse_indexes(&value);
                            let selected = self
                                .market_selected
                                .clone()
                                .filter(|url| indexes.iter().any(|index| &index.url == url))
                                .or_else(|| indexes.first().map(|index| index.url.clone()));
                            self.market_indexes = Some(indexes);
                            self.market_selected = selected;
                            self.market_busy = false;
                            if self.market_selected.is_some() {
                                self.request_market_search();
                            }
                        }
                        Err(error) => {
                            self.market_error = Some(format!("Market indexes · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.market_detail_request {
                    self.market_detail_request = None;
                    let name = self.market_detail_name.take().unwrap_or_default();
                    match result {
                        Ok(value) => {
                            if let Some(detail) = crate::market::parse_detail(&value, &name) {
                                self.market_detail = Some(detail);
                            } else {
                                self.overlay = Overlay::None;
                                self.notify("No long description is available", tx);
                            }
                        }
                        Err(error) => {
                            self.overlay = Overlay::None;
                            self.notify(format!("Market detail · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.market_search_request {
                    self.market_search_request = None;
                    self.market_busy = false;
                    match result {
                        Ok(value) => {
                            self.market_page = Some(crate::market::parse_search(&value));
                            self.market_error = None;
                        }
                        Err(error) => {
                            self.market_error = Some(format!("Market search · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.market_set_request {
                    self.market_set_request = None;
                    self.market_busy = false;
                    match result {
                        Ok(_) => {
                            self.market_index_draft = TextEdit::new("");
                            self.market_indexes_request = None;
                            self.request_market_indexes();
                        }
                        Err(error) => {
                            self.market_error = Some(format!("Market index · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.credential_describe_request {
                    self.credential_describe_request = None;
                    if let Ok(value) = result {
                        self.credential_info = Some(crate::host_state::parse_credentials(&value));
                    }
                    return true;
                }
                if Some(id) == self.credential_write_request {
                    self.credential_write_request = None;
                    if let Err(error) = result {
                        self.notify(format!("Credential · {error}"), tx);
                    } else {
                        self.credential_describe_request = None;
                        self.request_credentials();
                    }
                    return true;
                }
                if Some(id) == self.settings_describe_request {
                    self.settings_describe_request = None;
                    match result {
                        Ok(value) => match crate::settings_form::parse_describe(&value) {
                            Ok(rows) => {
                                self.settings_namespaces = Some(rows);
                                self.settings_selected = 0;
                                self.seed_settings_edits();
                                self.settings_error = None;
                                self.request_credentials();
                            }
                            Err(error) => self.settings_error = Some(error),
                        },
                        Err(error) => {
                            self.settings_error =
                                Some(format!("Plugin settings · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.settings_save_request {
                    self.settings_save_request = None;
                    self.settings_busy = false;
                    match result {
                        Ok(value) => match crate::settings_form::parse_namespace(&value) {
                            Some(namespace) => {
                                if let Some(rows) = &mut self.settings_namespaces {
                                    if let Some(row) = rows.get_mut(self.settings_selected) {
                                        *row = namespace;
                                    }
                                }
                                self.seed_settings_edits();
                                self.settings_error = None;
                                self.notify("Plugin settings saved", tx);
                            }
                            None => {
                                self.settings_error =
                                    Some("settings/mutate returned no namespace".into());
                            }
                        },
                        Err(error) => {
                            self.settings_error = Some(format!("Save settings · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.schedule_catalog_request {
                    self.schedule_catalog_request = None;
                    match result {
                        Ok(value) => match crate::host_state::parse_schedule(&value) {
                            Ok(rows) => {
                                self.automation = rows
                                    .into_iter()
                                    .map(|row| crate::dsh_state::AutomationTask {
                                        id: row.id,
                                        title: row.title,
                                        prompt: row.prompt,
                                        kind: row.kind,
                                        status: row.status,
                                        scheduled_at: row.scheduled_at,
                                        target: row.target.unwrap_or_else(|| "session".into()),
                                        updated_at: row.updated_at,
                                    })
                                    .collect();
                                self.schedule_error = None;
                            }
                            Err(error) => self.schedule_error = Some(error),
                        },
                        Err(error) => {
                            self.schedule_error = Some(format!("Schedule catalog · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.schedule_action_request {
                    self.schedule_action_request = None;
                    self.schedule_busy = false;
                    match result {
                        Ok(value) => {
                            let code = value.get("code").and_then(Value::as_str);
                            self.notify(
                                match code {
                                    Some("schedule_conflict") => {
                                        "Schedule changed elsewhere; refreshed".to_string()
                                    }
                                    Some("schedule_not_found") => {
                                        "Schedule no longer exists".to_string()
                                    }
                                    Some("schedule_execution_pending") => {
                                        "A run is already in progress".to_string()
                                    }
                                    _ => "Schedule updated".to_string(),
                                },
                                tx,
                            );
                            self.request_host_state();
                            self.refresh_panels();
                        }
                        Err(error) => self.schedule_error = Some(format!("Schedule action · {error}")),
                    }
                    return true;
                }
                if Some(id) == self.rename_request {
                    self.rename_request = None;
                    match result {
                        Ok(value) => {
                            let title = value
                                .get("title")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string();
                            if let Some(target) = self.rename_target.take() {
                                if target == self.session.id {
                                    self.session.title = title.clone();
                                }
                            }
                            self.overlay = Overlay::None;
                            self.start_history();
                            self.notify(format!("Renamed session to {title}"), tx);
                        }
                        Err(error) => self.notify(format!("Rename session · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.account_state_request {
                    self.account_state_request = None;
                    self.account_busy = false;
                    match result {
                        Ok(value) => {
                            self.account_state = crate::host_state::parse_account_state(&value);
                            self.account_error = None;
                            if self
                                .account_state
                                .as_ref()
                                .is_some_and(|state| state.status == "credential-stored")
                            {
                                self.request_account_details();
                            } else {
                                self.account_profile = None;
                                self.account_balance = None;
                                self.account_notifications.clear();
                            }
                        }
                        Err(error) => {
                            self.account_error = Some(format!("Account status · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.account_profile_request {
                    self.account_profile_request = None;
                    match result {
                        Ok(value) => {
                            self.account_profile =
                                crate::host_state::parse_account_profile(&value);
                        }
                        Err(error) => {
                            self.account_error = Some(format!("Account profile · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.account_balance_request {
                    self.account_balance_request = None;
                    match result {
                        Ok(value) => {
                            self.account_balance =
                                crate::host_state::parse_account_balance(&value);
                        }
                        Err(error) => {
                            self.account_error = Some(format!("Account balance · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.account_notifications_request {
                    self.account_notifications_request = None;
                    match result {
                        Ok(value) => {
                            self.account_notifications =
                                crate::host_state::parse_account_notifications(&value);
                        }
                        Err(error) => {
                            self.account_error =
                                Some(format!("Account notifications · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.account_signout_request {
                    self.account_signout_request = None;
                    self.account_busy = false;
                    match result {
                        Ok(value) => {
                            self.account_state = crate::host_state::parse_account_state(&value);
                            self.account_profile = None;
                            self.account_balance = None;
                            self.account_notifications.clear();
                            self.account_error = None;
                            self.notify("Signed out of DeepSeek account", tx);
                        }
                        Err(error) => {
                            self.account_error = Some(format!("Sign out · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.account_signin_request {
                    self.account_signin_request = None;
                    self.account_busy = false;
                    match result {
                        Ok(value) => {
                            self.account_state = crate::host_state::parse_account_state(&value);
                            self.account_error = None;
                            if self
                                .account_state
                                .as_ref()
                                .and_then(|state| state.attempt_url.as_deref())
                                .is_some()
                            {
                                self.notify("Complete sign-in in the browser", tx);
                            }
                        }
                        Err(error) => {
                            self.account_error = Some(format!("Sign in · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.account_cancel_request {
                    self.account_cancel_request = None;
                    self.account_busy = false;
                    match result {
                        Ok(value) => {
                            self.account_state = crate::host_state::parse_account_state(&value);
                        }
                        Err(error) => {
                            self.account_error = Some(format!("Cancel sign-in · {error}"));
                        }
                    }
                    return true;
                }
                if Some(id) == self.commands_request {
                    self.commands_request = None;
                    match result {
                        Ok(value) => {
                            self.commands = crate::host_state::parse_commands(&value);
                            self.commands_session = Some(self.session.id.clone());
                        }
                        Err(error) => {
                            self.notify(format!("Commands · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.feedback_list_request {
                    self.feedback_list_request = None;
                    if let Ok(value) = &result {
                        self.feedback.clear();
                        for item in crate::host_state::parse_feedback_list(value) {
                            self.feedback.insert(item.message_id.clone(), item);
                        }
                    }
                    return true;
                }
                if Some(id) == self.feedback_action_request {
                    self.feedback_action_request = None;
                    match result {
                        Ok(value) => {
                            if let Some(item) = crate::host_state::parse_feedback_item(&value) {
                                self.feedback.insert(item.message_id.clone(), item);
                            } else if let Some(message_id) =
                                value.get("messageId").and_then(Value::as_str)
                            {
                                self.feedback.remove(message_id);
                            } else {
                                self.request_feedback();
                            }
                        }
                        Err(error) => self.notify(format!("Feedback · {error}"), tx),
                    }
                    return true;
                }
                if self
                    .action_card_request
                    .as_ref()
                    .is_some_and(|(request, _, _)| *request == id)
                {
                    let (_, _card, verb) = self.action_card_request.take().unwrap_or_default();
                    match result {
                        Ok(value) => match value.get("status").and_then(Value::as_str) {
                            Some("accepted") | Some("settled") => {
                                if verb == "enable" {
                                    self.request_host_state();
                                }
                                self.notify("Recommendation updated", tx);
                            }
                            Some("refused") | Some("unconfirmed") => {
                                let reason = value
                                    .get("reason")
                                    .and_then(Value::as_str)
                                    .unwrap_or("unavailable");
                                self.notify(format!("Recommendation · {reason}"), tx);
                            }
                            _ => self.notify("Recommendation · unexpected result", tx),
                        },
                        Err(error) => self.notify(format!("Recommendation · {error}"), tx),
                    }
                    return true;
                }
                if Some(id) == self.fork_request {
                    self.fork_request = None;
                    match result {
                        Ok(value) => {
                            let child = value
                                .get("sessionId")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string();
                            if child.is_empty() {
                                self.notify("Fork returned no session", tx);
                            } else {
                                let parent_title = self.session.title.clone();
                                let workspace = self.session.workspace.clone();
                                let mut next = Session::default();
                                next.id = child.clone();
                                next.workspace = workspace;
                                next.title = format!("{parent_title} (fork)");
                                next.status = RunStatus::Idle;
                                self.session = next;
                                self.needs_resume = false;
                                self.awaiting_turn = false;
                                self.pending_prompt = None;
                                self.pending_attachment = None;
                                self.pending_file_attachment = None;
                                self.overlay = Overlay::None;
                                self.view = View::Session;
                                self.fork_child = Some(child.clone());
                                self.start_history();
                                if let Some(prompt) = self.fork_prompt.take() {
                                    if let Some(bridge) = &self.bridge {
                                        self.prompt_request =
                                            Some(bridge.prompt(&child, &prompt, None));
                                        self.session.status = RunStatus::Running;
                                        self.awaiting_turn = true;
                                        self.notify("Replaying the edited prompt", tx);
                                    }
                                } else {
                                    self.notify("Session forked", tx);
                                }
                            }
                        }
                        Err(error) => {
                            self.fork_prompt = None;
                            self.notify(format!("Fork · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.queued_request {
                    self.queued_request = None;
                    if let Err(error) = result {
                        self.notify(format!("Queued prompt · {error}"), tx);
                    }
                    return true;
                }
                if Some(id) == self.skills_request {
                    self.skills_request = None;
                    match result {
                        Ok(value) => {
                            self.skills = Some(crate::host_state::parse_skills(&value));
                        }
                        Err(error) => {
                            self.skills = Some(Vec::new());
                            self.notify(format!("Skills · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.retry_request {
                    self.retry_request = None;
                    if let Err(error) = result {
                        self.session.status = RunStatus::Idle;
                        self.awaiting_turn = false;
                        self.notify(format!("Retry · {error}"), tx);
                    }
                    return true;
                }
                if Some(id) == self.file_upload_request {
                    self.file_upload_request = None;
                    let pending = self.pending_file_name.take().unwrap_or_default();
                    match result {
                        Ok(value) => {
                            let receipt = value
                                .get("receiptId")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string();
                            let file = value.get("file");
                            let name = file
                                .and_then(|file| file.get("name"))
                                .and_then(Value::as_str)
                                .unwrap_or(&pending)
                                .to_string();
                            let bytes = file
                                .and_then(|file| file.get("bytes"))
                                .and_then(Value::as_u64)
                                .unwrap_or(0);
                            if receipt.is_empty() {
                                self.notify("File upload returned no receipt", tx);
                            } else {
                                self.file_attachment = Some(FileAttachment {
                                    name: name.clone(),
                                    receipt_id: receipt,
                                    bytes,
                                });
                                self.notify(format!("{name} attached"), tx);
                            }
                        }
                        Err(error) => {
                            self.notify(format!("File upload · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.cwd_request {
                    self.cwd_request = None;
                    match result {
                        Ok(_) => {
                            if let Some(text) = self.pending_prompt.take() {
                                let attachment = self.pending_attachment.take();
                                let file = self.pending_file_attachment.take();
                                self.dispatch_prompt(text, attachment, file, tx);
                            }
                        }
                        Err(error) => {
                            self.pending_prompt = None;
                            self.session.queued = None;
                            self.session.status = RunStatus::Idle;
                            self.awaiting_turn = false;
                            self.notify(format!("Could not open the workspace · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.resume_request {
                    self.resume_request = None;
                    match result {
                        Ok(_) => {
                            self.needs_resume = false;
                            if let Some(text) = self.pending_prompt.take() {
                                let attachment = self.pending_attachment.take();
                                let file = self.pending_file_attachment.take();
                                self.dispatch_prompt(text, attachment, file, tx);
                            }
                        }
                        Err(error) => {
                            self.pending_prompt = None;
                            self.session.queued = None;
                            self.session.status = RunStatus::Idle;
                            self.awaiting_turn = false;
                            self.notify(format!("Could not resume the session · {error}"), tx);
                        }
                    }
                    return true;
                }
                if Some(id) == self.init_request {
                    self.init_request = None;
                    if let Err(error) = result {
                        self.phase = RuntimePhase::Failed {
                            message: error.to_string(),
                        };
                        tx.instant();
                        return true;
                    }
                    return false;
                }
                if Some(id) == self.prompt_request {
                    self.prompt_request = None;
                    match result {
                        Ok(value) => {
                            if let Some(message_id) =
                                value.get("messageId").and_then(Value::as_str)
                            {
                                self.queued_id = Some(message_id.to_string());
                            }
                        }
                        Err(error) => {
                            self.session.queued = None;
                            self.session.status = RunStatus::Idle;
                            self.awaiting_turn = false;
                            self.notify(format!("Prompt failed · {error}"), tx);
                            return true;
                        }
                    }
                }
                false
            }
            Event::Disconnected {
                message,
                stderr_tail,
            } => {
                self.stderr_tail = stderr_tail;
                self.session.status = RunStatus::Failed;
                self.phase = RuntimePhase::Failed { message };
                self.queued_stop();
                tx.instant();
                true
            }
        }
    }

    fn push_notice(&mut self, text: &str, child: Option<&str>) {
        let label = match child {
            Some(id) => format!("{text} · {}", crate::model::session::clip(id, 18)),
            None => text.to_string(),
        };
        if let Some(turn) = self.session.turns.last_mut() {
            turn.items.push(Item::Notice {
                level: crate::model::NoticeLevel::Info,
                text: label,
            });
        }
    }

    fn queued_stop(&mut self) {
        self.awaiting_turn = false;
        self.session.queued = None;
    }
}

fn parse_question(value: &Value) -> Option<Question> {
    let id = value.get("id")?.as_str()?.to_string();
    let question = value.get("question")?.as_str()?.to_string();
    let options = value
        .get("options")
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .filter_map(|option| {
                    Some(QuestionOption {
                        label: option.get("label")?.as_str()?.to_string(),
                        description: option
                            .get("description")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Some(Question {
        id,
        question,
        detail: value
            .get("detail")
            .and_then(Value::as_str)
            .map(str::to_string),
        header: value
            .get("header")
            .and_then(Value::as_str)
            .map(str::to_string),
        options,
        multi: value
            .get("multiSelect")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        selected: Vec::new(),
    })
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let bits = (first << 16) | (second << 8) | third;
        encoded.push(ALPHABET[(bits >> 18) as usize & 63] as char);
        encoded.push(ALPHABET[(bits >> 12) as usize & 63] as char);
        encoded.push(if chunk.len() > 1 {
            ALPHABET[(bits >> 6) as usize & 63] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            ALPHABET[bits as usize & 63] as char
        } else {
            '='
        });
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starting_in_a_workspace_sets_the_session_directory() {
        let mut app = App::default();
        app.workspaces = vec![crate::dsh_state::Workspace {
            id: "ws-1".into(),
            title: "lumen".into(),
            path: "/work/lumen".into(),
            session_ids: Vec::new(),
            is_default: false,
        }];
        app.start_in_workspace(0);
        assert_eq!(app.view, View::Session);
        assert_eq!(app.config.workspace, PathBuf::from("/work/lumen"));
        assert_eq!(app.session.workspace, "/work/lumen");
        assert_eq!(app.pending_cwd.as_deref(), Some("/work/lumen"));
    }

    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"hello\n"), "aGVsbG8K");
    }
}
