use crate::runtime::RpcId;

#[derive(Clone, Debug, Default)]
pub enum Overlay {
    #[default]
    None,
    Approval(ApprovalRequest),
    Question(QuestionRequest),
    Model,
    Preset,
    PermissionMenu,
    EnvironmentMenu,
    VoiceSetup,
    ImBot,
    ManageModels,
    Integrations,
    Settings,
    AttachChooser,
    InstallPlugin {
        action: crate::dsh_state::PluginAction,
    },
    ProfileEditor,
    AddConnector,
    ConnectorAuth,
    CreateSchedule,
    DeleteSchedule {
        id: String,
        title: String,
        updated_at: Option<String>,
    },
    DeleteWorkspace {
        id: String,
        title: String,
    },
    FileEditor,
    SessionMenu {
        id: String,
        title: String,
    },
    RenameSession {
        id: String,
    },
    RenameWorkspace {
        id: String,
    },
    ConfirmHunk {
        path: String,
        hunk: Option<usize>,
        op: crate::hunk::HunkOp,
    },
    SignOutAccount,
    Feedback {
        rating: String,
    },
    AttachImage,
    AttachFile,
    About,
    ConfirmQuit,
    Credential {
        reference: String,
    },
    EditPrompt,
    MarketDetail,
    PullDiff,
    PlanPreview {
        title: String,
        markdown: String,
    },
    PrReview {
        number: u64,
        approve: bool,
    },
    PrInline {
        number: u64,
    },
    EditQueued {
        item: String,
    },
}

pub struct ConnectorAuth {
    pub server: String,
    pub attempt: String,
    pub phase: String,
    pub url: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ApprovalRequest {
    pub rpc: RpcId,
    pub tool_name: String,
    pub call_id: Option<String>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ImageAttachment {
    pub name: String,
    pub mime: String,
    pub data: String,
}

#[derive(Clone, Debug)]
pub struct FileAttachment {
    pub name: String,
    pub receipt_id: String,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub enum StagedAttachment {
    Image(ImageAttachment),
    File(FileAttachment),
}

#[derive(Clone, Debug)]
pub struct QuestionRequest {
    pub rpc: RpcId,
    pub request_id: String,
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug)]
pub struct Question {
    pub id: String,
    pub question: String,
    pub detail: Option<String>,
    pub header: Option<String>,
    pub options: Vec<QuestionOption>,
    pub multi: bool,
    pub selected: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct QuestionOption {
    pub label: String,
    pub description: Option<String>,
}
