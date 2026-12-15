use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::model::Session;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewTab {
    #[default]
    Changes,
    PullRequests,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Session,
    Workspaces,
    Automation,
    Extensions,
    Review,
    Browser,
    Settings,
}

impl View {
    pub fn title(self) -> &'static str {
        match self {
            Self::Session => crate::t!("app.view.session"),
            Self::Workspaces => crate::t!("app.view.workspaces"),
            Self::Automation => crate::t!("app.view.automation"),
            Self::Extensions => crate::t!("app.view.extensions"),
            Self::Review => crate::t!("app.view.review"),
            Self::Browser => crate::t!("app.view.browser"),
            Self::Settings => crate::t!("settings.common.title"),
        }
    }

    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Session => "Session",
            Self::Workspaces => "Workspaces",
            Self::Automation => "Automation tasks",
            Self::Extensions => "Extensions",
            Self::Review => "Review changes",
            Self::Browser => "Browser",
        Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtensionsTab {
    #[default]
    Installed,
    Discover,
    Connectors,
    Skills,
    Bots,
    Profile,
}

impl ExtensionsTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Installed => crate::t!("app.extensions_tab.installed"),
            Self::Discover => crate::t!("app.extensions_tab.discover"),
            Self::Connectors => crate::t!("app.extensions_tab.connectors"),
            Self::Skills => crate::t!("app.extensions_tab.skills"),
            Self::Bots => crate::t!("app.extensions_tab.bots"),
            Self::Profile => crate::t!("app.extensions_tab.profile"),
        }
    }

    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Discover => "Discover",
            Self::Connectors => "Connectors",
            Self::Skills => "Skills",
            Self::Bots => "Bots",
            Self::Profile => "Profile",
        }
    }

    pub fn from_legacy_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "installed" | "plugins" | "plugin" => Some(Self::Installed),
            "discover" | "market" => Some(Self::Discover),
            "connectors" | "connector" | "mcp" => Some(Self::Connectors),
            "skills" | "skill" => Some(Self::Skills),
            "bots" | "bot" | "im" | "im-bots" => Some(Self::Bots),
            "profile" => Some(Self::Profile),
            _ => None,
        }
    }
}

impl View {
    pub fn from_legacy_name(name: &str) -> Option<(Self, Option<ExtensionsTab>)> {
        let key = name.trim().to_ascii_lowercase();
        let tab = ExtensionsTab::from_legacy_name(&key);
        let view = match key.as_str() {
            "session" | "sessions" => Self::Session,
            "workspaces" | "workspace" => Self::Workspaces,
            "automation" => Self::Automation,
            "review" => Self::Review,
            "browser" => Self::Browser,
            "settings" => Self::Settings,
            "extensions" | "extension" => Self::Extensions,
            "plugins" | "plugin" | "discover" | "market" | "skills" | "skill" | "connectors"
            | "connector" | "bots" | "bot" | "profile" => Self::Extensions,
            _ => return None,
        };
        Some((view, if view == Self::Extensions { tab } else { None }))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessionTab {
    #[default]
    Chat,
    Activity,
}

impl SessionTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => crate::t!("app.session_tab.chat"),
            Self::Activity => crate::t!("app.session_tab.activity"),
        }
    }

    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Activity => "Activity",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActivityDrillDown {
    #[default]
    Overview,
    Step {
        turn: u64,
        step: u64,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InspectorTab {
    #[default]
    Files,
    Environment,
    Terminal,
}

impl InspectorTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::Files => crate::t!("app.inspector_tab.files"),
            Self::Environment => crate::t!("app.inspector_tab.environment"),
            Self::Terminal => crate::t!("app.inspector_tab.terminal"),
        }
    }

    pub fn stable_name(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Environment => "Env",
            Self::Terminal => "Term",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Models,
    Account,
    Runtime,
    Shortcuts,
}

impl SettingsTab {
    pub fn label(self) -> &'static str {
        match self {
            Self::General => crate::t!("app.settings_tab.general"),
            Self::Models => crate::t!("app.settings_tab.models"),
            Self::Account => crate::t!("app.settings_tab.account"),
            Self::Runtime => crate::t!("app.settings_tab.runtime"),
            Self::Shortcuts => crate::t!("app.settings_tab.shortcuts"),
        }
    }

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginDetail {
    pub title: String,
    pub description: String,
    pub namespaces: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleDetail {
    pub bundle: crate::host_state::SdkBundle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePreview {
    pub relative: String,
    pub text: String,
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

pub(super) enum HistoryEvent {
    Scanned(Vec<crate::history::SessionSummary>),
    Loaded(Box<Session>),
    Failed(String),
}

pub(super) type PreviewResult = Result<
    (
        crate::workspace_files::Preview,
        Option<std::sync::Arc<[u8]>>,
    ),
    String,
>;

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
    Uploaded {
        result: Result<usize, String>,
    },
    Rendered {
        result: Result<PathBuf, String>,
    },
}

pub(super) struct PanelLoaded {
    pub(super) workspaces: Vec<crate::dsh_state::Workspace>,
    pub(super) automation: Vec<crate::dsh_state::AutomationTask>,
    pub(super) profile: Option<crate::dsh_state::ProfileInventory>,
    pub(super) plugin_versions: BTreeMap<String, String>,
    pub(super) connectors: Vec<crate::connectors::Connector>,
    pub(super) profile_files: Option<crate::connectors::ProfileFiles>,
}

pub(super) enum PanelEvent {
    Loaded(Box<PanelLoaded>),
    PluginFinished {
        action: crate::dsh_state::PluginAction,
        package: String,
        result: Result<String, String>,
    },
    Failed(String),
}

pub(super) enum ProfileEvent {
    Loaded(Result<crate::profile_config::Patch, String>),
    Applied(Result<Option<PathBuf>, String>),
    ConnectorLoaded(Result<EditableConnector, String>),
    ProviderLoaded(ProviderLoad),
    ProviderApplied(Result<ProviderApplyOutcome, String>),
}

pub(super) enum ProviderApplyOutcome {
    Applied,
    AlreadyConnected(String),
}

pub(super) struct ProviderLoad {
    pub provider: String,
    pub result: Result<EditableProvider, String>,
}

pub(super) struct EditableProvider {
    pub spec: crate::profile_config::ProviderSpec,
}

pub(super) enum ProviderJob {
    Add {
        spec: crate::profile_config::ProviderSpec,
        enable_zen_proxy: bool,
        merge: bool,
    },
    Edit {
        original: String,
        spec: crate::profile_config::ProviderSpec,
    },
    Remove {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProviderPending {
    Add,
    Edit,
    Remove,
}

pub(super) struct EditableConnector {
    pub id: String,
    pub spec: crate::profile_config::ConnectorSpec,
}

pub(super) enum ProfileJob {
    Save(String),
    Override {
        id: String,
        package: String,
        enabled: bool,
    },
    Connector(crate::profile_config::ConnectorSpec),
    ConnectorEdit {
        original_server: String,
        spec: crate::profile_config::ConnectorSpec,
    },
    ConnectorRemove {
        server: String,
    },
    ConnectorEnabled {
        server: String,
        enabled: bool,
    },
    Preset {
        id: String,
        plugins: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectorTransport {
    #[default]
    Stdio,
    Http,
}

#[derive(Clone, Debug, Default)]
pub enum RuntimePhase {
    #[default]
    Idle,
    Starting,
    Ready,
    Failed {
        message: String,
    },
}

impl RuntimePhase {
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready)
    }
}

mod types_overlay;

pub use self::types_overlay::*;

#[derive(Clone, Debug)]
pub struct RuntimeConfig {
    pub repo_root: PathBuf,
    pub provider: String,
    pub model: String,
    pub workspace: PathBuf,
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
