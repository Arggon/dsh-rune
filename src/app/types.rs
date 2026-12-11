//! Shared enums and value types for application state.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::model::Session;
use crate::runtime::RpcId;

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
    /// Installed plugins, market discovery, connectors, skills, and profile.
    Extensions,
    /// File changes announced by the active session.
    Review,
    /// Embedded Chromium browser.
    Browser,
}

impl View {
    /// Sentence-case title for the panel header.
    pub fn title(self) -> &'static str {
        match self {
            Self::Session => crate::t!("app.view.session"),
            Self::Workspaces => crate::t!("app.view.workspaces"),
            Self::Automation => crate::t!("app.view.automation"),
            Self::Extensions => crate::t!("app.view.extensions"),
            Self::Review => crate::t!("app.view.review"),
            Self::Browser => crate::t!("app.view.browser"),
        }
    }

    /// Locale-independent name for element keys (never shown).
    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Workspaces => "Workspaces",
            Self::Automation => "Automation tasks",
            Self::Extensions => "Extensions",
            Self::Review => "Review changes",
            Self::Browser => "Browser",
        }
    }
}

/// Internal tab of the Extensions view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtensionsTab {
    /// Composed plugins and bundles.
    #[default]
    Installed,
    /// Configured plugin market indexes and search.
    Discover,
    /// Configured MCP connectors.
    Connectors,
    /// Host skill inventory.
    Skills,
    /// Profile patch and connector forms.
    Profile,
}

impl ExtensionsTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Installed => crate::t!("app.extensions_tab.installed"),
            Self::Discover => crate::t!("app.extensions_tab.discover"),
            Self::Connectors => crate::t!("app.extensions_tab.connectors"),
            Self::Skills => crate::t!("app.extensions_tab.skills"),
            Self::Profile => crate::t!("app.extensions_tab.profile"),
        }
    }

    /// Locale-independent name for element keys (never shown).
    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Discover => "Discover",
            Self::Connectors => "Connectors",
            Self::Skills => "Skills",
            Self::Profile => "Profile",
        }
    }

    /// Parse a current or legacy Extensions tab name.
    pub fn from_legacy_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "installed" | "plugins" | "plugin" => Some(Self::Installed),
            "discover" | "market" => Some(Self::Discover),
            "connectors" | "connector" | "mcp" => Some(Self::Connectors),
            "skills" | "skill" => Some(Self::Skills),
            "profile" => Some(Self::Profile),
            _ => None,
        }
    }
}

impl View {
    /// Parse a current or legacy top-level view name.
    ///
    /// Legacy `plugin`, `plugins`, `discover`, `market`, `skill`, `skills`,
    /// `connectors`, `connector`, and `profile` names map to
    /// `View::Extensions` with the matching Extensions tab.
    pub fn from_legacy_name(name: &str) -> Option<(Self, Option<ExtensionsTab>)> {
        let key = name.trim().to_ascii_lowercase();
        let tab = ExtensionsTab::from_legacy_name(&key);
        let view = match key.as_str() {
            "session" | "sessions" => Self::Session,
            "workspaces" | "workspace" => Self::Workspaces,
            "automation" => Self::Automation,
            "review" => Self::Review,
            "browser" => Self::Browser,
            "extensions" | "extension" => Self::Extensions,
            "plugins" | "plugin" | "discover" | "market" | "skills" | "skill" | "connectors"
            | "connector" | "profile" => Self::Extensions,
            _ => return None,
        };
        Some((view, if view == Self::Extensions { tab } else { None }))
    }
}

/// Body shown under the session tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionTab {
    /// Transcript and composer.
    #[default]
    Chat,
    /// Turns, steps, tool calls, and per-turn statistics.
    Activity,
}

impl SessionTab {
    /// Tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => crate::t!("app.session_tab.chat"),
            Self::Activity => crate::t!("app.session_tab.activity"),
        }
    }

    /// Locale-independent name for element keys (never shown).
    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Activity => "Activity",
        }
    }
}

/// Selected step inside the Activity tab.
///
/// `Overview` lists every turn with its statistics. `Step` drills into one
/// step and shows its tool calls and the raw session-log events covering
/// it. Change it only through the App activity transition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActivityDrillDown {
    /// Turn list and statistics table.
    #[default]
    Overview,
    Step {
        turn: u64,
        step: u64,
    },
}

/// Panel selected inside the right inspector.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    /// Workspace file tree and preview.
    #[default]
    Files,
    /// Git facts, goals, timeline reports, subagents, team tasks, and jobs.
    Environment,
    /// Interactive shell in the session workspace.
    Terminal,
}

impl InspectorTab {
    /// Tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Files => crate::t!("app.inspector_tab.files"),
            Self::Environment => crate::t!("app.inspector_tab.environment"),
            Self::Terminal => crate::t!("app.inspector_tab.terminal"),
        }
    }

    /// Locale-independent name for element keys (never shown).
    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Files => "Files",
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
    /// DeepSeek account state and profile.
    Account,
    /// Runtime and launch details.
    Runtime,
    /// Keyboard shortcut assignments.
    Shortcuts,
}

impl SettingsTab {
    /// Tab label.
    pub fn label(self) -> &'static str {
        match self {
            Self::General => crate::t!("app.settings_tab.general"),
            Self::Models => crate::t!("app.settings_tab.models"),
            Self::Account => crate::t!("app.settings_tab.account"),
            Self::Runtime => crate::t!("app.settings_tab.runtime"),
            Self::Shortcuts => crate::t!("app.settings_tab.shortcuts"),
        }
    }

    /// Locale-independent name for element keys (never shown).
    pub fn stable_name(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Models => "Models",
            Self::Account => "Account",
            Self::Runtime => "Runtime",
            Self::Shortcuts => "Shortcuts",
        }
    }
}

/// Plugin configuration detail open inside Extensions > Installed.
///
/// Holds the namespaces shown on the detail page in describe order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDetail {
    /// Display title for the detail header.
    pub title: String,
    /// One-line description under the title (package or inventory text).
    pub description: String,
    /// Namespace names this detail edits.
    pub namespaces: Vec<String>,
}

/// Bundle detail open inside Extensions > Installed.
///
/// Holds the bundle row as reported when the detail opened; the view
/// prefers the live row by name so an install refresh flips its state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleDetail {
    /// Bundle row snapshot from `plugins/bundles`.
    pub bundle: crate::host_state::SdkBundle,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketSearchSnapshot {
    pub index_url: String,
    pub query: String,
    pub category: Option<String>,
}

impl MarketSearchSnapshot {
    pub fn new(index_url: String, query: &str, category: Option<String>) -> Self {
        Self {
            index_url,
            query: query.trim().to_string(),
            category,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePreviewError {
    pub relative: String,
    pub message: String,
}

/// Results produced by the background session-history reader.
pub(super) enum HistoryEvent {
    Scanned(Vec<crate::history::SessionSummary>),
    Loaded(Box<Session>),
    Failed(String),
}

/// One preview result: the bounded preview plus optional image bytes.
pub(super) type PreviewResult = Result<
    (crate::workspace_files::Preview, Option<std::sync::Arc<[u8]>>),
    String,
>;

/// Results produced by the inspector reader.
pub(super) enum InspectorEvent {
    Loaded {
        root: PathBuf,
        files: Vec<crate::workspace_files::FileEntry>,
        environment: crate::workspace_files::Environment,
    },
    Preview {
        relative: String,
        result: PreviewResult,
    },
    /// Workspace upload copies finished; carries the copied count.
    Uploaded {
        result: Result<usize, String>,
    },
    /// A document conversion for rendered preview finished.
    Rendered {
        result: Result<PathBuf, String>,
    },
}

/// The panel reader's loaded inventory, boxed inside [`PanelEvent::Loaded`].
pub(super) struct PanelLoaded {
    pub(super) workspaces: Vec<crate::dsh_state::Workspace>,
    pub(super) automation: Vec<crate::dsh_state::AutomationTask>,
    pub(super) profile: Option<crate::dsh_state::ProfileInventory>,
    pub(super) plugin_versions: BTreeMap<String, String>,
    pub(super) connectors: Vec<crate::connectors::Connector>,
    pub(super) profile_files: Option<crate::connectors::ProfileFiles>,
}

/// Results produced by the background panel reader and plugin commands.
pub(super) enum PanelEvent {
    Loaded(Box<PanelLoaded>),
    PluginFinished {
        action: crate::dsh_state::PluginAction,
        package: String,
        result: Result<String, String>,
    },
    /// The profile inventory could not be read.
    Failed(String),
}

/// Results produced by profile patch workers.
pub(super) enum ProfileEvent {
    Loaded(Result<crate::profile_config::Patch, String>),
    Applied(Result<Option<PathBuf>, String>),
    /// Load one connector block for editing.
    ConnectorLoaded(Result<EditableConnector, String>),
    /// Load one provider block for the Models detail edit form.
    ProviderLoaded(ProviderLoad),
    /// A provider add, edit, or remove patch job finished.
    ProviderApplied(Result<ProviderApplyOutcome, String>),
}

/// What a finished provider job did to the patch.
pub(super) enum ProviderApplyOutcome {
    /// The patch was applied through the validated path.
    Applied,
    /// A merge-add found every submitted model already on the entry,
    /// so the patch is unchanged and nothing was applied.
    AlreadyConnected(String),
}

/// One provider-block load, tagged with the provider it was read for
/// so a late completion cannot seed the detail page of another
/// provider the user has since opened.
pub(super) struct ProviderLoad {
    /// Provider route the load was requested for.
    pub provider: String,
    /// Parsed block, or the read failure for that provider.
    pub result: Result<EditableProvider, String>,
}

/// One provider block parsed from the patch for the edit form.
pub(super) struct EditableProvider {
    /// Parsed provider spec.
    pub spec: crate::profile_config::ProviderSpec,
}

/// One provider profile patch operation executed on a worker thread.
pub(super) enum ProviderJob {
    /// Append one provider route, optionally enabling the llm-zen-proxy
    /// plugin in the same validated patch write (Zen proxy template).
    Add {
        /// Route spec from the form.
        spec: crate::profile_config::ProviderSpec,
        enable_zen_proxy: bool,
        /// Merge into an existing route entry instead of refusing a
        /// duplicate (catalog templates, today OpenCode Go).
        merge: bool,
    },
    /// Replace one provider route block.
    Edit {
        /// Route id the block was written under.
        original: String,
        /// Replacement spec from the form.
        spec: crate::profile_config::ProviderSpec,
    },
    /// Remove one provider route block.
    Remove {
        /// Route id to remove.
        provider: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ModelDetectionState {
    Idle,
    Detecting,
    Done(Vec<String>),
    Failed(crate::model_detection::ModelDetectionError),
}

/// Which provider job outcome the next `ProviderApplied` settles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProviderPending {
    /// An Integrations add; success returns to the picker or Settings.
    Add,
    /// A Models detail edit; success stays on the detail page.
    Edit,
    /// A Models detail removal; success closes the detail page.
    Remove,
}

/// One connector block parsed from the patch for the edit form.
pub(super) struct EditableConnector {
    /// Loader entry id (`mcp-<server>`).
    pub id: String,
    /// Parsed connector spec.
    pub spec: crate::profile_config::ConnectorSpec,
}

/// One profile patch operation executed on a worker thread.
pub(super) enum ProfileJob {
    Save(String),
    Override {
        id: String,
        package: String,
        enabled: bool,
    },
    Connector(crate::profile_config::ConnectorSpec),
    /// Replace one inserted connector block in place.
    ConnectorEdit {
        /// Server name the block was inserted under.
        original_server: String,
        /// Replacement spec from the form.
        spec: crate::profile_config::ConnectorSpec,
    },
    /// Remove one inserted connector block.
    ConnectorRemove {
        /// Server name of the block to remove.
        server: String,
    },
    /// Enable or disable one inserted connector block.
    ConnectorEnabled {
        /// Server name of the block to update.
        server: String,
        /// Requested enablement.
        enabled: bool,
    },
    /// Replace one preset declaration's plugins list in the profile patch.
    Preset {
        /// Preset identity the override row targets (`preset-<id>`).
        id: String,
        /// Edited entry-list YAML for the declaration's plugins.
        plugins: String,
    },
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
    /// Agent preset picker for the next prompt on a blank session.
    Preset,
    /// Composer permission dropdown anchored to the permission chip.
    PermissionMenu,
    /// Manage-models visibility list opened from the model picker.
    ManageModels,
    /// Integrations add-provider dialog opened from the model picker.
    Integrations,
    /// Appearance and runtime details.
    Settings,
    /// Attach choices for the next prompt.
    AttachChooser,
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
    /// Structured creation of one scheduled task.
    CreateSchedule,
    /// Confirm deletion of one scheduled task.
    DeleteSchedule {
        /// Task identity.
        id: String,
        /// Task title.
        title: String,
        /// Stored revision to send with the delete.
        updated_at: Option<String>,
    },
    /// Confirm removal of one workspace from the registry.
    DeleteWorkspace {
        /// Workspace identity.
        id: String,
        title: String,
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
        id: String,
    },
    /// Confirm a guarded hunk apply/revert write (`hunk: None` means the whole file).
    ConfirmHunk {
        /// Recorded hunk path.
        path: String,
        /// Hunk index within the file, when the operation targets one hunk.
        hunk: Option<usize>,
        /// Apply or revert.
        op: crate::hunk::HunkOp,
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
    /// Full text of one submitted plan.
    PlanPreview {
        /// Plan heading title.
        title: String,
        /// Complete plan Markdown.
        markdown: String,
    },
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

/// One staged attachment for the next prompt, image or uploaded file.
#[derive(Clone, Debug)]
pub enum StagedAttachment {
    /// An inline image attachment.
    Image(ImageAttachment),
    /// An uploaded file attachment.
    File(FileAttachment),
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
            .or_else(|| {
                std::env::current_dir()
                    .ok()
                    .and_then(|cwd| crate::runtime::launch::checkout_root_from(&cwd))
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
