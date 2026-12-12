//! Modal overlay surfaces and their request payloads.

use crate::runtime::RpcId;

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
    /// Composer execution-environment dropdown anchored to its chip.
    EnvironmentMenu,
    /// Voice setup dialog opened from the mic-area setup chip.
    VoiceSetup,
    /// IM bot create/edit dialog opened from the Extensions Bots tab.
    ImBot,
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
    RenameWorkspace { id: String },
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
