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
    /// Remote review threads cached per pull/merge request number,
    /// with the head-sha fence each read used. The CLI listing seeds
    /// the fence (its `headRefOid`); a successful host read replaces it
    /// with the `ForgeReviewData.headSha`. Keyed by PR number: a
    /// GitHub PR and a GitLab MR never share a tab session list, so
    /// numbers cannot collide across kinds in practice.
    pub forge_threads: crate::forge::threads::ThreadStore,
    pub(super) forge_thread_request: Option<(u64, super::forge::threads::ForgeThreadOp)>,
    /// (session,url) bindings already tracked and in-flight track calls:
    /// `forgePanel/track` binds a change request to a session once per
    /// pair; cleared on session switch with the follow stream.
    pub(super) forge_tracked: std::collections::BTreeSet<(String, String)>,
    /// Follow stream warming the forge thread fences for the active
    /// session: `(session_id, request_id)` while it is open, so a
    /// session switch cancels the previous stream instead of leaking it.
    pub(super) forge_follow_request: Option<(String, u64)>,
    /// Whether the follow stream errored for the current session
    /// activation: never reopened until the next session switch.
    pub(super) forge_follow_unavailable: bool,
    /// In-flight stream-cancel ack for the follow watch, when pending.
    pub(super) forge_follow_cancel_request: Option<u64>,
    /// In-flight Host worktree write (`worktrees/createRemote` /
    /// `enterRemote` / `restoreRemote` / `exitRemote`) and what it must
    /// fold or fall back to, when pending. See
    /// `workspace_worktree::WorktreeRemoteOp`.
    pub(super) worktree_remote_request: Option<(u64, super::workspace_worktree::WorktreeRemoteOp)>,
    /// Per-thread reply drafts, keyed by host thread id.
    pub forge_reply_bodies: std::collections::BTreeMap<String, TextEdit>,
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
    /// Read-aloud playback state (one reading, segments, kept plan).
    pub read_aloud: crate::voice::read_aloud::ReadAloudState,
    /// In-flight `readAloud/plan` request id, when one is pending.
    pub(super) read_aloud_plan_request: Option<u64>,
    /// In-flight `readAloud/synthesize` segment stream id, when one is open.
    pub(super) read_aloud_segment_request: Option<u64>,
    /// In-flight `readAloud/cancel` request id, when one is pending.
    pub(super) read_aloud_cancel_request: Option<u64>,
    pub(super) read_aloud_status_request: Option<u64>,
    /// Claude Code mods band snapshot + watch/press state (active session).
    pub band: super::claude_code_mods::BandState,
    /// In-flight stream-cancel ack for the band watch, when one is pending.
    pub(super) band_cancel_request: Option<u64>,
    /// Expanded-reasoning translation cache, limits, and pending requests.
    pub cot: super::cot_translation::CotTranslationState,
    /// DeepSeek chat import limits, staged archive, and worker state.
    pub chat_import: super::actions::chat_import::ChatImportState,
    /// Execution-environment hosts, selection, and deferred apply state.
    pub environment_store: super::environment_selection::EnvironmentStateStore,
    /// IM bots snapshot, readiness cache, and in-flight requests.
    pub im_bots: super::im_bots::ImBotsState,
    /// Single-binary update client state for Settings > Runtime.
    pub update_client: crate::update_client::UpdateClient,
    /// In-flight single-binary update job channel.
    pub(super) binary_update_rx: Option<mpsc::Receiver<crate::update_client::UpdateOutcome>>,
    /// Sessions opened earlier in this process.
    pub saved: Vec<Session>,
    /// Composer buffer.
    pub draft: TextEdit,
    /// Atomic quote spans over the live draft, in UTF-16 coordinates.
    /// Mirrored into `session_state.draft_quotes` by `sync_draft`.
    pub draft_quotes: Vec<crate::model::DraftQuote>,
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
    /// Revealed credentials by `(session id, turn index, secret ordinal)`,
    /// holding the raw value shown. A segment counts as revealed only while
    /// the stored value equals its current raw text, so edited text re-masks.
    /// Session ids keep entries from other sessions inert; they are pruned
    /// when a different session becomes active.
    pub revealed_secrets: BTreeMap<(String, u32, usize), String>,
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
    /// ID of the in-flight cancel request from Stop.
    pub stop_request: Option<u64>,
    /// Frame time when Stop was pressed, for the settle watchdog.
    pub stop_since: f64,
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
    /// Extensions search text shared across the Extensions tabs; on
    /// Discover it is also the market search query.
    pub extensions_query: TextEdit,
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
    /// (index url, trimmed query, category) of the in-flight market search.
    pub(super) market_search_snapshot: Option<MarketSearchSnapshot>,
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
    /// Whether the install dialog was opened for a catalog bundle.
    pub plugin_install_is_bundle: bool,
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
    /// Element-pick mode: the next click references a UI element in the chat.
    pub element_picker: super::element_picker::ElementPickerState,
    /// Selected inspector tab.
    pub inspector_tab: InspectorTab,
    /// Workspace tree for the inspector.
    pub files: Vec<crate::workspace_files::FileEntry>,
    /// Expanded folder relative paths in the inspector tree; empty means
    /// every folder is collapsed. In-memory only.
    pub file_tree_expanded: BTreeSet<String>,
    /// Git environment for the inspector.
    pub environment: crate::workspace_files::Environment,
    /// Loaded preview, when a file is selected.
    pub file_preview: Option<FilePreview>,
    pub file_preview_error: Option<FilePreviewError>,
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
    /// Decode handle for the image preview; the cache holds entries weakly,
    /// so state must keep this alive or the decoder abandons the job.
    pub file_image_handle: Option<rune::Image>,
    /// Whether poll has already reported this image's decode finished.
    pub file_image_ready_seen: bool,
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
    /// Bundle detail open inside Extensions > Installed, when any.
    pub extensions_bundle: Option<BundleDetail>,
    /// Bundle package whose select or install change is in flight.
    pub bundle_busy: Option<String>,
    /// Latest bundle toggle failure, shown on the bundle pages.
    pub bundle_error: Option<String>,
    /// Agent preset roster returned by the SDK host methods.
    pub sdk_presets: Option<Vec<crate::host_state::SdkPreset>>,
    /// Redacted settings namespaces from the Host settings controller.
    pub settings_namespaces: Option<Vec<crate::settings_form::SettingsNamespace>>,
    /// Sidebar session search query.
    pub session_query: TextEdit,
    /// Pins, archive marks, and read positions.
    pub session_state: crate::session_state::SessionState,
    /// Model picker search text; kept across Manage Models so Back preserves it.
    pub model_query: TextEdit,
    /// Integrations search text for the add-provider shell.
    pub integrations_query: TextEdit,
    /// Template selected in Integrations, when its add form is open.
    pub integrations_template: Option<String>,
    /// Add-provider validation or apply failure, shown in the dialog.
    pub integrations_error: Option<String>,
    /// Whether Integrations opened from Settings > Models (Back returns there).
    pub integrations_from_settings: bool,
    /// Provider whose detail page is open inside Settings > Models, when any.
    pub provider_detail: Option<String>,
    /// Patch spec seeding the provider detail edit form, when loaded.
    pub provider_detail_spec: Option<crate::profile_config::ProviderSpec>,
    /// Provider detail or apply failure, shown on the Models page.
    pub provider_error: Option<String>,
    /// Whether provider removal confirmation is armed.
    pub provider_confirm_remove: bool,
    /// Provider form: route id field.
    pub provider_form_provider: TextEdit,
    /// Provider form: display name field.
    pub provider_form_display_name: TextEdit,
    /// Provider form: base URL field.
    pub provider_form_base_url: TextEdit,
    /// Provider form: credential reference field.
    pub provider_form_api_key_env: TextEdit,
    /// Provider form: write-only API key value field (never persisted in the patch).
    pub provider_form_api_key: TextEdit,
    /// Provider form: model ids field (comma or whitespace separated).
    pub provider_form_models: TextEdit,
    /// Provider form: selected wire protocol for a hand-declared route.
    pub provider_form_api: Option<String>,
    pub provider_form_detection: ModelDetectionState,
    /// Why the live Go listing fell back to the catalog list, when it
    /// did; the catalog checklist stays offered beside this warning.
    pub provider_form_live_warning: Option<crate::model_detection::ModelDetectionError>,
    pub provider_form_detection_selection: BTreeSet<String>,
    pub provider_form_detect_filter: TextEdit,
    pub(super) provider_form_detection_rx:
        Option<mpsc::Receiver<Result<Vec<String>, crate::model_detection::ModelDetectionError>>>,
    /// Whether the current detection was the Zen template auto-run, whose
    /// failure reads as the proxy not being enabled or running.
    pub(crate) provider_form_detection_auto_zen: bool,
    pub provider_form_enable_zen_proxy: bool,
    pub(super) provider_pending: Option<ProviderPending>,
    pub(super) provider_pending_spec: Option<crate::profile_config::ProviderSpec>,
    /// Model targeted by the open reasoning submenu, when any.
    pub model_submenu: Option<String>,
    /// Model selected by picker keyboard navigation, when any.
    pub model_selection: Option<String>,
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
    pub(super) fork_after_resume: bool,
    pub(super) fork_parent: Option<String>,
    /// In-flight `sidechat/fork` request id and its source session.
    pub(super) sidechat_fork_request: Option<(u64, String)>,
    /// Authorization dialog state.
    pub connector_auth: Option<ConnectorAuth>,
    /// Next connector-list poll time while the authorization dialog is open.
    pub(super) connector_auth_poll_at: f64,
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
    /// Connector OAuth credential key field (HTTP only; empty means no OAuth).
    pub connector_oauth_key: TextEdit,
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
