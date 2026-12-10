//! App state struct and its default construction.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::mpsc;

use rune::{TextEdit, Waker};

use crate::model::{ColorScheme, Session};
use crate::runtime::Bridge;

use super::types::*;

/// App state. Feature-owned data lives in named fields; the view reads it without I/O.
pub struct App {
    /// Active transcript.
    pub session: Session,
    pub(super) action_card_request: Option<(u64, String, String)>,
    pub(super) card_describe_requests: std::collections::BTreeMap<u64, String>,
    /// Width of the inspector dock in points.
    pub inspector_width: f32,
    /// Set once the user confirms quitting with active work.
    pub allow_quit: bool,
    pub(super) draft_owner: String,
    pub(super) draft_seen: String,
    /// Selected review surface.
    pub review_tab: ReviewTab,
    /// Pull requests loaded from `gh`.
    pub pull_requests: Option<Vec<crate::review::PullRequest>>,
    /// Whether pull requests are loading.
    pub prs_busy: bool,
    /// Pull-request load failure.
    pub prs_error: Option<String>,
    pub(super) prs_rx: Option<mpsc::Receiver<Result<Vec<crate::review::PullRequest>, String>>>,
    /// Typed GitHub readiness from the last `gh auth status` probe.
    pub forge_readiness: Option<crate::review::ForgeReadiness>,
    /// In-flight readiness probe result channel.
    pub(super) forge_rx: Option<mpsc::Receiver<crate::review::ForgeReadiness>>,
    /// Pull request number whose diff is open.
    pub pr_diff_number: Option<u64>,
    /// Unified diff text.
    pub pr_diff: Option<String>,
    /// Diff-load error.
    pub pr_diff_error: Option<String>,
    pub(super) pr_diff_rx: Option<mpsc::Receiver<Result<String, String>>>,
    /// Comment draft for a PR review.
    pub pr_review_body: TextEdit,
    /// Whether a PR review submission is running.
    pub pr_review_busy: bool,
    pub(super) pr_review_rx: Option<mpsc::Receiver<Result<(), String>>>,
    /// Inline review body.
    pub pr_inline_body: TextEdit,
    /// Inline review file path.
    pub pr_inline_path: TextEdit,
    /// Inline review line number.
    pub pr_inline_line: TextEdit,
    /// Whether an inline comment is submitting.
    pub pr_inline_busy: bool,
    pub(super) pr_inline_rx: Option<mpsc::Receiver<Result<(), String>>>,
    /// Session requested by a `dsh://session/...` launch link.
    pub(super) pending_session: Option<String>,
    /// Local and registry DSH versions from the last update check.
    pub update_check: Option<(String, String)>,
    /// Whether an update check is running.
    pub update_busy: bool,
    /// Update-check failure.
    pub update_error: Option<String>,
    pub(super) update_rx: Option<mpsc::Receiver<Result<(String, String), String>>>,
    /// Whether the current runtime failure already wrote a fatal report.
    pub(super) failure_report_written: bool,
    /// Microphone capture state for the composer control.
    pub voice: crate::voice::VoiceState,
    /// Single-binary update client state for Settings > Runtime.
    pub update_client: crate::update_client::UpdateClient,
    /// In-flight single-binary update job channel.
    pub(super) binary_update_rx: Option<mpsc::Receiver<crate::update_client::UpdateOutcome>>,
    /// Sessions opened earlier in this process.
    pub saved: Vec<Session>,
    /// Composer buffer.
    pub draft: TextEdit,
    /// Appearance preference.
    pub scheme: ColorScheme,
    /// Whether the sidebar is expanded.
    pub sidebar_open: bool,
    /// Whether the window currently holds keyboard focus.
    pub window_focused: bool,
    /// Focused element key captured when the current overlay opened, handed back on close.
    pub(super) focus_return_key: Option<String>,
    /// Whether an overlay was open at the previous poll (focus capture edge).
    pub(super) overlay_open_prev: bool,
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
    /// Sessions a remote host reported as writer-held; prompting, rename,
    /// and queue actions are disabled for these while reading still works.
    pub held_sessions: Vec<String>,
    /// Stored remote connection profiles and the active selection.
    pub remote_doc: crate::remote_profile::ProfileDocument,
    /// Profile store load error at startup, when any (shown in Runtime).
    pub remote_doc_error: Option<String>,
    /// Remote host origin attached this launch, when remote.
    pub remote_origin: Option<String>,
    /// Active stored profile id this launch, when remote.
    pub remote_profile_id: Option<String>,
    /// Human-readable remote connection status for Settings > Runtime.
    pub remote_status: Option<String>,
    /// Whether DSH_RUNE_REMOTE_URL overrides the stored profile this launch.
    pub remote_env_override: bool,
    /// Host URL draft for pairing (full printed dsh web URL with token).
    pub remote_url_draft: TextEdit,
    /// Background pairing exchange result channel.
    pub(super) remote_exchange_rx: Option<std::sync::mpsc::Receiver<super::remote::RemoteExchange>>,
    /// A remote session list is owed once the runtime is ready.
    pub(super) remote_list_pending: bool,
    /// In-flight remote session/list request id.
    pub(super) session_list_request: Option<u64>,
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
    pub(super) pending_prompt: Option<String>,
    /// Whether the active transcript came from disk and needs `session/resume`.
    pub needs_resume: bool,
    /// Persisted sessions shown in the sidebar.
    pub history: Vec<crate::history::SessionSummary>,
    pub(super) history_tx: Option<mpsc::Sender<HistoryEvent>>,
    pub(super) history_rx: Option<mpsc::Receiver<HistoryEvent>>,
    /// Main surface.
    pub view: View,
    pub extensions_tab: ExtensionsTab,
    /// Plugin configuration detail open inside Extensions > Installed, when any.
    pub extensions_detail: Option<PluginDetail>,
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
    pub(super) market_indexes_request: Option<u64>,
    pub(super) market_search_request: Option<u64>,
    pub(super) market_set_request: Option<u64>,
    pub(super) market_detail_request: Option<u64>,
    pub(super) market_detail_name: Option<String>,
    /// Credential statuses by reference.
    pub credential_info: Option<BTreeMap<String, crate::host_state::CredentialStatus>>,
    /// Credential value draft.
    pub credential_value: TextEdit,
    /// Latest prompt edit draft.
    pub prompt_edit: TextEdit,
    pub(super) credential_target: Option<String>,
    pub(super) credential_describe_request: Option<u64>,
    pub(super) credential_write_request: Option<u64>,
    pub(super) fork_boundary: Option<u64>,
    pub(super) fork_prompt: Option<String>,
    pub(super) updates_rx: Option<mpsc::Receiver<BTreeMap<String, String>>>,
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
    /// Enabled-after-install choice from the install dialog.
    pub plugin_enabled_choice: bool,
    /// Removal confirmation armed in the install dialog.
    pub plugin_confirm_remove: bool,
    /// Retained plugin-change failure detail shown in the dialog.
    pub plugin_failure: Option<String>,
    /// Inspection, progress, and build-approval state for the install dialog.
    pub plugin_install_ui: super::plugin_change::PluginInstallUi,
    pub(super) panel_tx: Option<mpsc::Sender<PanelEvent>>,
    pub(super) panel_rx: Option<mpsc::Receiver<PanelEvent>>,
    /// Working directory to apply before the next prompt.
    pub(super) pending_cwd: Option<String>,
    /// ID of the in-flight working-directory request.
    pub cwd_request: Option<u64>,
    /// Selected session body tab.
    pub session_tab: SessionTab,
    /// Selected step inside the Activity tab. Mutate only through the activity transition.
    pub activity_drill_down: ActivityDrillDown,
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
    /// Filter text for the Activity drill-down event list.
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
    pub(super) workspace_rename_target: Option<String>,
    /// Feedback note draft.
    pub feedback_note: TextEdit,
    /// Selected feedback category.
    pub feedback_category: Option<String>,
    /// Attachments staged for the next prompt, in staging order.
    pub attachments: Vec<StagedAttachment>,
    /// Attach-image path draft.
    pub attachment_path: TextEdit,
    /// Attach-image validation error.
    pub attachment_error: Option<String>,
    /// Attach-file path draft.
    pub attach_file_path: TextEdit,
    /// Attach-file validation error.
    pub attach_file_error: Option<String>,
    pub(super) file_upload_request: Option<u64>,
    pub(super) pending_file_name: Option<String>,
    /// File uploads queued behind the in-flight upload, as (name, base64 data).
    pub(super) file_upload_queue: std::collections::VecDeque<(String, String)>,
    pub(super) pending_attachments: Vec<StagedAttachment>,
    /// Identity of the displayed queued prompt.
    pub(crate) queued_id: Option<String>,
    /// Queued-prompt editor draft.
    pub queued_edit: TextEdit,
    pub(super) queued_edit_item: Option<String>,
    pub(super) queued_request: Option<u64>,
    pub(super) retry_request: Option<u64>,
    pub(crate) feedback_target: Option<(String, String)>,
    pub(super) rename_target: Option<String>,
    pub(super) rename_request: Option<u64>,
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
    /// Shortcut command currently capturing its next key press, if any.
    pub recording_shortcut: Option<String>,
    /// Last shortcut assignment rejection, shown on the Shortcuts page.
    pub shortcut_error: Option<String>,
    /// Settings namespace to select once the next describe result lands.
    pub(super) settings_pending_ns: Option<String>,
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
    /// Field keys with a staged reset to the composition base.
    pub settings_resets: BTreeSet<String>,
    /// Settings load or save error.
    pub settings_error: Option<String>,
    /// Whether a settings write is in flight.
    pub settings_busy: bool,
    /// First click on the danger preset armed its confirmation step.
    pub permission_confirm_danger: bool,
    /// Schedule catalog load error.
    pub schedule_error: Option<String>,
    /// Refusal detail shown inside the open hunk confirmation dialog.
    pub hunk_error: Option<String>,
    /// Whether a schedule action is in flight.
    pub schedule_busy: bool,
    /// Task title field for the schedule-create dialog.
    pub schedule_title: TextEdit,
    /// Instruction delivered when the created task becomes due.
    pub schedule_prompt: TextEdit,
    /// Kind-specific timing value text in the schedule-create dialog.
    pub schedule_timing_value: TextEdit,
    /// IANA zone text for clock-based timing kinds.
    pub schedule_zone: TextEdit,
    /// Comma-separated ISO weekday text for weekly timing.
    pub schedule_weekdays: TextEdit,
    /// Existing-session id text for a session schedule target.
    pub schedule_session: TextEdit,
    /// Selected timing kind in the schedule-create dialog.
    pub schedule_create_kind: String,
    /// Selected target kind in the schedule-create dialog.
    pub schedule_create_target: String,
    /// Dialog validation or Host refusal for the pending creation.
    pub schedule_create_error: Option<String>,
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
    /// Official connector catalog entries, once loaded.
    pub official_connectors: Option<Vec<crate::host_state::OfficialConnector>>,
    /// Catalog details cached per plugin-recommendation card id.
    pub card_details: std::collections::BTreeMap<String, crate::host_state::RecommendationDetails>,
    /// Slot chosen on a personalized-page card, keyed by card id.
    pub page_card_slots: std::collections::BTreeMap<String, String>,
    /// Shared custom-placement text for the personalized-page card being composed.
    pub page_custom_location: TextEdit,
    /// Host skill inventory.
    pub skills: Option<Vec<crate::host_state::SkillInfo>>,
    /// Skills tab search query.
    pub skill_query: TextEdit,
    /// Loaded detail for the skill open in the Skills detail view.
    pub skill_detail: Option<crate::host_state::SkillDetail>,
    /// Name of the skill open in the detail view; None shows the inventory.
    pub skill_detail_name: Option<String>,
    /// Detail load error shown in the detail view.
    pub skill_detail_error: Option<String>,
    pub(super) plugins_request: Option<u64>,
    pub(super) connectors_request: Option<u64>,
    pub(super) official_catalog_request: Option<u64>,
    pub(super) bundles_request: Option<u64>,
    pub(super) presets_request: Option<u64>,
    pub(super) preset_select_request: Option<u64>,
    pub(super) preset_default_request: Option<u64>,
    pub(super) preset_read_request: Option<u64>,
    pub(super) preset_composition_request: Option<u64>,
    pub(super) session_status_request: Option<u64>,
    /// In-flight context-pressure read and the session it was issued for.
    pub(super) context_pressure_request: Option<(u64, String)>,
    /// Latest Host-recorded completed turn per session, from session-status reads.
    pub(super) host_completed_turns: BTreeMap<String, u64>,
    /// Preset selected in the Extensions Profile composition editor.
    pub preset_editor_id: Option<String>,
    /// Declaration document for the editor's selected preset.
    pub preset_document: Option<crate::host_state::SdkPresetDocument>,
    /// Composition rows for the editor's selected preset.
    pub preset_composition: Option<Vec<crate::host_state::SdkPresetComposition>>,
    /// Edited plugins YAML draft for the selected preset.
    pub preset_draft: TextEdit,
    /// Editor validation error, shown before any profile write.
    pub preset_editor_error: Option<String>,
    /// Preset staged for the next prompt on a blank session.
    pub staged_preset: Option<String>,
    pub(super) bundle_toggle_request: Option<u64>,
    pub(super) plugin_toggle_request: Option<u64>,
    pub(super) plugin_install_request: Option<u64>,
    pub(super) plugin_remove_request: Option<u64>,
    pub(super) connector_restart_request: Option<u64>,
    pub(super) connector_auth_request: Option<u64>,
    pub(super) connector_auth_cancel_request: Option<u64>,
    pub(super) connector_signout_request: Option<u64>,
    pub(super) settings_describe_request: Option<u64>,
    pub(super) settings_save_request: Option<u64>,
    pub(super) schedule_catalog_request: Option<u64>,
    /// A schedule change landed while a catalog request was in flight; refetch when it lands.
    pub(super) schedule_refresh_pending: bool,
    /// Background-job roster, kill, and observation state.
    pub jobs: super::jobs::JobsState,
    /// Product-analytics collection gate for this runtime startup.
    pub(super) analytics: super::analytics::AnalyticsGate,
    /// In-flight productAnalytics/enabled request id.
    pub(super) analytics_enabled_request: Option<u64>,
    /// A busy-Enter steer is armed for the prompt now being dispatched.
    pub(super) busy_enter_steer_pending: bool,
    pub(super) schedule_action_request: Option<u64>,
    pub(crate) schedule_create_request: Option<u64>,
    pub(super) account_state_request: Option<u64>,
    pub(super) account_profile_request: Option<u64>,
    pub(super) account_balance_request: Option<u64>,
    pub(super) account_signout_request: Option<u64>,
    pub(super) account_signin_request: Option<u64>,
    pub(super) account_cancel_request: Option<u64>,
    pub(super) account_notifications_request: Option<u64>,
    pub(super) commands_request: Option<u64>,
    pub(super) commands_session: Option<String>,
    pub(super) feedback_list_request: Option<u64>,
    pub(super) feedback_action_request: Option<u64>,
    pub(crate) skills_request: Option<u64>,
    pub(crate) skill_detail_request: Option<u64>,
    pub(super) fork_request: Option<u64>,
    pub(super) fork_child: Option<String>,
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
    /// Entry id of the connector being edited in the form, when editing.
    pub connector_edit_id: Option<String>,
    /// Server whose removal is awaiting confirmation, when armed.
    pub connector_confirm_remove: Option<String>,
    pub(super) profile_tx: Option<mpsc::Sender<ProfileEvent>>,
    pub(super) profile_rx: Option<mpsc::Receiver<ProfileEvent>>,
    pub(super) inspector_tx: Option<mpsc::Sender<InspectorEvent>>,
    pub(super) inspector_rx: Option<mpsc::Receiver<InspectorEvent>>,
}

impl Default for App {
    fn default() -> Self {
        let config = RuntimeConfig::default();
        let session = Session {
            workspace: config.workspace.display().to_string(),
            ..Session::default()
        };
        let session_state = crate::session_state::SessionState::load();
        let inspector_width = session_state.inspector_width;
        Self {
            session,
            inspector_width,
            allow_quit: false,
            draft_owner: String::new(),
            draft_seen: String::new(),
            action_card_request: None,
            card_describe_requests: std::collections::BTreeMap::new(),
            review_tab: ReviewTab::Changes,
            pull_requests: None,
            prs_busy: false,
            prs_error: None,
            prs_rx: None,
            forge_readiness: None,
            forge_rx: None,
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
            failure_report_written: false,
            voice: crate::voice::VoiceState::default(),
            update_client: crate::update_client::UpdateClient::default(),
            binary_update_rx: None,
            saved: Vec::new(),
            draft: TextEdit::new(""),
            scheme: ColorScheme::Auto,
            sidebar_open: true,
            window_focused: true,
            focus_return_key: None,
            overlay_open_prev: false,
            phase: RuntimePhase::Idle,
            bridge: None,
            config,
            overlay: Overlay::None,
            approval_queue: Vec::new(),
            held_sessions: Vec::new(),
            remote_doc: crate::remote_profile::load_local().0,
            remote_doc_error: crate::remote_profile::load_local().1,
            remote_origin: None,
            remote_profile_id: None,
            remote_status: None,
            remote_env_override: false,
            remote_url_draft: TextEdit::new(""),
            remote_exchange_rx: None,
            remote_list_pending: false,
            session_list_request: None,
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
            extensions_tab: ExtensionsTab::Installed,
            extensions_detail: None,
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
            plugin_enabled_choice: true,
            plugin_confirm_remove: false,
            plugin_failure: None,
            plugin_install_ui: super::plugin_change::PluginInstallUi::default(),
            panel_tx: None,
            panel_rx: None,
            pending_cwd: None,
            cwd_request: None,
            session_tab: SessionTab::Chat,
            activity_drill_down: ActivityDrillDown::Overview,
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
            attachments: Vec::new(),
            attachment_path: TextEdit::new(""),
            attachment_error: None,
            attach_file_path: TextEdit::new(""),
            attach_file_error: None,
            file_upload_request: None,
            pending_file_name: None,
            file_upload_queue: std::collections::VecDeque::new(),
            pending_attachments: Vec::new(),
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
            recording_shortcut: None,
            shortcut_error: None,
            settings_pending_ns: None,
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
            settings_resets: BTreeSet::new(),
            settings_error: None,
            settings_busy: false,
            permission_confirm_danger: false,
            schedule_error: None,
            hunk_error: None,
            schedule_busy: false,
            schedule_title: TextEdit::new(""),
            schedule_prompt: TextEdit::new(""),
            schedule_timing_value: TextEdit::new("09:00"),
            schedule_zone: TextEdit::new("UTC"),
            schedule_weekdays: TextEdit::new("1,2,3,4,5"),
            schedule_session: TextEdit::new(""),
            schedule_create_kind: "daily".to_string(),
            schedule_create_target: "new_once".to_string(),
            schedule_create_error: None,
            account_state: None,
            account_profile: None,
            account_balance: None,
            account_error: None,
            account_busy: false,
            account_notifications: Vec::new(),
            commands: Vec::new(),
            feedback: BTreeMap::new(),
            official_connectors: None,
            card_details: std::collections::BTreeMap::new(),
            page_card_slots: std::collections::BTreeMap::new(),
            page_custom_location: TextEdit::new(""),
            skills: None,
            skill_query: TextEdit::new(""),
            skill_detail: None,
            skill_detail_name: None,
            skill_detail_error: None,
            plugins_request: None,
            connectors_request: None,
            official_catalog_request: None,
            bundles_request: None,
            presets_request: None,
            preset_select_request: None,
            preset_default_request: None,
            preset_read_request: None,
            preset_composition_request: None,
            session_status_request: None,
            context_pressure_request: None,
            host_completed_turns: BTreeMap::new(),
            preset_editor_id: None,
            preset_document: None,
            preset_composition: None,
            preset_draft: TextEdit::new(""),
            preset_editor_error: None,
            staged_preset: None,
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
            schedule_refresh_pending: false,
            jobs: super::jobs::JobsState::default(),
            analytics: super::analytics::AnalyticsGate::default(),
            analytics_enabled_request: None,
            busy_enter_steer_pending: false,
            schedule_action_request: None,
            schedule_create_request: None,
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
            skill_detail_request: None,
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
            connector_edit_id: None,
            connector_confirm_remove: None,
            profile_tx: None,
            profile_rx: None,
            inspector_tx: None,
            inspector_rx: None,
        }
    }
}
