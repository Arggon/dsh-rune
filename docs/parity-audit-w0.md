# Parity audit W0 evidence

Audit of all 120 data rows in [parity.md](parity.md) against source, tests, and
scene names in `src/entry.rs`. A row changed only where a named sub-feature is
provably absent or present. Symbol names are cited instead of line numbers
because the W1 file splits move code between modules.

Counts before the audit: 73 Yes / 33 Partial / 14 No.
Counts after the audit: 71 Yes / 34 Partial / 15 No.

## Changed rows

| Row | Old | New | Evidence |
| --- | --- | --- | --- |
| 3 Multiple session tabs | Yes | Partial | `ui/session_tabs.rs` renders only the Chat, Trajectory, and Statistics body tabs (`SessionTab`). `App` holds one active `session` plus a retained `saved` list; `open_saved` swaps the active session. Several sessions stay open in the process, but there is no session tab bar. |
| 56 Terminal colors, copy/paste, scrollback | Yes | Partial | `terminal.rs` `Screen` holds plain `lines: Vec<String>` with no per-cell color fields, and `snapshot` builds plain strings. The inspector `terminal_line` renders each line in one color except the cursor cell. Copy (visible screen), Paste (clipboard into the PTY), and Older/Newer/Live scrollback (`set_scrollback`, retained scrollback rows) are present, and tests `parser_snapshot_strips_escape_codes_and_tracks_cursor` and `pty_runs_shell_command` cover the parser and PTY. Colors are the missing third, so the row is Partial. |
| 100 Hunk apply and revert | Partial | No | The Changes tab in `ui/review.rs` offers Back, Ask for a review, file selection, and pull-request actions only. Its diff pane renders hunks with no apply or revert control, and no apply/revert handler exists in the app layer. |

## Rows verified unchanged

These rows already matched the code while the README Limits section said
otherwise, so the README side was corrected instead.

| Row | Status | Evidence |
| --- | --- | --- |
| 27 Attachments, images, and file upload | Partial | Scenes `attach-image`, `attachment`, `attachment-file`, and `attach-file` in `entry.rs`; image staging and Host file upload in the app layer. Partial because attach is by path and drag and drop is absent (row 50). |
| 48 File editing and saving | Yes | Scene `file-editor`; inspector Edit opens the editor and saving writes UTF-8 text atomically after a workspace path check (`write_file` in `workspace_files.rs`). |
| 62 Browser tabs | Yes | `ui/browser.rs` renders a tab bar over `BrowserHost` tabs with select, close, and new-tab actions. |
| 97 Schedule edit, pause, and delete | Yes | `schedule/edit` and `schedule/run` in `runtime/client.rs`; Pause/Resume, Run now, and Delete controls in `ui/automation.rs`. |
| 110 Embedded Platform browser | Yes | `ui/browser.rs` embeds the Chromium engine surface; usage and top-up links open in the pane. |
| 114 Multi-window support | Yes | `open_session_window` spawns the current executable with `--session <id>`, and the tray New window action spawns a new process. Each process owns one runtime and one window. |

## Unresolved rows

Left unchanged because the Web or Desktop meaning of the row is ambiguous from
code alone. Each needs a product decision before its status can move.

| Row | Current | Ambiguity |
| --- | --- | --- |
| 51 File actions and save original | No | The inspector header already offers Open, Save a copy (an `fs::copy` of the original through the native save dialog), and Edit. Whether Web save original means that copy, a file context menu, or an editor backup is not settled. |
| 59 Floating session panel | Yes | No floating-panel type exists. The separate-process session window behind row 114 may be the intended equivalent, or Web may mean a detachable in-window panel. |
| 66 Plugin settings forms | Yes | Scalar, enum, boolean, number, nested dict, and JSON-text array/object fields exist (`settings_form.rs`). Structured array/dict editors and per-field reset do not, and the row does not name them. |
| 72 Permission defaults | Yes | The Permissions page shows current permission, sandbox, and plan state and prefills `/permission` in the composer. Whether that command sets a durable default is a Host behavior question. |
| 115 Product analytics | No | Row 89 (preference) is Yes: the SDK patch mounts the telemetry exporter and the client analytics service, and Config shows the live switch. Whether Rune-originated analytics events exist beyond Host-side reporting is not settled by the patch alone. |

## Locked decisions (owner decisions, do not relitigate)

- Secondary model-selector entry points stay: Settings > Models ("Change model...") and the Providers panel apply-route flow remain available for changing the route outside a session.
- The composer chip is the only session-chrome model selector. This is accepted as the design; secondary selectors are not session chrome and their existence is not a parity defect.
- Ctrl+K stays mapped to the attach chooser. It is not remapped to the deleted Actions dialog.

## Phase B evidence: rows 116 and 119 remain Partial

Measured with the ignored live-fixture suite in `runtime/remote/fixture_tests.rs` against local `dsh web` hosts (started from the main checkout's built tree; see the addendum in `spikes/remote.md` for why, and for the worktree rerun), plus the unit suites beside each remote module.
Counts are unchanged by this phase: 75 Yes / 33 Partial / 12 No.

| Row | Status | Evidence |
| --- | --- | --- |
| 116 Remote connection and access | Partial | Gateway backend behind the `Backend` seam (`runtime/remote/`): `/connect` exchange storing one whole cookie pair, unary envelopes, mux streams, `$events` answers. Profiles store at `<home>/rune/remote-profiles.json` (0600 file, 0700 dir on save, loose file refused on load, cookie redacted from Debug and diagnostics), env precedence `DSH_RUNE_REMOTE_URL`/`DSH_RUNE_REMOTE_TOKEN` over the stored active profile over local stdio, loopback-only plaintext refusal in `remote_profile::validate_origin`, and Settings > Runtime connection UI (`settings-runtime` scene, `docs/runtime.png`). Live: exchange, Ready, session/list, resume snapshot, and prompt roundtrip passed. Partial because these methods have no gateway remote and answer typed-unsupported: `session/working-directory/set`, `presets/set-default`, `presets/composition`, `connectors/authorize`, `connectors/cancel-authorization`, `connectors/sign-out`, and cwd-form `skills/list`; private-CA hosts are unsupported (webpki roots only) and pairing dies on host restart (manual re-pair). |
| 119 Session lock and multi-client coordination | Partial | One host owns sessions for many clients: two gateway clients against one host exchanged live fan-out (client B received 17 session events after client A prompted). A second host process on the same home read the held session fine (passive follow) and received `session/writer-held` with `{sessionId}` details when it prompted; Rune maps that onto a held state that disables prompt/retry/rename/queue and labels the sidebar row, while reading continues. First-answer-wins answering is implemented (`$events/result`, `Event::ApprovalCancelled` silent dismissal for the loser) from the gateway stream protocol. Partial because the both-orders contention run and replacement-generation replay were not live-proven: they need a credentialed fixture raising real approval waterfalls. |
## Phase C appendix (2026-12-09)

Row 47 decision: a rendered preview is full-fidelity rendering in the embedded
Browser view. Direct files (PDF, HTML, images) open as `file://` tabs rooted
at the workspace (`render_source` refuses paths outside it); Office documents
convert to PDF on a worker thread (`converted_pdf`) and open from their temp
directory root. The inspector keeps its extracted-text preview as the fallback,
and images also render inline through the image cache. Row 47 therefore closes
to Yes under that definition; an inline rendered document pane inside the
inspector remains the named gap if a stricter reading is required later.

## Phase C PART 1 evidence: slices C1-C6

These six slices were already committed when this dispatch started
(`2911697985`.. `e5d81a874d`, on top of the Phase B end `932ee17db1` at
75 Yes / 33 Partial / 12 No); the working tree was clean. This dispatch
verified every slice against source, tests, and scenes, fixed two missing
spec clauses in `5c84d63901`, and recorded the two remainders below.
Counts right after C6: 81 Yes / 28 Partial / 11 No. Later commits on this
branch moved the ledger to 86 Yes / 25 Partial / 9 No; those are outside
PART 1.

| Row | Status | Evidence |
| --- | --- | --- |
| 56 Terminal colors | Yes | `terminal.rs` `Screen` keeps `lines: Vec<String>` for copy compatibility and adds per-row color runs (fg/bg, bold/dim/italic/underline/inverse, 256-color and RGB) built from vt100 cells; `ui/inspector/terminal.rs` renders the runs. Test `parser_snapshot_retains_cell_colors_and_attrs` covers red/bold, 256-color, and RGB. `docs/terminal.png` re-snapped. |
| 24 Workflow-run nodes | Yes | `Item::WorkflowRun` with phases/members; `model/workflow.rs` folds `tool-workflow/run-start\|agent-start\|agent-end\|run-end` keyed by `runId`; `mark_workflows_interrupted` settles open runs on an abandoned turn. Tests `workflow_events_fold_into_one_run_card` and `interrupted_turn_marks_open_workflow_interrupted`. `ui/workflow_card.rs` groups members by phase; member rows with a `childId` open that session through `App::open_session_window` (added in `5c84d63901`). No collapse toggle: members render expanded. Scene `workflow-run`, `docs/workflow-run.png`. |
| 19 Goal bar / 18 Plan cards | Yes | `ui/shell.rs` `goal_bar` beside the todo bar: phase label, inline edit prefilled in the composer, pause/resume/clear through the one `run_slash_command` helper reusing the send/busy/queue path. `GoalRecord` gained `revision`/`blocked_reason`, parsed tolerantly. Composer Plan chip dispatches `/plan off`. Submitted-plan tail card from the `exit_plan_mode` tool arguments (title = first `#` heading) and a `PlanPreview` overlay dialog. Scenes `goal-bar`, `plan-card`, `plan-preview` with PNGs. |
| 23 Team board | Yes | `TaskRecord` gained `description`/`ready`/`owner_name` (tolerant parse in `push_task`, ready recomputed from blockers); inspector ordering in_progress, then ready pending, then blocked pending, then completed reversed, with progress phrase and expandable owner/description. |
| 21 Background jobs | Partial | Remainder: `JobRecord` gained `status`/`exit_code` (registered as running, settled from the payload) and the inspector shows status label, duration, and detail rows with fold/expand. Kill and live output are not implemented: they need SDK `jobs/*` methods, which C4 explicitly did not add. |
| 15 Tool cards | Partial | Remainder: PTC nested tree. `ui/tool_card.rs` was extracted from `ui/timeline.rs` with Web-mirroring variants (bash/read/write/edit/search/code/other), argument diffs, Copy result and Open path actions, and classification/diff/path unit tests; scene `tool-diff`. Not done: `tool/ptc-dispatch-start` / `tool/ptc-dispatch` events are not folded into nested sub-call rows under the parent card, and tool duration is not shown because `Item::Tool` carries no timestamps. |
| 25 Deliverables | Yes | Per-turn attribution (`Turn.changed_files` from the tool/result meta paths at the fold site, `Turn.presented_files` from `deliverables/presented` and present-tool results) folds in `model/deliverables.rs`; `ui/deliverables.rs` renders the turn-tail card, fold-4, rows open Review at the file. Rows now show per-turn `+n -m` counts (added in `5c84d63901`). Deviation: counts come from the turn's own tool arguments via `tool_card::diff_lines`, not `review::hunk_lines`, because `ReviewFile` aggregates hunks session-wide with no turn index, so hunk counts would misattribute files edited in several turns. Scene `deliverables`, `docs/deliverables.png`. |

Verification measured at this dispatch's end: `cargo test` 280 passed /
6 ignored, `cargo clippy --all-targets -- -D warnings` clean,
`check_line_cap.py` passes (max `host_state.rs` 796/800),
`check_parity.py` passes, `git diff --check` clean, and the
`workflow-run` and `deliverables` scenes re-rendered headlessly
(`--scene ... --snap ... --size 1280x820 --scale 2 --theme dark --settle`).

## Phase C PART 2 evidence: slices C7-C18 (2026-12-09)

Step 0 of this dispatch found a clean tree at `a1db7a5787` (86 Yes / 25
Partial / 9 No, cargo test 280 passed / 6 ignored). Every post-`932ee17db1`
commit mapped to one slice: `2911697985` C1, `eed4f10e00` C2, `5421def265`
C3, `d0e0288f9a` C4, `55f78240bf` C5, `e5d81a874d` C6, `213b526c23` C7,
`f483bba771` C8, `47e11da1f0` C9, `1588d6fdfc`+`6dea91fc96` C10, `3fafc42312`
C11, `e77e40397d` C12, `b29c8e7ce6` C13, `5c84d63901` C2/C6 gap fixes,
`a1db7a5787` Part 1 audit. C7-C13 were verified against the spec; gaps were
fixed in follow-up commits without rewriting history.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| C7 #32 compaction | Verified as landed; stays Partial | `model/compaction.rs` folds start/summary/end with summary text, `shadowedSeqs` count, and `shadowedTokenCount`; failed end marks the card; Compact chip dispatches `/compact`; tests cover both paths; scene `compaction`. Remainder named in parity row notes: context occupancy meter needs a Host projection. |
| C8 #26 @references | Gap fixed in `bf714a9fc0`; now Yes | Bare-@ recent-first list, preview secondary action, and user-bubble reference buttons verified. The framework `TextEdit` pill marks exist (`insert_pill`/`replace_with_pill`), so completion now inserts a pill chip instead of plain text (unit test on `pills()`); duplicate `references` scene renamed to `reference-completion`. Headless scene drafts are cleared by the first poll's per-session draft restore, so the pill is unit-verified rather than visible in the PNG; the bubble buttons are visible. |
| C9 #8 unread | Gap fixed in `ee9cee9e35`; stays Partial | `manual_unread` (serde-additive), session-menu item, and `row_dot` priority failed > running > unread verified; the required `sidebar-unread` scene was missing and is now added with its PNG. Remainder: Host-shared read records. |
| C10 #51/#49 | Gaps fixed in `52b46ec0db`; Yes | The `1588d6fdfc` reclassify preceded closure. Upload overwrote silently: `workspace_files::confirm_overwrite` (zenity question, `upload_conflicts` pure list plus tests) now gates `start_workspace_upload`. Tree row gained Copy image for image files (framework clipboard image API verified) alongside Open, Save original (native save dialog, `fs::copy` of original bytes), and Copy path through the validated `join_inside` helper (escape tests added). |
| C11 #47 documents | Verified; Yes under the recorded definition | Direct PDF/HTML/image files open as `file://` Browser tabs rooted at the workspace (`render_source` refuses escapes, tested); Office converts to PDF on a worker (`converted_pdf`) and opens from its temp root via `BrowserHost::open_tab_with_roots`; extracted text stays as fallback. The equivalence definition is recorded in parity.md row notes. |
| C12 #27 attachments | Gap fixed in `258c8353f7`; Yes | `Vec<StagedAttachment>` multi-attach, zenity picker, and per-file 10 MiB plus image-type validation with inline errors verified. Binary paste was missing although the framework clipboard image API exists (`ClipboardContent::image`, `El::on_input_paste`): the composer now stages pasted images and files and declines plain text (both paths unit-tested). |
| C13 #50 file drops | Verified as landed; Yes | `El::on_drop_files` on the composer feeds the C12 staging pipeline and on the inspector tree copies into the workspace root; the pure drop classification (`classify_dropped_paths`) and staging tests cover images, files, and folders. |
| C14 #36/#37 notifications and sounds | Done in `bdd7e5dd26`; Yes | Pure `notify::notification_for(event, focus)` decides turn complete/error, approval, user question, plan review, and job settled (action-required events notify at any focus; informational ones only while unfocused), with unit tests per class. Sound is decoupled from the notifications toggle and plays through the canberra -> paplay -> none chain (`sound_plan` tested); General gained a Play test sound button. Transport uses the framework `rune-notify` crate at the pinned rev (registered identity, `notify-send` fallback when no server accepts); window focus comes from the root `on_window_focus` handler. All three rows wired in the bridge (turn end, approval, question, `exit_plan_mode` call, `job/settled`). |
| C15 #40/#57 fonts | Done in `020978ec0a` (+`1b36afb70a` test hygiene); #57 Yes, #40 stays Partial | Additive per-role size and family fields in `SessionState` clamp to the Web ui-theme ranges (text 10-22, code 10-16, terminal 10-20; tested). Styles thread through `Theme` from `App::theme()` and reach provisional text, plan preview, user bubbles, tool cards, and `terminal_line` (hardcoded 10.5 removed). Defaults keep the Rune baselines for code (13) and terminal (10.5); family application is best-effort because framework `Family::Named` holds a static name, so only catalog choices resolve by name and anything else falls back to the role default. Row 40 stays Partial as recorded in parity row notes (Web/Desktop are Partial too; custom palette and density beyond fonts remain). |
| C16 #59/#41 inspector presentation | Done in `b8adeba39b`; Yes | Pure `inspector_presentation(width, open)` (dock at >=1100px when open, overlay below, hidden when closed; table-tested) drives the shell: docked with resize handle, or a pinned scrim overlay in the root layer with outside-click close, Esc close, and focus return to the inspector toggle. The narrow header gained an inspector toggle (the tab-bar toggle also remains at every width). Below 940px the sidebar now renders as a scrim drawer instead of a dead toggle. Scenes `inspector-overlay` (1000px), `narrow-inspector` (700px), and `narrow` re-rendered at 480x800 (from the `chat` scene; no narrow scene exists). Deviation: Esc closes the inspector at any width because the key handler has no window width; the overlay-only reading is otherwise preserved. |
| C17 #3 session tabs | Done in `1f5034d916`; Yes | `ui/session_tabs.rs` renders an open-session tab for the current session plus each non-archived saved session (title, activity dot); clicking a saved tab calls `open_saved` under the existing swap invariants, and its x control parks it back to history via `close_session_tab` (the current tab has no close control). Locked Ctrl+1..6 view keys are untouched. Open/close/swap are unit-tested; scene `session-tabs`. |
| C18 #64 shortcut customization | Done in `3ff5a4a54b`; Yes | `SessionState.keymap` (serde-additive) stores serialized `(cmd, shift, key)` bindings; `entry::on_key` dispatches table-driven over the static `COMMANDS` catalog (alternate bindings for inspector and activity included), with Ctrl+K attach and Ctrl+Q quit plus Ctrl+1..6 views fixed outside the catalog. Settings > Shortcuts records the next chord, rejects conflicts against catalog bindings and fixed keys with an inline error, and offers Reset/Clear per command. Parse/format/conflict/defaults tests plus exhaustive regression tests cover Ctrl+1..6, Ctrl+Shift+T/S, Ctrl+K, Ctrl+Q, recording, rejection, and Esc cancel. Scene `settings-shortcuts`. |

Forks recorded, not faked: row 10 stays Partial (remainder: an SDK
remote-connection program for share links, or an owner equivalence
definition of what a Rune share must do) and row 60 stays No (fork:
porting a dock framework versus keeping the fixed layout with more
presets). Both are named in parity.md row notes.

Final counts: 93 Yes / 19 Partial / 8 No across 120 rows. Rows still
Partial with exact remainders: 8 (Host-shared read records), 10 (above),
15 (PTC nested tree from `tool/ptc-dispatch` events; tool duration has no
timestamps on `Item::Tool`), 21 (job kill and live output need SDK `jobs/*`
methods), 32 (context occupancy meter needs a Host projection), 40 (custom
palette and density beyond fonts; closed-for-parity at Partial), and the
rows Phase C did not touch (65, 78, 81, 82, 84, 86, 96, 102, 112, 116, 117,
118, 119), whose W0/Phase B audit remainders stand. Rows still No: 38, 60
(above), 83, 98, 100 (no hunk apply/revert controls), 107, 111, 115.

Verification measured at this dispatch's end: `cargo test` 304 passed /
6 ignored, `cargo clippy --all-targets -- -D warnings` clean,
`check_line_cap.py` passes (max `host_state.rs` 796/800, 132 files),
`check_parity.py` passes, README image references resolve (0 missing),
headless renders committed for every new or changed scene, `git diff
--check` clean, worktree clean.

## Phase D PART 1 evidence: slice D1 (2026-12-09)

| Slice | Verdict | Evidence |
| --- | --- | --- |
| D1 #66 settings reset | Yes (honestly, was marked Yes while Partial) | settings_form.rs SettingsNamespace gains base/user parsed from the wire (the SDK type already carries both layers); overridden() is raw user-layer presence descending objects/arrays, mirroring the Web form model, so a user value equal to base is still Overridden. save_ops() emits staged unset ops before set ops and secret fields never unset (unset_op returns None for secrets). App state settings_resets sits beside settings_edits; toggle_settings_reset shows the base value and disables the input; editing unstages. Tests overridden_is_user_presence_even_when_value_equals_base, parse_describe_carries_base_and_user_layers, staged_reset_emits_exactly_one_unset_before_sets, secret_fields_are_never_unset, settings_reset_then_edit_unstages_and_secret_never_resets. Fixture settings_namespaces() now carries base/user layers (mode user one over base two); scene settings-config re-rendered (docs/settings-config.png): mode shows Overridden + Undo reset with base two selected, showLineNumbers shows Overridden + Reset. |
| D2 #72 permission default | Yes (honestly, was marked Yes while Partial) | ui/settings/permissions.rs rewritten: current-session rows and /permission prefill kept below a durable-default selector. settings_form permission helpers derive options from the presets table in the describe value else shipped read-only/workspace-write/danger-full-access, always including current (user.defaultPreset over value.defaultPreset); writes use the existing revision-fenced settings_mutate with set path [defaultPreset], reset uses D1 unset when user-present, danger-full-access arms permission_confirm_danger first (permission_selection_action, app two-step test). Settings are requested on tab open and on runtime-ready while the tab is open. When the permission namespace is absent the selector hides with an unavailable line (Web whileServed); live describe was not run (no credentialed runtime in this environment) so the served shape is fixture-verified against the SDK/Web contract and recorded here. Tests permission_options_fall_back_to_shipped_presets_and_include_current, permission_options_derive_from_presets_table_and_always_include_current, permission_user_layer_wins_over_resolved_value_for_current, permission_danger_selection_needs_confirmation_once, permission_danger_selection_is_two_step. Scene settings-permissions (docs/settings-permissions.png) shows workspace-write selected, Overridden + Reset to base (read-only). Custom-preset catalog beyond the served table is a named follow-up in README Limits and does not block the shipped-table Yes. |
| D3 #84 connector edit/remove/enable | Yes (Partial -> Yes) | profile_config builders connector_entry (extracted from append_connector), replace_connector, remove_connector, set_connector_enabled locate the exact inserted block via connector_block_range and splice only it, preserving neighbours byte-for-byte; parse_connector_block parses the patch block directly (flow/block args, env map, disabled line) so edit never seeds from the 120-char truncated dump detail. App: connector_edit_id state, open_connector_edit loads via worker ProfileEvent::ConnectorLoaded into the form, add_connector branches to ConnectorEdit, remove (confirm-armed in row and dialog) and enable spawn ProfileJob through the existing validated apply (mutate, .bak, dsh --dump-config, rollback). UI: connector dialog gains Edit title/Save connector/Remove-with-confirm; Extensions > Connectors rows gain Edit, Enable/Disable, Remove/Confirm remove (Restart/Authorize kept). Tests connector_replace_stdio_preserves_neighbours, connector_remove_http_preserves_neighbours, connector_enable_toggle_emits_disabled, connector_replace_refuses_duplicate_and_invalid, connector_parse_block_round_trips_append, connector_round_trip_append_edit_remove_restores_original, connector_replace_preserves_disabled_state. Scenes connector-form-edit (docs/connector-form-edit.png), connector-form and extensions-connectors re-rendered. Counts 94 Yes / 18 Partial / 8 No. |
| D4 #78 plugin manager retry/confirm/enable-choice | Partial (Rune-only half; row stays Partial) | Install dialog (ui/dialogs/model_actions.rs) now keeps spec, mode, and enabled-after-install choice (plugin_enabled_choice replaces the hardcoded enabled:true on the SDK path), arms removal confirmation before submitting (submit_plugin_dialog), and on failure reopens with the detail block + Retry instead of a transient notice only: bridge_host and poll PluginFinished errors fold through App::fail_plugin_change, which retains plugin_field/choice/mode; success closes and clears. Tests plugin_dialog_retains_state_on_failure_and_retry_clears_it, plugin_remove_dialog_needs_confirmation_before_submit. Scenes install-plugin and install-plugin-failed re-rendered (docs/install-plugin-failed.png shows retained Off choice, failure detail, Retry). Remainder named in parity row notes: spec-check, progress, cancel, pending-builds approval, and unconfirmed-install recovery need plugin-manager host protocol work (Part 2 SDK scope); the CLI fallback cannot honor install-disabled. Counts unchanged 94 Yes / 18 Partial / 8 No. |
| D5 #102 forge GitHub readiness | Partial (scoped-GitHub half; row stays Partial) | review.rs ForgeReadiness + forge_host_from_remote (scp/ssh/https, ports/userinfo) + parse_gh_auth_status (account read from stdout or stderr, not-logged-in vs other failures), unit tests with fixtures and no network. App::load_forge_readiness runs git remote then gh auth status --hostname on a worker thread (no I/O in views), poll folds the typed state, the Pull requests tab shows the badge beside GitHub sign-in, and sign-in is hostname-aware (gh auth login --hostname <host> --web in a terminal). Scenes review-prs (ready badge, docs/pull-requests.png re-rendered) and review-prs-signin (docs/review-prs-signin.png). Decision recorded: Rune chooses the gh-subprocess path over experimental forge providers in the sdk profile; GitLab/forge-bundle mounting is explicitly out and named as the remainder, so #102 stays Partial rather than claiming full forge parity. Counts unchanged 94 Yes / 18 Partial / 8 No. |
| D6 #86 skill search/filter | Partial (search landed; detail deferred) | ui/extensions/skills.rs gains a search field over the existing skills/list inventory and the pure filter_skills() (case-insensitive substring over name/description/when-to-use/source/provider, empty query matches all; subtitle shows shown-of-total; no-match state offers clear). No SDK change. Test filter_skills_matches_name_description_when_source_and_provider. Scene extensions-skills re-rendered (docs/extensions-skills.png, query dsh filters to dsh-doc). Definition decision recorded: management has no Web/UI referent because no host enable/disable exists, so closable content is inventory plus detail plus search. Remainder: skill detail body via skills/get, deferred to the Part 2 SDK slice; #86 stays Partial with that remainder named. Counts unchanged 94 Yes / 18 Partial / 8 No. |

## Phase D PART 2A evidence: slices D7-D10 (2026-12-09)

Step 0 of this dispatch verified a clean tree at `29f00892c2` (94 Yes / 18 Partial / 8 No, `workspace.rs` 800/800 at the line cap). Each slice landed protocol+server, the TypeScript client, the Python client, Rune, tests at every layer, and scenes in that order; no new method was half-wired.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| D7 #96 schedule create | Yes (Partial -> Yes) | SDK `schedule/create {title,prompt,timing,target?}` plus additive `timing`/`target` on the edit patch; server validators project the discriminated timing union (after/at/every/daily/weekly/cron/rrule) and target (session id branded, Host-validated for existence and non-child) onto `remoteCreate`/`remoteEdit` with refusal before service access. TS `createSchedule` and Python `create_schedule` pass through. Rune: structured create dialog (timing/target discriminated controls, zone/weekday/session fields; pure `build_timing`/`build_target`/`build_create_params` with unit tests) and the Web manager's eight recommendation tiles replacing the three template chips, prefilling a new session. Server spec covers every timing kind, malformed timing/target refusals, and absent-service gates; TS client spec and Python fake-runtime test forward wire fields. Scenes `automation` and `schedule-create` (`docs/schedule-create.png`). Omission recorded: the dialog carries no agent-preset create field; created sessions use Host defaults. |
| D8 #81 plugin recommendations (+#82 verbs) | #81 Yes (Partial -> Yes); #82 stays Partial | SDK `action-cards/describe` delegating to the mounted plugin-recommendations service (available with connector mark / installable / refused), TS+Python pass-throughs. Rune caches describe per card (requested from the poll scan for visible enable_official_plugin cards): catalog title/description override the fence, installable and disabled-connector cards offer Connect through plugins/install or the bundle toggle, installed connectors link to Extensions, failed decisions list pending install scripts with Approve, and phase copy covers enabled/already-enabled/failed/unconfirmed/refused. Personalized-page cards send create/cancel/undo/restore with the {slot,customLocation} payload (pure `page_payload` tested), so Rune can trigger pages that render in the Host browser pane. Row 82 definition recorded in parity.md: native in-Rune rendering of plugin-built slots is impossible and is the remainder; no fake claim. Scenes `action-card` (re-rendered) and `action-card-catalog` (available+failed-builds, installable, personalized offer; `docs/action-card-catalog.png`). Server spec beside the action-card act tests covers every describe outcome and id validation. |
| D9 #83 official connector catalog | Yes (No -> Yes) | `plugins/bundles` was checked first and does not suffice (no localized title/description or icon), so SDK `connectors/catalog` delegates to the embedded `OFFICIAL_CONNECTOR_CATALOG` host-side (new wire method, not a snapshot copy; build-time drift risk recorded in the server method doc). TS+Python pass-throughs. Rune lists the catalog under Extensions > Connectors with localized text, Install through plugins/install, and Installed state from `plugins/bundles`; installed entries then use the existing connector rows and Authorize path. Oracle test asserts the wire catalog equals `OFFICIAL_CONNECTOR_CATALOG` in `CONNECTOR_BUNDLES` order. Scenes `extensions-connectors` (re-rendered) and `extensions-connectors-official` (`docs/extensions-connectors-official.png`). |
| D10 #86 skills/get | Yes (Partial -> Yes, under the recorded definition) | SDK `skills/get {name,cwd?}` delegating to `ctx.skills.get`: returns inventory fields plus body text only (resource base, instruction path, and metadata stay host-side, recorded in the protocol doc), null for an unknown name; TS+Python pass-throughs. Rune rows open a detail view (source/provider badges, when-to-use, Markdown body, back/retry states) over the Part 1 search. Server spec covers projection, withholding, option forwarding, and validation gates. Scenes `extensions-skills` (re-rendered) and `skill-detail` (`docs/skill-detail.png`). |

Final counts: 98 Yes / 15 Partial / 7 No across 120 rows. Rows still Partial touched here: 82 (definition above).

Verification measured at this dispatch's end: server vitest `host-management.spec.ts` + `action-cards.spec.ts` + `skills.spec.ts` green (38 + 11 + 9 tests at their last runs), TS client `sdk-client.spec.ts` 90 passed, Python `test_client.py` 35 passed, `tsc -b` clean for protocol/server/client, `cargo test` 335 passed / 6 ignored, `cargo clippy --all-targets -- -D warnings` clean, `check_line_cap.py` passes (max `workspace.rs` 800/800, 140 files), `check_parity.py` passes, headless scenes rendered for `schedule-create`, `automation`, `action-card`, `action-card-catalog`, `extensions-connectors`, `extensions-connectors-official`, `extensions-skills`, and `skill-detail`, `git diff --check` clean.
