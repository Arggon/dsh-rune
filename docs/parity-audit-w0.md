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

## Phase D PART 2B evidence: slices D10-D11 and hunk apply/revert (2026-12-09)

Step 0 of this dispatch verified a clean tree (98 Yes / 15 Partial / 7 No, `workspace.rs` 800/800 at the line cap). The SDK slice landed protocol+server, the TypeScript client, the Python client, and Rune in that order; the remaining slices are Rune-native plus one bundle mount. No new `as unknown` casts, no session-format version change.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| D10 #98 schedule notifications | Yes (No -> Yes) | The Host `schedule/changed` event carries no fields (its declaration takes no payload), so the wire payload is the empty `ScheduleChangedNotification` object; no fields were invented. Server forwards the event as `schedule.changed`; TS and Python clients pass it through their generic notification subscriptions (typed by the protocol map). Rune maps the notification to a bridge event, refetches the automation catalog (re-requesting when a catalog request is already in flight), and on schedule-sourced user-message deliveries does the same plus posts a desktop notification only while the window is unfocused (recorded choice: the informational pattern, like turn completion; the body is the delivered prompt clipped). Pure mapping tests cover delivery extraction (user/non-user/blank) and the unfocused-only rule with clipping. Server spec asserts the empty notification; TS fake-runtime and Python handle-message tests assert pass-through. No scene (automation UI unchanged). Gateway note: the remote follow stream carries session events, so deliveries still refresh and notify there; `schedule.changed` itself is a local-runtime notification. |
| D11 #65 general settings | Yes (Partial -> Yes, under the scoped definition in parity.md) | Verified per item against the Web rows: developer tools is `ui-settings.enabled` (boolean, default on), action cards is `action-cards.enabled` (the sdk-app composition already mounts that Host service), transcript view / performance usage / link opening are `ui-chat` fields (transcriptView with legacy normal/expanded read as detailed, performanceUsage, linkOpening), and composer-enter is `ui-conversation.busyEnter` (queue/steer while busy — not enter-to-send vs newline). All are Host namespaces, none client-local. The sdk-app bundle did not mount the three client-ui Host registrations, so a bundle slice adds the `ui-settings`, `ui-chat`, and `ui-conversation` rows plus package dependencies; the sdk-vs-desktop parity spec passes with no new exceptions, and a live probe through Rune's patched sdk profile shows all four namespaces serving with the expected defaults (ui-chat transcriptView unset resolves to detailed client-side, matching the Web policy). Rune General rows are hand-written toggles/cycles with revision-fenced mutate and fold-back through the existing settings plumbing; a namespace the runtime does not serve shows as Not served. Local effects: busy-Enter steers the queued prompt when its receipt lands (normal send path; the resume and pending-directory queue paths do not arm the steer), chat links route to the embedded browser or the system browser per linkOpening through the markdown link handler, transcript compact hides reasoning and verbose expands it, performance compact drops cache-read detail, developer tools off hides the Environment inspector tab, and action cards off suppresses card actions. Per-role font size was already landed and is credited, not redone. Language (`#38`) stays its own No row and is excluded by the scoped definition recorded in parity.md; shortcuts and permissions are likewise their own Yes rows. Scene `settings` re-rendered (`docs/settings.png`) over a general-namespaces fixture. |
| #100 hunk apply/revert | Yes (No -> Yes, under the recorded Rune-native guarded definition) | Hunks are recorded tool-result diffs: `oldText`/`newText` are line-joined regions including three context lines (or the full snippet for editor tools), `oldText` null for creates. Tools have usually already applied the change, so revert is the meaningful operation and apply redoes a reverted hunk. The pure splice requires exactly one occurrence of the needle (the post-image for revert, the pre-image for apply); zero or multiple occurrences, empty or no-change sides, binary or oversized files, and paths escaping the workspace all refuse in the confirmation dialog without writing. Batch revert runs newest-first and batch apply oldest-first over eligible hunks. Writes go through the existing atomic workspace write after a confirmation dialog; applied/reverted marks are client-local pane state because apply/revert is a filesystem effect like a terminal edit and records no session event (the recorded collection is stale afterwards). Known edges kept honest: reverting a pure deletion refuses (empty needle cannot be located), and a create hunk reverts only when the file still holds exactly the recorded text. Tests cover round-trip, contextual regions, mismatch and ambiguity refusal, empty/no-change refusal, create revert, reverse-order batch revert with forward batch apply, batch refusal, and binary/path refusal at the splice layer, plus end-to-end apply-then-revert and refusal-keeps-dialog tests at the App layer. Scenes `changes` (re-rendered), `changes-reverted`, and `changes-confirm` (`docs/changes.png`, `docs/changes-reverted.png`, `docs/changes-confirm.png`). |
| #78 plugin manager SDK surface (optional) | Partial (unchanged; not attempted) | The remainder needs plugin-manager Host protocol work (spec checking, install progress, cancellation, pending-build approval, unconfirmed-install recovery). A keyword check found no host spec-check/progress/cancel surface to mirror, and a full layered slice would jeopardize the three slices above, so the row keeps its Part 1 definition and named remainder. |

Final counts: 101 Yes / 14 Partial / 5 No across 120 rows.

Verification measured at this dispatch's end: `cargo test` 353 passed / 6 ignored, `cargo clippy --all-targets -- -D warnings` clean, vitest `sdk-client.spec.ts` + server `server.spec.ts` 141 passed, Python `test_client.py` 36 passed, `tsc -b` clean for protocol/server/client/sdk-app, sdk profile parity spec 8 passed, settings namespaces probed live over the patched sdk profile, `check_line_cap.py` passes (max `workspace.rs` 800/800, 144 files), `check_parity.py` passes, headless scenes rendered for `changes`, `changes-reverted`, `changes-confirm`, and `settings`, `git diff --check` clean. The repository-references gate still fails only on pre-existing findings in earlier audit lines; this section adds none.

## Phase E PART 1 evidence: slices E1-E3 (2026-12-09)

Baseline verified live at dispatch start: parity 101 Yes / 14 Partial / 5 No across 120 rows, clean tree. Counts are unchanged at Part 1 end: rows 38 and 115 stay No by the exit criteria below, and the 117/118 guardrails land without behavior change.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| E1 #38 i18n spine | Partial-infra; row stays No | Direct rune-i18n dependency at the same pinned Rune rev as the existing workspace deps, plus the codegen feature as a build dependency; new build.rs runs codegen::generate(locales, OUT_DIR). Catalogs live in locales/ (en source, zh), 52 keys each, key sets identical. src/i18n.rs is a thin wrapper: generated catalog include, static translator, t!/key! macros, set_locale/detect_locale/activate_saved. Deviations from the recon summary, adapted to the live API: the macro paths are $crate::i18n:: because the catalog is included in a module rather than the crate root, and the framework setup hook takes no Tx, so startup activation happens there (the first frame repaints naturally) while the Language row handler calls tx.instant(). Unknown or empty locale ids fall back to English (tested). SessionState.language is Option<String>, serde-additive, with a round-trip test and a legacy-without-field test; the Host locale settings namespace migration remains a recorded follow-up outside this slice. Settings > General is fully extracted (Appearance, scheme labels, Accent and its index template, per-role font labels and size template, Session rail, notifications, sounds, test sound, workspace rows, terminal info and placeholders, CLI command, deep-link rows, About, On/Off/Open/Save/Install/Repair/Register, Not served, and the cycle/toggle row labels) with Simplified Chinese for every extracted key; the dead English label helpers on ColorScheme and FontRole were removed. The Language row uses the scheme_button pattern: English and Simplified Chinese buttons persist, switch the catalog, and repaint immediately; the behavior test asserts persistence and the catalog switch and restores the detect state after itself. scripts/check_i18n.py scans text(, button(theme, ...), .label(, .placeholder(, and format!( in those positions (symbol-only literals such as - are ignored), with a global brand-literal list and a per-file exact-literal ratchet: failure on a hit in a non-allowlisted file, a new literal in an allowlisted file, growth past the recorded size, or a stale entry. Live count is 43 allowlisted files with 404 distinct literals (the recon estimate was 41; the larger live count under the implemented patterns is recorded here rather than forced to the estimate), and src/ui/settings/general.rs has zero hits and is not allowlisted. Scenes: settings re-rendered (English, byte-identical across two renders) and settings-zh sets the locale before render (docs/settings-zh.png shows the localized General surface). The zh strings are agent-drafted; owner review of the Simplified Chinese copy remains a gate before claiming completeness beyond the extracted surface. Exit criterion for a later part: checker allowlist empty and remaining surfaces extracted. |
| E2 #115 analytics gate + first event | Partial-infra; row stays No | Wire finding, from evidence: no productAnalytics/* method existed in the SDK protocol or server (the server dispatch is an explicit switch whose default throws an unknown-method error; the remote-backend mapping likewise had no plan). A layered slice therefore landed first: protocol types (SdkProductEvent, productAnalytics/enabled, productAnalytics/report), server validation (non-empty event name, attributes object, finite non-negative timestamp) and forwarding to the mounted Host service with absent-service and initialization gates matching neighbouring methods, TypeScript client pass-through (productAnalyticsEnabled, reportProductEvent), and Python pass-through (product_analytics_enabled, report_product_event), each with tests at its layer. Then the Rune gate: app/analytics.rs holds pure ProductEvent builders mirroring the ProductEventMap fields (desktop_app_launch, send_button_click, model_switch; deliberately no context_compression builder because the Host auto-reports it) and an AnalyticsGate over a sender trait. Security semantics: the enabled snapshot is read once per startup through the new bridge method (the response folds in the Host handler, following the existing request-id pattern; deviation recorded: the Volatile Host config is not a settings namespace, so no settings-describe read exists to reuse). An unreadable or disabled snapshot drops every event with no bridge call at all, and nothing is queued or retried; the Host also re-checks its policy at report time. desktop_app_launch fires exactly once per startup through the gate (guard flag in app state, reset on runtime start, so a double Ready transition still sends once); submit and model-switch builders are pure and gate-wrapped in tests with their wiring deferred to Part 2. The gateway remote mapping carries both methods (enabled reshaped to {enabled}, report forwarded as {event}). Fake-sender acceptance tests: unreadable and disabled policies send 0 events across launch, submit, and model-switch triggers; enabled sends exactly 1 launch with empty attributes; the response fold leaves an errored snapshot unreadable. No scene (the slice is invisible; the settings surface already shows the live switch). The W0 audit line for row 115 (whether Rune-originated analytics events exist beyond Host-side reporting is not settled) is superseded by this section: Rune-originated events now exist behind the gate, starting with launch. Row 115 stays No in Part 1 because the full event map (submit, model switch, and the remaining events) lands in Part 2. |
| E3 #117/#118 a11y guardrails | Guardrails landed; no behavior change | scripts/check_a11y.py parses builder chains at their surface (root call plus direct dot-calls; nested argument chains are checked at their own roots). Rule (a): .on_press( without .focusable(true) on the same chain fails, excluding chains rooted at the button( helper in ui/dialogs/mod.rs. Rule (b): .focusable(true) without .label( on the same chain fails. Rule (c): .role(tab) without nearby ArrowLeft/ArrowRight handling warns only. The reasoned ratchet allowlist holds 20 exceptions (18 rule-a, 2 rule-b), none in src/ui/settings/: the automation action_button and composer chip helpers provide focusable/label semantics their call sites inherit, and the rest are icon-only terminal controls, the session-tab close control, shell scrims, the market index row, and the PTY screen (focusable for physical input, still unlabeled). No settings-surface gap was proven by the checker, so no Part 1 fix was applied; per-surface label fixes ride the Part 2 i18n extraction. Seven tab-role sites warn under rule (c): extensions, inspector, inspector terminal, profile, session tabs (two), and settings. Keyboard guardrail: a synthetic-event test enumerates the full locked map on current code — the catalog round-trip covers every customizable command by construction (Ctrl+N/B/,/I/F, Ctrl+Shift+C/F/A/I/K/L/U/X, Ctrl+S save-in-editor only), alongside the existing fixed-key tests (Ctrl+1..6 views, Ctrl+Shift+T/S activity, Ctrl+K attach, Ctrl+Q quit). One observed platform detail, unchanged by this slice: a shifted K/Q arriving in Command form hits the fixed attach/quit check first because the framework is_command ignores Shift, while the Text form real shifted keys arrive in reaches fork dispatch; the test uses the Text form for Ctrl+Shift+K, mirroring the existing Ctrl+Shift+S test. Headless tree verification (no in-process snapshot API is exposed to this binary, so the headless CLI tree output is the evidence): --tree JSON rendered for settings, settings-config, empty, chat, approval, question, and terminal scenes; the settings tree names all seven tabs (General, Models, Permissions, Config, Account, Runtime, Shortcuts) and every scene exposes button/tab/text/textbox roles with labels. Focus-visible verdict: framework-drawn — the pinned runtime paint code draws a default focus ring from its focus defaults, visible under keyboard focus modality or when the app calls force_focus_rings; this app calls neither and no view sets an El focus ring from the theme focus token, so the token is currently unwired and the ring depends on keyboard modality. Recorded as a gap for a later slice; no workaround was hacked in Part 1. |

Verification measured at this dispatch's end: cargo test 362 passed / 6 ignored (353 passed at Phase D end; the nine additions are the i18n catalog test, the session-state language round-trip, the Language row behavior test, four analytics gate tests, the remote-mapping test, and the locked-shortcut enumeration), cargo clippy --all-targets -- -D warnings clean, server vitest product-analytics.spec.ts plus client sdk-client.spec.ts green (97 tests across both files at their last combined run), Python test_client.py green, tsc -b clean for protocol/server/client, check_i18n.py passes (43 files, 404 literals), check_a11y.py passes (20 exceptions, 7 tab warnings), check_line_cap.py passes (max app/workspace.rs 800/800 across 146 files), check_parity.py passes at 101 Yes / 14 Partial / 5 No, headless scenes settings and settings-zh rendered and --tree JSON captured for seven scenes, git diff --check clean.

## Phase E PART 2A evidence: slices E6-E8 and E5 (2026-12-09)

Baseline verified live at dispatch start: parity 101 Yes / 14 Partial / 5 No across 120 rows, tree clean, workspace.rs and scenes.rs at the 800-line cap, i18n ratchet at 43 files and 404 literals, a11y ratchet at 20 exceptions. Order followed: E6 diagnostics, E7 microphone, E8 updater, E5 analytics. New user-visible strings entered through the i18n catalogs from birth (en and zh key sets identical at every slice end); the checker semantics are exact — a new literal in an allowlisted file fails unless the allowlist shrinks to match, so extracted surfaces shrink the recorded literals (404 to 402 after the Runtime extraction).

| Slice | Verdict | Evidence |
| --- | --- | --- |
| E6 #112 DevTools and diagnostics | Yes (Partial -> Yes) | New pure diagnostics module: credential redaction (secret key values, bearer schemes, credential-store paths, long opaque tokens), 64 KiB bounded tails with truncation notices, and UTC report naming with golden timestamp tests. Settings > Runtime shows phase, Rune version, SDK profile path, harness home, browser-engine status, and a redacted stderr body with Copy stderr and Copy report; the JSON payload carries the same redacted fields and never reads cookie pairs or tokens. Every runtime-failure transition routes through one guarded enter-failed helper keyed on the phase transition: the first failure writes one bounded timestamped file under rune/diagnostics (headless scene runs never write), repeats keep the first report, and a failed write clears the guard for the next transition. Scenes settings-runtime (extended, stderr fixture now visible) and diagnostics (failed phase with secret-bearing stderr, shown redacted; docs/diagnostics.png). Electron DevTools equivalence recorded in parity.md: headless tooling (--trace/--tree/--scene/--snap) plus this panel; the Activity session-log viewer is reused for session-log inspection with no duplicate viewer. |
## Collapsed-by-default inspector file tree: row 45 remains Yes (2026-12-10)

Row 45 (workspace file tree) stays Yes with the counts unchanged at 113 Yes / 6 Partial / 1 No across 120 rows; `check_parity.py` passes and neither README changed. Root cause measured in code: the inspector rendered `app.files` flat with no expansion state, so every folder appeared expanded. The tree now starts collapsed: expansion lives in the in-memory `App.file_tree_expanded` set of folder relative paths (empty by default, cleared beside the tree and selection on workspace or session switch, never persisted to disk), and the pure `visible_entries` flatten in `workspace_files/tree.rs` shows a row only when every ancestor folder is expanded. Right expands a collapsed folder or descends to its first visible child from an expanded one; Left collapses an expanded folder or ascends to the parent from a file or collapsed folder; Up/Down/Home/End/PageUp/PageDown and the focus group operate over visible rows only, and collapsing an ancestor of the selected file moves selection to that folder. A pointer click on a folder toggles it and selects it (`Tx::press_point` is Some only for pointer activation, so arrow-landing and keyboard activation only select; Enter/Space do not toggle). Folder rows carry a right or down chevron by state, with `inspector.files.folder_collapsed_label` and `inspector.files.folder_expanded_label` catalog strings in en and zh replacing the single folder label.

Evidence: flatten tests `flatten_default_collapsed_shows_only_root_rows`, `flatten_expand_reveals_children_directly_beneath_folder`, and `flatten_collapse_hides_children`; keyboard tests `right_on_collapsed_folder_expands_and_keeps_selection`, `right_on_expanded_folder_descends_to_first_child`, `left_on_expanded_folder_collapses_and_keeps_selection`, `left_on_file_ascends_to_parent_folder`, `left_on_collapsed_folder_ascends_to_parent_folder`, `up_down_skip_hidden_children`, `collapsing_ancestor_of_selected_file_moves_selection_to_folder`, `clicking_folder_toggles_expansion_and_selects_it`, and `left_right_arrows_expand_descend_ascend_and_collapse_from_a_clicked_row`, with the F1 preview and F2 discrete-stepping tests unchanged in behavior (their fixture seeds both folders expanded). Scenes `inspector-files-tree-collapsed` and `inspector-files-tree-expanded` were rendered headlessly and read back (`/tmp/opencode/inspector-collapse/inspector-files-tree-collapsed.png` shows only the root folders and README.md with right chevrons; `/tmp/opencode/inspector-collapse/inspector-files-tree-expanded.png` shows `apps` open with `rune` directly beneath it); the existing `inspector-files-tree` scene seeds its expanded set explicitly and renders the same full nested tree as before. Measured at this slice's end: `cargo test` 571 passed / 0 failed / 6 ignored; `cargo clippy --all-targets -- -D warnings` clean; check_parity, check_line_cap, check_i18n, and check_a11y all pass; `git diff --check` clean. No GUI was launched and nothing was pushed.

| E7 #111 microphone access | Partial (No -> Partial) | Pinned framework findings, measured from the vendored rev source: the file Recorder backend is macOS-only (Linux and Windows compile the unsupported stub reporting Restricted), while AudioInputStream has a live Linux backend (PulseAudio/PipeWire, grants on open) plus synthetic streams for tests. The client therefore adds rune-media with default features off (no audio-decode or ogg decoders pulled in) and captures through AudioInputStream: permission mapping (macOS TCC verbatim; Linux granted once a stream opens; headless undetermined), a composer mic control additive beside the Phase A preset chip (chip, attach, and Ctrl+K untouched) showing recording state and typed inline errors with no-audio-captured copy, drain-in-poll capture capped at the Host 4 MiB and 120 s limits, linear resample to 16 kHz, and a golden-tested encodeWave port with the Web clamping rule. Transcribe bridge finding: the sdk Rune profile mounts no speechToText provider (checked sdk-rune.cordis.patch.yml and packages/bundle/sdk-app/cordis.patch.yml) and the SDK wire carries no speech method (checked packages/sdk/protocol/src/types.ts), so transcribe is a typed unavailable refusal that never touches the composer draft and never sends audio; the row stays Partial. Unblocking action: mount the speech providers in the sdk profile and add the speech wire method end to end; live use additionally needs owner credentials for the DeepSeek cloud recognizer. Scene mic-denied (docs/mic-denied.png). Platform honesty recorded in parity.md. |
| E8 #107 auto-update install and restart | Partial (No -> Partial at the owner wall) | Single-binary Rust client complete up to the wall: static JSON feed {version,url,sha256,size,mandatory_min?} per channel at the build-time DSH_RUNE_UPDATE_URL origin (unconfigured renders fail-loud not-configured copy and polls silently; no origin is guessed), scheduled checks on the 600 s interval with exponential backoff to 3600 s and 0.2 jitter as pure functions, verified download (size plus SHA-256; partial staged file removed on mismatch), fsync plus atomic same-directory rename over the running executable, child-runtime shutdown, spawn of the replacement with original argv plus the active session id, and a mandatory-policy state that failures never erase. HTTP reuses the pinned ureq agent. Tests cover feed validation, version comparison, backoff, mandatory survival, hash and size refusals, and a loopback fixture server driving fetch, verify, replace, and argv construction. Scene settings-runtime-update (docs/settings-runtime-update.png). OWNER WALL: feed origin and hosting (COS or GitHub Releases decision), publish credentials, and signing-key custody if signed updates are required. The operator runbook lives in the parity.md row 107 note (choose channel and origin, test release id, provision credentials in the owner dotenv never the repo, upload binary then feed last, purge CDN, verify on a clean machine, bump the feed version). Multi-window limitation: each process replaces only its own executable file; other windows keep their in-memory image until restarted. |
| E5 #115 remaining analytics events | Yes (No -> Yes at full-map coverage) | Nine of 25 ProductEventMap events now wired at Rune action points through the Part 1 gate: desktop_app_launch (Part 1), send_button_click at composer submit (session, model, effort, run mode, queue/steer/default derived from busy state, new-session, preset category), model_switch and thinking_level_switch in apply_route, sidebar_menu_click for new_session/plugin/cron entries, plugin_toggle on the live toggle path, install_plugin_result on both plugin-finish folds, branch_session_click on fork, and agent_preset_switch on preset choice. Pure builders live in analytics_events with fake-sender tests proving disabled and unreadable policies send zero across every family; context_compression has no builder by design (Host auto-reports). Sixteen events are excluded with recorded equivalence rationale (auth and onboarding pages do not exist in the native shell, credentials live outside Rune forms, no more-menu or code-work toggle surface, upgrade outcomes fold into update state). Coverage test asserts wired plus excluded equals the 25-entry map. No scene (invisible events). |

Final counts: 103 Yes / 15 Partial / 2 No across 120 rows. Rows still No: 38 (i18n extraction remainder) and 60 (split/dock fork). Row 107 is Partial at the owner wall with the runbook in the parity.md note; row 111 is Partial with the provider mount and wire method as the named unblocking action.

Verification measured at this dispatch's end: cargo test 384 passed / 6 ignored (362 at Phase E Part 1 end; additions are 5 diagnostics and redaction tests, 6 voice and WAV tests, 7 update-client tests including the loopback fixture, and 4 analytics coverage tests), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (43 files, 402 literals after the Runtime extraction shrink), check_a11y.py passes (20 exceptions, 7 tab warnings; the mic control carries focusable and label), check_line_cap.py passes (max app/workspace.rs 800/800 across 157 files; scenes.rs split relief via the scenes_extra move, prompt.rs relief via the plugin_change extraction), check_parity.py passes at 103 Yes / 15 Partial / 2 No, headless scenes rendered for settings-runtime, diagnostics, mic-denied, and settings-runtime-update with all README image references resolving, git diff --check clean. No GUI was launched; the only network use was the loopback fixture server inside cargo test, killed with the test process.

## Phase E PART 2B WAVE A evidence: i18n extraction wave 1, settings and dialogs (2026-12-09)

Baseline verified live at dispatch start: parity 103 Yes / 15 Partial / 2 No across 120 rows, clean tree, i18n ratchet at 43 files and 402 distinct literals, a11y ratchet at 20 exceptions and 7 tab warnings. Counts are unchanged at Wave A end: row 38 stays No until Wave B empties the allowlist. Mechanical extraction only: every literal replaced keeps its English copy byte-for-byte in the catalog, so rendered English surfaces are unchanged apart from raster nondeterminism; Simplified Chinese is agent-drafted, and owner review of the zh copy remains a gate before claiming completeness beyond the extracted surfaces.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| W-A1 settings pages | Extracted; ratchet shrinks | ui/settings/mod.rs (footer Close/Reconnect runtime, dialog title), account.rs, config.rs, models.rs, permissions.rs, runtime.rs (remaining literals beside the Part 2A diagnostics/update keys), and shortcuts.rs move to the catalog (settings.common.*, settings.account.*, settings.config.*, settings.models.*, settings.permissions.*, settings.runtime.*, settings.shortcuts.*; settings.general.on/off reused for the config boolean toggle). 130 keys added with en/zh parity; a catalog parity test now asserts identical non-empty en/zh key sets. Ratchet 43 files / 402 literals -> 36 files / 334 literals at this slice. Host-supplied values stay data, not catalog entries: config field labels/descriptions and enum options from the Host settings describe, permission preset names and current-session values (ask, workspace-write), account profile/notification/wallet strings, preset and route names, remote profile names/origins, shortcut command labels and fixed-binding labels from keymap.rs, and SettingsTab labels from app state; the fixed Ctrl+1 … Ctrl+6 keycap descriptor stays literal as a key name. |
| W-A2 dialogs part 1 | Extracted; ratchet shrinks | ui/dialogs/account.rs (credential, feedback categories and prompts, sign-out), files.rs (attach chooser rows, attach file/image fields and notes, file editor), general.rs (about rows and statuses, confirm-quit, delete-schedule), plan.rs, and schedule_create.rs (field labels and placeholders; timing/target option labels stay in ui/schedule_create.rs as Wave B data) move to the catalog (dialogs.common.* shared words, dialogs.credential.*, dialogs.feedback.*, dialogs.sign_out.*, dialogs.attach_*, dialogs.file_editor.*, dialogs.about.*, dialogs.confirm_quit.*, dialogs.delete_schedule.*, dialogs.schedule_create.*). 77 keys added. Attach image/file rows now focus their path field on open (tx.focus beside the overlay switch, following the rename/prompt-edit precedents). Ratchet 36 files / 334 literals -> 31 files / 299 literals at this slice. |
| W-A3 dialogs part 2 | Extracted; ratchet shrinks | ui/dialogs/model_actions.rs (model picker, preset picker, install/remove plugin), prompt.rs (edit prompt, connector auth, approval, question fallback title; question text, details, and option labels stay agent-supplied data), review.rs (confirm-hunk templates with the HunkOp label as data, PR inline/review, pull diff, market detail fallback), and session.rs (session menu, edit queued, rename workspace/session, copied-link notice) move to the catalog. 87 keys added; catalog totals 386 keys per locale. Ratchet 31 files / 299 literals -> 27 files / 237 literals at this slice; no settings/** or dialogs/** file remains allowlisted. The HunkOp Apply/Revert labels come from hunk.rs data and stay untranslated in Wave A. |
| W-A4 a11y riding surfaces | Focus landed; tab arrows deferred | check_a11y.py still passes at 20 exceptions and 7 tab warnings, unchanged: no rule-(a)/(b) exception was located in settings/** or dialogs/** (the dialogs button() helper already chains role, label, focusable(true), and press_on_return, verified chain-aware). The two attach dialogs gained initial field focus (W-A2). Settings tab Left/Right roving is deferred to Wave B: the app has no per-element key-handler pattern (entry on_key is global, and the only arrow-key handling is terminal ANSI translation), so a roving-tabs change is not trivially available and the settings/mod.rs rule-(c) warning stands with the other six. Install-plugin and schedule-create initial focus was not added: their open sites live outside the Wave A surfaces without an obvious tx-focus precedent, recorded here rather than widening scope. |

Verification measured at this dispatch's end: cargo test 385 passed / 6 ignored (384 at Phase E Part 2A end; the addition is the catalog parity test, and the locked keyboard-map enumeration stays green), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (27 files, 237 distinct literals, down from 43 files / 402 at baseline; remaining allowlisted files are the Wave B surfaces), check_a11y.py passes (20 exceptions, 7 tab warnings), check_line_cap.py passes (max app/workspace.rs 800/800 across 157 files), check_parity.py passes at 103 Yes / 15 Partial / 2 No, headless scenes re-rendered for settings, settings-config, settings-account, settings-models, settings-permissions, settings-runtime-update, settings-shortcuts, diagnostics, install-plugin, install-plugin-failed, connector-auth, schedule-create, attach-chooser, attachment, attachment-file, attach-image, attach-file, file-editor, session-menu, pr-review, pr-inline, about, approval, question, presets, and changes-confirm (21 committed PNGs changed byte-wise; settings-models and install-plugin inspected visually with English copy unchanged), git diff --check clean.

## Phase E PART 2B WAVE B evidence: i18n extraction wave 2 and a11y finish (2026-12-09)

Baseline verified live at dispatch start: parity 103 Yes / 15 Partial / 2 No across 120 rows, clean tree, i18n ratchet at 27 files and 237 distinct literals, a11y ratchet at 20 exceptions and 7 tab warnings, catalog at 386 keys per locale. Counts at Wave B end: 106 Yes / 13 Partial / 1 No. Mechanical extraction only: English copy is byte-identical in the catalog, so rendered English surfaces are unchanged apart from raster nondeterminism; Simplified Chinese is agent-drafted for every new key and owner review of the zh copy remains a gate recorded in the README Limits.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| W-B1 extensions | Extracted | ui/extensions/{connectors,discover,installed,profile,skills}.rs and mod.rs plus the panel refresh label move to the catalog (105 keys); the market index row gains role, label, focusable, and press-on-return. Ratchet 27 files / 237 literals -> 22 / 193. |
| W-B2 inspector | Extracted | ui/inspector/{environment,files,mod,shared,terminal}.rs move to the catalog (65 keys); terminal tab-close, scroll, copy/paste, start, and retry controls gain focusable and press-on-return at their definitions and call sites, and the PTY screen gains a label. Ratchet -> 17 files / 157 literals; a11y exceptions 19 -> 12. |
| W-B3 shell chrome | Extracted | ui/{shell,header,sidebar,session_tabs,composer}.rs move to the catalog (58 keys); chip() takes its label so the helper definition itself chains role, label, focusable, and press-on-return, and check_a11y.py learns chip and action_button as helper roots. Ratchet -> 12 files / 118 literals; a11y exceptions reach zero. |
| W-B4 transcript | Extracted | ui/{timeline,tool_card,action_card,activity,deliverables,workflow_card}.rs plus the workflow status label in model/session.rs move to the catalog (135 keys). Ratchet -> 6 files / 56 literals. |
| W-B5 remaining ui | Extracted; ratchet empty | ui/{automation,browser,empty,workspaces,review,profile}.rs move to the catalog (133 keys); check_i18n.py passes with zero allowlisted files and zero literals. Recommendation tile titles, schedules, and descriptions are localized; the eight prefill prompts stay English instruction templates (see residual inventory). |
| W-B6 app labels, hunk, schedule data | Extracted | View::title, ExtensionsTab/SessionTab/InspectorTab/SettingsTab labels, and runtime presentation labels return catalog strings while stable_name() keeps locale-independent element keys byte-identical; HunkOp/HunkState labels, refusal messages, schedule timing/target labels, hints, and validation errors in ui/schedule_create.rs move to the catalog (72 keys). Runtime presentation splits into app/runtime_presentation.rs to hold the 800-line cap. |
| W-B7 notify copy | Extracted | Fixed toast messages, prefix-error templates, interpolated notify templates, and desktop notification titles/bodies across app/*.rs and src/notify.rs move to the catalog (198 keys). Host error strings passed through as variables stay data. |
| W-B8 a11y finish | Landed | Framework findings at the pinned rev: El::focus_group() roves arrow keys among focusable descendants (Left/Right for tab groups, Up/Down for list/tree roles) with focus_selected marking the Tab stop, Cx::focus_ring sets the keyboard-only default ring, Tx::focused()/return_focus() support capture-and-restore, and the kit Dialog already traps modal focus and closes on Escape through on_close. Landed: focus_group plus focus_selected on Settings, Extensions, inspector, session Chat/Activity, open-session, terminal, and connector-transport tabs, the sidebar session list (list role), and the inspector tree (tree role); autofocus on the install-plugin package field and schedule-create title field; Cx::focus_ring(2.0, 1.0, theme.focus) in the entry view; poll-edge capture of the pre-dialog focused key with tx.return_focus on close. Five Runtime-level tests cover settings-tab roving with Enter activation and Home/End, sidebar Up/Down roving, Escape close with focus restore to the invoker, and both autofocus fields. check_a11y.py rule (c) now also recognizes focus_group as the roving mechanism; it passes with zero violations, zero exceptions, and zero tab warnings. Decision recorded: the kit modal trap provides containment while a dialog is open and restore is implemented at the poll edge for every overlay; Cx::web_focus was not enabled because the app already makes its controls explicit Tab stops and the framework default ring path suffices. |

Residual hardcoded copy inventory (not catalog entries, with reasons): host-supplied data shown verbatim (session titles, workspace labels, model/provider/preset names, connector and skill catalog text served by the Host, file paths, git facts, runtime and host error strings passed through notify variables); format-only separators and measurement units (the middle-dot joins, `+`/`-` diff prefixes with diff content, `ms`/`s`/`m`/`k` compaction and `tok/s` units, `#{number}` interpolations are templated where words surround them); automation recommendation prefill prompts and the ask-for-a-review draft (English instruction templates inserted as editable drafts; their displayed titles and descriptions are localized); brand strings (`DSH Rune` wordmark, tray tooltip, and notification identity); the permission fallback value `ask` and transport identifiers `stdio` (cataloged with identical zh) are Host vocabulary, not prose.

Verification measured at this dispatch's end: cargo test 390 passed / 6 ignored (385 at Wave A end; additions are the catalog parity coverage through new keys plus five Runtime a11y tests), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (0 files, 0 literals, allowlist empty; catalog 1,156 keys per locale with en==zh asserted by the parity test), check_a11y.py passes (0 violations, 0 warnings, allowlist empty), check_line_cap.py passes (max app/workspace.rs 800/800 across 158 files), check_parity.py passes at 106 Yes / 13 Partial / 1 No, headless scenes re-rendered for settings-zh and the new chat-zh (full Chinese chrome over the chat fixture) plus en re-renders of activity, automation, empty, extensions-discover, extensions-profile, inspector, install-plugin, session-tabs, terminal, and workspaces with English copy unchanged, git diff --check clean.

## Phase F-prep evidence: closure pack 1, slice #21 background jobs (2026-12-09)

Baseline verified live at dispatch start: parity 106 Yes / 13 Partial / 1 No, tree clean. The Host evidence is the `job` Remote namespace in the job-controller package: `job.list` streams whole-set roster frames, `job.follow` streams opened/output/status frames for one job, and `job.kill` is unary with a fenced lookup (unknown or foreign ids answer `job/not-found`; a producer-cancel throw propagates). The SDK wire is unary plus notifications, so the slice maps those shapes directly: `jobs/list` is one roster snapshot from the same registry read the stream's first frame uses, `jobs/kill` reuses the controller's fence-then-kill order with the same `cancelled by the user` reason and answers a coded `job_not_found` refusal instead of the Remote error, and `jobs/observe` is one follow read at an absolute offset (projection, chunks, resume offset, lossy flag) that never consumes the model cursor. Registry commits forward as `jobs.changed` notifications carrying job id, owning session when present, and commit type; the server subscribes at construction when the registry is mounted and lazily on the first jobs call otherwise. Rune refetches the roster on lifecycle notices for its session (and unowned jobs), resumes the observed job's read on its output notices, and overlays live rows on the session-log fold by job id, clearing the overlay on a session switch.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| F1 protocol and server | Landed | `SdkJobView`/`SdkJobChunk` wire types mirror the Host job view and chunk; server spec covers roster projection (including spill paths and absent owner), kill admission and both refusal paths (unknown and foreign ids never call kill), observe defaults and resume offsets, malformed-id and offset rejection before service access, the unmounted-registry refusal, dispatcher routing, and notice forwarding after a lazy subscription (9 tests). |
| F2 TypeScript client | Landed | `jobsList`/`killJob`/`observeJob` pass-throughs plus a `jobs.changed` delivery test against the fake runtime (client spec 94 tests). |
| F3 Python client | Landed | Pydantic `JobView`/`JobChunk`/`JobOutput`/`JobKillResult`/`JobObservation` models exported from the package, `list_jobs`/`kill_job`/`observe_job` methods, forwarded-params assertions in the fake-runtime test, and a notification passthrough test (37 tests). |
| F4 Rune panel | Landed; row 21 Yes | Environment rows gain the two-press Stop control on running jobs (arm, confirm, pending-disabled, coded-refusal notice and refetch) and an expandable output viewer (last 30 lines, gap notice, error notice, empty and loading states); `stopping` status and live progress render from the overlay. Eight new Rust tests (parsers, merge, notice mapping, two-press arm/confirm, output toggle). Scene `jobs` (armed kill, expanded output, stopping row) plus a re-rendered `environment`. Recorded divergences from Web: the armed state does not timer-disarm (Rune confirmations disarm on the next press, another confirm, or a session switch), and a running row shows no ticking duration (settled durations render as before). |

Verification measured at this slice's end: server vitest jobs/server/skills specs 68 passed, client spec 94 passed, Python test_client.py 37 passed, tsc clean for protocol/server/client, cargo test 398 passed / 6 ignored (390 at Wave B end; the eight additions are the jobs parser, merge, notice-mapping, and action tests), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (0 files, 0 literals; catalog 1,170 keys per locale), check_a11y.py passes (0/0), check_line_cap.py passes (max app/workspace.rs 800/800 across 160 files), check_parity.py passes at 107 Yes / 12 Partial / 1 No after the row flip, headless scenes jobs and environment rendered, git diff --check clean.

## Phase F-prep evidence: closure pack 1, slice #15 PTC nested tree (2026-12-09)

Payload evidence first: the dispatch events are live in current runtimes. The PTC tool registry emits `tool/ptc-dispatch-start` and `tool/ptc-dispatch` per sub-call (its spec suite counts paired starts and settles, including at 2048-call scale), and the client-safe type contracts in its types module define both payloads: routing ids (`rootCallId`, `parentCallId`, `subCallId`), tool `name`, JSON-normalized `arguments`, and on settle `isError`, `content`, optional `meta`, and a structured `error`. The contract also names the timing source: the two events' envelope `time` fields pair by `subCallId`. Duration is therefore folded from real event times on the root call (`tool/call` to `tool/result`) and on each sub-call (start to settle), and is absent exactly when no start folded. The Web fold in the conversation tool node keys a dispatch tree by parent then child, ignores duplicate starts and self or cyclic edges, lets a settle create the child when no start preceded it, and projects children recursively under the root block; Rune mirrors those visible semantics with a recursive `SubCall` tree on the tool item. Two Web behaviors are not ported and are recorded rather than faked: per-sub-call expandable argument and result blocks (Rune rows carry the name, argument summary, status, duration, result preview line, and error text) and the synthesized interrupted-result rewrite at step close (an unsettled sub-call stays Running in Rune, matching its root-tool behavior).

| Slice | Verdict | Evidence |
| --- | --- | --- |
| F5 reducer fold | Landed | `model/ptc.rs` attaches starts under `parentCallId` (root or nested), settles in place preserving the start time, creates settled rows for settle-only dispatches, and drops orphan roots, unknown parents, duplicate starts, and self-edges. Five tests cover nesting with durations, error identity, nested dispatch, orphan/duplicate tolerance, and the full fixture fold through the reducer. |
| F6 card rendering | Landed; row 15 Yes | Tool cards show duration and a sub-call count in the header; the expanded body lists recursive sub-call rows with status color, argument summary, duration, result preview, and error. Scene `ptc` (read settled, bash failed, nested run_code with a grep sub-call) plus a re-rendered `tool-diff`; the tool-diff scene moved to the extra registry for line-cap relief in scenes.rs. |

Verification measured at this slice's end: cargo test 403 passed / 6 ignored (398 at slice #21 end; the five additions are the PTC fold tests), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (0/0; catalog 1,172 keys per locale), check_a11y.py passes (0/0), check_line_cap.py passes (max app/workspace.rs 800/800 across 161 files), check_parity.py passes at 108 Yes / 11 Partial / 1 No after the row flip, headless scenes ptc and tool-diff rendered, git diff --check clean.

## Phase F-prep evidence: closure pack 1, slice #102 GitLab readiness (2026-12-09)

Definition recorded for row 102: subprocess forge readiness parity — typed auth-status readiness and terminal sign-in for both forge CLIs, with the forge kind decided from the git remote host. Full forge-provider bundle parity (mounting the experimental forge providers in the sdk profile) remains explicitly out, per the earlier recorded decision; the pull-request list remains GitHub-only, and a known-GitLab repository shows the not-listed merge-request state instead of running `gh`. No `glab` binary exists in this environment, so the GitLab parser is fixture-verified against the CLI's documented summary shape (`Logged in to <host> as <user>`), mirroring the `gh` parser's stream-tolerant structure; live `glab` probing is the residual verification gap.

| Slice | Verdict | Evidence |
| --- | --- | --- |
| F7 forge module | Landed | `src/forge.rs` carries `ForgeKind` (GitHub/GitLab by gitlab naming in the host), the kind-aware `ForgeReadiness` with badge labels, host parsing moved from review.rs, the moved `gh` parser, the new `glab` parser (ready with and without a named user, unauthenticated on not-logged-in and no-credentials outputs, unavailable with first-line reason and silent-output fallback), and the pure sign-in command builder. Five tests cover host forms, kind detection, both parsers, and sign-in commands; the prior gh parser and host tests moved with their code. |
| F8 probing, sign-in, and tab states | Landed; row 102 Yes under the recorded definition | Probing and sign-in moved to `app/forge.rs` (relieving panels.rs and workspace.rs): the worker resolves the remote host, picks `gh` or `glab` by kind, and lands the typed readiness; sign-in spawns the kind's login command in a terminal with the matching completion notice. The Pull requests tab shows the kind's badge and sign-in button (`GitLab sign-in` on a GitLab readiness), and loading the list on a known-GitLab repository records the merge-requests-not-listed error without running `gh`. Scene `review-prs-gitlab` (badge, sign-in button, not-listed state) plus re-rendered `review-prs` and `review-prs-signin`. |

Verification measured at this slice's end: cargo test 406 passed / 6 ignored (403 at slice #15 end; additions are the kind-detection, glab parser, and sign-in command tests, with the gh parser and host tests moved rather than duplicated), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (0/0; catalog 1,175 keys per locale), check_a11y.py passes (0/0), check_line_cap.py passes (max host_state.rs 800/800 across 163 files), check_parity.py passes at 109 Yes / 10 Partial / 1 No after the row flip, headless scenes review-prs-gitlab, review-prs, and review-prs-signin rendered, git diff --check clean. No GUI was launched; the only subprocesses run by tests were none (parser fixtures only).

## Phase F-prep evidence: closure pack 2 (2026-12-09)

Baseline verified live at dispatch start: parity 109 Yes / 10 Partial / 1 No, tree clean. Order executed: item 2 (missing remotes), item 1 (speech), item 3 (host projections), item 4 (contention proof). Counts at pack end: 110 Yes / 9 Partial / 1 No (row 8 flips; rows 111, 116, 119, and 32 stay Partial with the walls below). No commit hashes are recorded in this section by pack instruction.

| Item | Verdict | Evidence |
| --- | --- | --- |
| #116 connectors authorize/cancel/sign-out | Landed (remote) | `mcpManager.startAuthorization`, `cancelAuthorization`, and `signOut` now carry `@Remote` beside the existing restart/probe/watch remotes. The methods are plain service operations (start returns the attempt view; cancel ignores stale attempts; sign-out fences configuration changes before deleting the local grant), so no signature changed. Rune maps `connectors/authorize` to a shaped `mcpManager/startAuthorization` call whose result reshapes `authorizationUrl`/`lastError` onto the SDK `url`/`error` fields the connector-auth dialog already renders (the URL is shown in that dialog, as before; no new opening behavior), plus unary cancel and sign-out mappings. Endpoint classification added as owner-only. Existing manager and OAuth suites pass unchanged. |
| #116 presets composition and set-default | Landed (remote) | `agentPresets/composition` remote returns the registry composition inventory (one preset when named, `agent-preset/not-found` for an undeclared identity); composition types are re-exported from the registry's public `./types` subpath so Typert generation accepts them as boundary types. `agentPresets/setDefault` resolves the identity first (unknown or broken presets fail before any write), then writes `selectedDefault` through the settings service with revision fencing — the same write the SDK server method makes through the settings controller, which delegates to that service; the registry calls the service directly because a project reference to the settings-controller package would close a cycle in the build graph. Rune maps composition with a shaping pass that renames numeric fiber states to the SDK wire names and wraps the rows as `{presets}`, and set-default through the existing preset-selection shape, forwarding `expectedRevision` when the caller supplied one. Host tests cover the composition filter and rejection plus the fenced default write against a stub settings service. |
| #116 session/working-directory/set | Landed (remote) | New `session/workingDirectorySet` remote in the session controller: it resolves the live Agent through the controller's existing resume path, then delegates to the working-directory service (`ctx.workingDirectory.set`), answering the committed absolute directory; a missing service answers the typed `session/working-directory-unavailable` code. The working-directory service itself stays a plain in-process service (its methods take Agent values, not wire identities), so the session controller is the correct remote owner. Host tests cover the delegation and the unavailable refusal. Rune maps the SDK method onto the `{request}`-wrapped endpoint. |
| #116 skills/list cwd form | Landed (adaptation) | The gateway `skills/list` remote is session-scoped and derives cwd host-side (recorded working directory, then session header cwd, then the deployment default). Rune's remote backend now tracks the active remote session (set on resume, prompt, and command plans) and the mapping fills the session form from it, ignoring the local cwd param in remote mode; with no active session the method stays typed-unsupported. Pure mapping tests cover both branches. Local mode is unchanged. |
| #111 speech provider inventory | Mounted; row stays Partial | In-repo providers inventoried first: the DeepSeek cloud recognizer (account sign-in first, then API key, through `deepseekAuth`; typed `sign-in-required` with neither), the local SenseVoice recognizer (credential-free; downloads verified ONNX models on prepare, no account needed), the `speechToText` registry (auto order `[deepseek-asr, sensevoice-local]`), and the `speech` Remote controller (catalog/follow/configure/prepare/cancelPreparation/transcribe with 4 MiB / 120 s intake limits). The sdk-rune patch now mounts the registry, both providers, and the controller in single service rows mirroring the Web voice-input bundle (its Web client row is omitted: Rune's mic control is native). Mounting drags no unrelated surface: provider registration is inert until prepare/transcribe. |
| #111 speech wire and Rune flow | Landed; live proof is the wall | SDK wire added end to end mirroring the product-analytics slice: protocol types and methods (`speech/transcribe`, `speech/catalog`, `speech/configure`, `speech/prepare`, `speech/cancel-preparation`), server delegation to the mounted controller with malformed-params rejection before service access (the wire carries no cancellation channel, so the controller receives a never-aborting signal), TypeScript pass-throughs, and Python models plus methods. Server spec proves delegation, catalog projection (including downloading steps), validation, and the unmounted/initialization gates against a stub controller. Rune sends the captured WAV as canonical base64 through the bridge and inserts the returned transcript into the composer draft only, guarded to the session the transcription started from; empty transcripts surface the typed Empty kind, failures the typed Unavailable kind with the existing unavailable copy, and neither touches the draft. The mic-denied scene re-renders byte-identical. The row stays Partial because no live provider was exercised: SenseVoice's first-use model download and the owner-held DeepSeek credential are the two live paths, and the closing action is recorded in the parity row note. |
| #8 host-shared read records | Landed; row 8 Yes | The Host surface already existed: the `sessionStatus` service (`sessionStatus/mark` unary, `sessionStatus/follow` stream with baseline-then-changed frames) mounted only in the Web profile. Closure pack 2 mounts it in the sdk-rune patch and adds the SDK wire (`session-status/list` reads the follow baseline's first frame in-process and closes the stream; `session-status/mark` forwards the validated action), with TypeScript and Python pass-throughs and a server spec proving mark-then-list visibility through one stubbed service (the cross-client property at the Host boundary). Rune fetches records on its host-state refresh cycle, overlays them on the local cache (manual mark follows the Host; read-through records advance the local read time to the session's modification time), caches completed turns, and pushes its own marks (session-menu toggle writes unread/read; opening a session acknowledges through the last known completed turn). Recorded divergences: sync is refresh-based rather than a live follow subscription, and the failed sidebar dot remains live-run-status driven. Overlay logic is unit-tested pure-layer; the bridge handler is exercised by the mapping tests and type checks. |
| #32 context occupancy meter | Stays Partial (named missing delivery) | The Host projection exists and is exact: the token-meter `contextPressure` projection (provider-reported pressure tokens = uncached input plus cache reads/writes of the most recent request, `projectedTokens` repricing the delta since, paired with the newest route `contextWindow`; deliberately summary-excluded). It is not delivered to Rune today: gateway follow snapshot projections are opt-in (`usingObservation` projection flag) and Rune's follow open requests address/activate/assistantStream only, and the local SDK resume snapshot has no projection parse path in Rune. Cumulative usage totals Rune already folds cannot reproduce the figure (they sum every request and ignore cache buckets), so no meter was fabricated from them. Named remainder: request snapshot projections at follow/resume, parse `contextPressure` into the session model, and render the composer meter with its scene. |
| #119 contention live proof | Not runnable; stays Partial | Credential availability was checked without reading values: `DEEPSEEK_API_KEY` is unset in the environment and no root `.env` exists in this worktree or the main checkout, so no credentialed fixture host can raise an approval waterfall; the main checkout's built tree is present but a host without a credential cannot run the model tool the fixture needs. Running the ignored contention test confirms the designed skip (`DSH_RUNE_TEST_WEB_ORIGIN`/`DSH_RUNE_TEST_WEB_TOKEN` unset) rather than a proof. Exact prerequisites to close: a DeepSeek credential available to a fixture `DSH_HOME` (account sign-in or API key), two manually started `dsh web` hosts on that home with their printed origins/tokens exported as `DSH_RUNE_TEST_WEB_ORIGIN`/`_TOKEN` (and `_2` for the lock test), then the both-orders contention run plus the kill-mux-mid-waterfall reconnect/replay check. No secrets were printed and no `.env` was created. |

Final degraded-remote list in remote mode after this pack (the parity row 116 note carries the same list): `session/working-directory/get` (no Rune caller; workspace comes from session summaries), `skills/get` in cwd form (skill bodies are local-SDK-only by design; the gateway skills namespace is list-only), and the live `speech/follow` / `sessionStatus/follow` streams as continuous subscriptions (snapshot equivalents mapped: `speech/catalog`, refresh-based `session-status/list`). Everything else degraded at Phase B (`session/working-directory/set`, `presets/set-default`, `presets/composition`, `connectors/authorize`, `connectors/cancel-authorization`, `connectors/sign-out`, cwd-form `skills/list`) now maps to a live gateway remote.

Verification measured at pack end: host vitest — sdk-server (all specs), mcp-manager (all specs), and session-controller controller spec 662 passed across 39 files; preset-registry, liveshare viewer-access-policy, sdk speech-status (8), and sdk-client specs 188 passed across 4 files (client spec 96, up from 94); Python test_client.py 37 passed. Targeted `tsc -b` clean for protocol, server, client, mcp-manager, preset-registry, and session-controller after adding the registry's public types re-export and the server's project references to the session-status host face and the speech packages; Typert generation wrote 53 artifacts and the liveshare endpoint-classification compile passes against the regenerated tables (new endpoints classified owner-only). `build:artifacts` host gates passed; its desktop-bundle gate is blocked by this worktree's symlinked `node_modules` (pnpm run-state refusal, an environment property reproduced independently of this pack), and the client compiler gate was run directly and is clean. `build:check` fails identically on the clean tree (pre-existing exact-optional-property errors in the jobs and schedule spec harnesses, verified by stash-and-rerun), so it is not attributed to this pack. Rune: cargo test 411 passed / 6 ignored (406 at closure pack 1 end; additions are the three remote-mapping pack tests, the transcript-insertion test, and the host-record overlay test, with the renamed voice bridge test otherwise unchanged), cargo clippy --all-targets -- -D warnings clean after collapsing one clippy-flagged shape in each new Rust block, check_i18n.py passes (0/0; no new user-visible strings — the speech failure path reuses the existing unavailable copy), check_a11y.py passes (0/0), check_line_cap.py passes (max host_state.rs 800/800 across 163 files), check_parity.py passes at 110 Yes / 9 Partial / 1 No, verify-cordis-config passes (449 config files, including the new sdk-rune patch rows), headless mic-denied scene re-rendered byte-identical, and the ignored contention fixture run captured its designed skip line. No GUI was launched; fixture servers were not started (no credential), and the only subprocesses were test runners.

## Phase F-prep evidence: closure pack 3 (2026-12-09)

Pack order A (#32 meter) then B (#116 residuals) then C (#10 share evaluation). Counts at pack end: 112 Yes / 7 Partial / 1 No (rows 32 and 116 flip; row 10 stays Partial at the owner prerequisites below). No commit hashes are recorded in this section by pack instruction.

| Item | Verdict | Evidence |
| --- | --- | --- |
| #32 local delivery | Landed (real producer values) | New SDK wire `session/context-pressure` (protocol types, server method, TypeScript and Python pass-throughs) reads the Host token-meter `contextPressure` projection snapshot for the open Session and returns its pressure/projected/window fields whole. The server spec mounts the real token-meter producer, folds a usage sample (100 uncached + 20 cache-read + 5 cache-write, 4,000 output) plus a 64,000 route window into a resumed session, and proves the wire answers 125/125/64000 — output excluded, projection included. Empty sessions answer an empty result; malformed ids reject before session access; unopened and uninitialized calls refuse typed errors. |
| #32 remote delivery | Landed (same snapshot, unary) | Gateway follow snapshots already carry projection values, but Rune discards them; the snapshot-equivalent unary `session/projections` returns the same host snapshot for live and cold sessions. Rune maps the bridge method onto that unary and shapes `values.contextPressure` into the SDK result (mapping tests cover the shaped and null cases). The composer meter then consumes one parse path for both backends, so both delivery paths are proven against real producer values (server spec locally; gateway snapshot read remotely). |
| #32 Rune meter | Landed; row 32 Yes | Rune fetches pressure on its existing refresh cadence (panel host-state refresh, session-status transitions, session open) behind an in-flight guard — no new polling loop. The pure parser/occupancy fold mirrors Web (projected preferred over pressure, percent clamped, nothing rendered until used+window exist, summary-excluded semantics preserved because the projection itself is). The composer chip shows percent plus ~projected/window tokens, percent-only when narrow, warning/danger bands at 75/90 percent, with a localized accessibility label in en+zh. Scenes `compaction` (27% mid-window) and `context-meter` (92% near-limit) render with the meter visible. |
| #116 skills/get | Landed (remote) | New session-scoped `skills/get` remote on the skill catalog service, sharing the list view derivation (recorded working directory, header cwd, deployment default; live-agent ensure; preset standing scope): it returns the winning definition body plus inventory fields and withholds path and resource base, matching the local SDK withholding. Host spec proves the body mapping (path/base present in the fixture definition, absent on the wire), the unknown-name null, and the classified loading failure. Rune maps cwd-form `skills/get` like list against the active remote session (typed-unsupported with none). The endpoint is classified reader-session-read in the liveshare table and named in the viewer policy roles, with the policy spec expectations updated. |
| #116 session/working-directory/get | Landed (remote; mapping completeness) | New `session/workingDirectoryGet` remote mirroring set: resolve the Agent, then the working-directory service `ensure` (recovering a missing directory to its origin), with the same typed unavailable refusal. Host tests cover delegation and refusal. Rune maps the bridge method; no Rune caller exists today (workspace comes from session summaries), recorded as completeness only. |
| #116 live follow streams | Snapshot-equivalent (recorded rationale); row 116 Yes | Assessment from Rune's actual call sites: the mic flow is capture-then-transcribe over the unary speech wire and never reads `speech/catalog` or follows preparation, so no shipped feature waits on `speech/follow`; reading records sync refresh-based over the mapped `session-status/list` snapshot (already the recorded row 8 divergence). Neither stream is a Rune bridge method, so nothing is silently degraded — unsupported stays typed where a caller exists (skills forms without an active remote session). Final degraded list in remote mode is therefore empty apart from these two recorded equivalences. |
| #10 share evaluation | Path (b): stays Partial, prerequisites named | Evidence: the liveshare bundle serves owner-only `liveshareShares/*` remotes (create/list/stop/relay/setRelay/identity/probes) and Web's Share dialog drives them, but shipped profiles do not include the liveshare layer (opt-in profile bundle), and share creation hard-refuses without a saved Relay address (`relay-url-required`, no deployment default) and a verified owner credential (`owner-login-required`), obtainable only through the Web dialog's browser sign-in flow over same-origin routes Rune does not drive. Locally the sdk profile mounts no liveshare host and the release SDK server cannot peer-depend on the experimental liveshare package. Exact prerequisites to close are recorded in the row 10 note (mount the bundle on the serving profile, provision and save a Relay address, complete owner sign-in once per Relay); no share link was fabricated and no dialog was stubbed. |

Verification measured at pack end: host vitest — sdk-server context-pressure (5) and speech-status (8), sdk-client (97, up from 96), session-controller session-skills (16) and controller (12), liveshare viewer-access-policy (45): 183 passed across 6 files. Python test_client.py 37 passed (new method asserted inside the existing forwarded-params flow). Targeted `tsc -b` clean for sdk protocol/server/client, session-controller, and liveshare after regenerating Typert artifacts (53 packages) for the two new endpoints. Rune: cargo test 415 passed / 6 ignored (411 at closure pack 2 end; additions are the context-meter parser/occupancy tests, with mapping assertions folded into existing tests), cargo clippy --all-targets -- -D warnings clean, check_i18n.py passes (0/0; two new keys per locale), check_a11y.py passes (0/0), check_line_cap.py passes (max host_state.rs 800/800 across 164 files), check_parity.py passes at 112 Yes / 7 Partial / 1 No, linked scene PNG references resolve (75 references, 0 missing; compaction and context-meter scenes rendered headless at 2560x1640), and git diff --check is clean. No GUI was launched; no fixture servers were started; the only subprocesses were test runners and headless scene renders.
## Phase F final audit evidence (2026-12-09)

Final audit only: no new features and no behavior changes in this phase.
Every one of the 120 parity rows was rechecked against live code at the
branch tip: the named symbol or file in `apps/rune/src`, the Rust test
functions covering it, the scene registration in `src/entry/scenes.rs`
(with `scenes_extra.rs` and `scenes_phase_e.rs`), the committed PNGs in
`docs/`, and the README image references. Live counts before corrections:
112 Yes / 7 Partial / 1 No across 120 rows (`check_parity.py` output;
the English README matched, the Chinese README still said 110 / 9 / 1).
No row changed status in this phase: no row was found dishonestly Yes,
so nothing was downgraded. The corrections below are docs-only, each
where a statement was wrong against live evidence.

### Discrepancies found and corrected

| # | Wrong statement | Correction | Evidence |
| --- | --- | --- | --- |
| F-1 | Chinese README parity counts said 110 Yes / 9 Partial / 1 No. | Corrected to 112 / 7 / 1. The parity checker only validates the English README counts line, so the Chinese line drifted unnoticed when the last two rows flipped. | `check_parity.py` recomputes 112 / 7 / 1 from `parity.md`. |
| F-2 | Catalog size stated as 1,156 keys per locale (parity row 38 note; both README Limits sections). | Corrected to 1,177 keys per locale. | Live count of `locales/app/en.json` and `locales/app/zh.json` (1,177 keys each), plus the identical-key-set catalog test. |
| F-3 | Row 78 remainder said the work needs plugin-manager host protocol work, and both README plugin bullets said the missing actions are blocked on host protocol. | Corrected: the Host Remote surface exists; the deferred part is SDK exposure (see the row 78 verdict below). | PluginManager Remote methods and the Web manager-store calls cited there; the SDK protocol and server plugin methods searched beside them. |
| F-4 | Row 107 runbook said to set `DSH_RUNE_UPDATE_URL` at build time. | Corrected to the environment Rune runs in, read at startup. | `UpdateClient::default` in `update_client.rs` reads the variable from the process environment. |
| F-5 | Both README Limits remote-host bullets said preset defaults/composition, connector OAuth, cwd-scoped skills, and working-directory changes answer as unavailable in remote mode. | Corrected: those methods now run over the gateway; the recorded remote remainders are the two snapshot-equivalent follow streams, private-CA hosts, pairing dying on host restart, and local terminal/workspace panels. | Closure-pack remote mappings and their mapping tests in `runtime/remote/mapping.rs`. |
| F-6 | Both README Limits schedule bullets said creation goes through schedule tools or a template prompt. | Corrected: creation uses the Automation New task structured dialog (`schedule/create`) or the in-session schedule tools. | The schedule-create dialog builders and tests, and the `schedule-create` scene. |
| F-7 | The forge Limits bullet named GitLab readiness as remaining work; the Chinese terminal bullet still said single-color rendering with no per-cell colors, and its inspector bullet omitted browser rendering. | Corrected in both languages: GitHub and GitLab readiness/sign-in ship; merge-request listing and forge-provider mounting remain. The Chinese terminal and inspector bullets now mirror the English per-cell-color and Render-in-browser text. | Forge parser/sign-in tests and scenes; terminal color-run test; row 47 definition below. |
| F-8 | The Web parity summary table named landed work as Next (keyboard shortcut customization, per-cell terminal colors, connector catalog, remote connection), and the closing paragraph named the connector catalog as next work. | Corrected in both languages: those Next cells are now dashes with the landed surface named in the current column, and the catalog clause left the closing sentence. | Rows 64, 56, 83, and 116 are Yes with the tests and scenes listed per family below. |

### Per-family summary

| Family | Rows (Yes / Partial / No) | Verification |
| --- | --- | --- |
| Sessions and conversation (rows 1-41 incl. 5a) | 42 rows: 40 Yes, 2 Partial (#10, #40), 0 No | History load/scan tests and the session-menu and session-tabs scenes cover create/resume/replay/tabs/rename/fork/archive/pin/export and the log viewer (1-7, 9, 34); export tests cover archive download (9). Host-record overlay tests and the `sidebar-unread` scene cover unread/activity dots (8). Provisional-stream tests with the `streaming` and `working` scenes cover live streaming (11); the `markdown` scene covers tables and highlighting (12); the timeline copy-reply and copy-code actions cover copy (13); the reasoning show/hide fold covers disclosure (14); the PTC fold tests with the `ptc` and `tool-diff` scenes cover the tool tree (15); approval/question mapping tests with the `approval` and `question` scenes cover approvals and structured questions (16, 17); plan scenes and the submitted-plan test cover plan cards (18); goal-bar tests and scene cover goals (19); the todo fold test and `todos` scene cover todos (20); jobs overlay, kill, and output tests with the `jobs` scene cover background jobs (21); subagent environment rows that open session windows plus the trajectory upsert test cover the subagent catalog and the team board (22, 23); the workflow fold test and scene cover workflow runs (24); deliverables attribution tests and scene cover changed-file cards (25); reference pill tests and scenes cover `@` mentions (26); staging, paste, and drop tests with the attach scenes cover attachments (27); the `commands` scene and slash test cover slash commands (28); `edit_prompt_at` and `regenerate_turn_at` cover message edit and regenerate (29); the `feedback` scene covers the feedback dialog (30); queued-prompt edit actions and the `queued` scene cover queue editing (31); compaction fold tests with the `compaction` and `context-meter` scenes cover compaction and the meter (32); trajectory usage tests cover token/time/cache statistics (33); per-session draft sync/restore covers draft persistence (35); the notification decision tests cover notifications (36) and the sound-plan test covers sounds (37); catalog parity and language-row tests with the `settings-zh` and `chat-zh` scenes cover language switching (38); the `light` scene and theme-default tests cover themes (39); the inspector presentation test with the narrow and overlay scenes covers responsive layouts (41). |
| Navigation and workspace (rows 42-64) | 23 rows: 22 Yes, 0 Partial, 1 No (#60) | Workspace store tests and the `workspaces` scene cover the picker, counts, add/rename/remove, and the default marker (42-44); workspace scan/preview tests with the inspector and file-editor scenes cover the tree, previews, and editing (45, 46, 48, 61); the render-source tests cover row 47 under its recorded definition (below); upload-conflict and copy tests cover upload/download and file actions incl. save-original (49, 51); drop-classification tests and the `file-drop` scene cover drag and drop (50); zenity directory-picker call sites in the app layer cover the native picker (52); deep-link and file-open paths cover opening files and directories in app (53); terminal parser/PTY tests with the `terminal` and `terminal-tabs` scenes cover the sidebar terminal, multiple tabs, colors/copy/scrollback, and terminal settings (54-57); the inspector resize handle and presentation test cover docking/resizing and the floating panel (58, 59); the browser pane code (`ui/browser.rs`, browser host ensure/navigate in the app layer) plus the committed `browser.png` cover browser tabs (62) — note the browser pane has no registered headless scene, the PNG is a live-window capture from its landing slice; the sidebar grouping test covers left-session tree grouping (63); keymap tests and the `settings-shortcuts` scene cover shortcut customization (64). |
| Settings and configuration (rows 65-89) | 25 rows: 23 Yes, 2 Partial (#78, #82), 0 No | General-namespace tests (`settings_form/general.rs`) and the settings scenes cover row 65 under its scoped definition (below); describe/reset tests and the `settings-config` scene cover plugin forms (66); model-route tests and the `settings-models` scene cover provider/model configuration (67); the credentials describe/parse path and the committed `credentials.png` cover API keys (68); account parse tests, the account scenes, and the balance/top-up links in the account settings page cover sign-in/out, billing links, and account notifications (69-71); permission option tests and the `settings-permissions` scene cover permission defaults (72); generated namespace forms cover agent-loop, shell, subagent, web-search, and session-log-upload settings (73-77; row 89 telemetry preference sits in the same settings surface behind the analytics gate tests); retry/confirmation plugin-dialog tests and the install-plugin scenes cover the landed half of row 78 (remainder below); version/update-check paths and the `settings-runtime-update` scene cover plugin versions and the in-product update check (79, 88); market parse tests and the discover scenes cover market discovery (80); recommendation-details tests and the action-card scenes cover recommendations (81); the personalized-page trigger verbs cover the landed half of row 82 (remainder below); the official-catalog parse test and scene cover the connector catalog (83); connector replace/remove/enable tests and the form-edit scene cover custom connectors (84); authorize/cancel/sign-out mapping tests and the connector-auth scene cover connector accounts (85); skill filter/detail tests with the skills scenes cover row 86 under its recorded definition (below); the first-run onboarding card and its dismiss action cover welcome notices (87). |
| Agents, automation, and review (rows 90-102) | 13 rows: 13 Yes, 0 Partial, 0 No | The model scenes cover the route picker (90); preset roster, selection/default, and composition are covered by the preset wire call sites (`presets/set-default`, `presets/composition`), the preset document/composition parser test, the profile composition rows, and the `presets`/`extensions-preset` scenes (91-93); subagent model-selection tests and validation cover subagent model controls (94); schedule parse tests cover the inventory (95); the timing/target builders (`builds_every_timing_kind` and friends) and the `schedule-create` scene cover create-with-templates (96); Host scheduler edit paths plus the automation scene cover edit/pause/delete (97); the schedule-changed mapping and schedule-delivery notification tests cover reminders (98); review counting/hunk tests and the `changes` scenes cover local review (99); hunk splice and app-layer tests with the `changes-reverted`/`changes-confirm` scenes cover row 100 under its recorded definition (below); the pull-request scenes (`review-prs`, `pr-diff`, `pr-review`, `pr-inline`, plus their committed PNG variants) cover GitHub PR review (101); forge host/parser/sign-in tests with the `review-prs-signin` and `review-prs-gitlab` scenes cover row 102 under its recorded subprocess definition (below). |
| Desktop shell and platform (rows 103-114) | 12 rows: 10 Yes, 2 Partial (#107, #111), 0 No | Window/tray/quit code in `entry.rs` with the quit-confirmation and fixed-key tests cover the native window lifecycle, close-to-tray, and quit confirmation (103-105); the `about` scene covers the about panel (106); update-client feed/verify/replace tests cover the landed client behind row 107 (remainder below); the CLI-command install action covers install/repair (108); deep-link parsing/routing tests cover `dsh://` links (109); the embedded browser host covers the platform browser (110, same evidence as row 62); voice capture/encode/transcribe tests cover the landed mic flow behind row 111 (remainder below); diagnostics redaction tests and the `diagnostics` scene cover DevTools-equivalent tooling (112); tray install plus the notification transport cover tray/OS notifications (113); the separate-process session window spawn covers multi-window (114). |
| Cross-cutting (rows 115-119) | 5 rows: 4 Yes, 1 Partial (#119), 0 No | The analytics coverage test accounts for all 25 ProductEventMap entries (9 wired at Rune action points, 16 excluded with rationale) behind the policy-gate tests (115); remote-profile store tests and the remote mapping suites (incl. the closure-pack method mappings) plus the live fixture suite cover remote connection under the recorded snapshot equivalences (116, below); the a11y checker at zero findings plus the focus-roving tests cover accessibility (117); the locked keyboard-map enumeration test plus the roving tests cover full keyboard navigation (118); writer-held detection/mapping tests and the live fan-out fixture cover session lock handling behind row 119 (remainder below). |

Every row flipped to Yes during the program was re-examined individually
against behavior, tests, scenes, and docs (the preset rows 92-94, the
Phase C closures, the Phase D closures, the Phase E closures, and
closure packs 1-3). Each flip's named tests and scenes are present in
the live tree and green in the battery below; no flipped row was found
to overclaim, so no status was downgraded. Rows that were already Yes
before the program were spot-verified by symbol search (the browser
rows 62/110, billing links row 70, onboarding row 87, drafts row 35,
floating panel row 59, copy row 13, reasoning row 14, grouping row 63,
picker row 52, multi-window row 114, message edit/regenerate row 29).

### Row 78 verdict: the Host surface exists; SDK exposure is deferred

The earlier remainder text ("needs plugin-manager host protocol work")
is wrong. Searched live evidence: the plugin manager service in
`packages/boot/plugin-manager/src/index.ts` is a Remote service whose
`@Remote` methods include `inspect` (spec checking, with an abort
signal), `installBundle` (options carry a caller request id, registry,
approved builds, and save-exact), `waitForInstall` (recovery of an
unconfirmed or lost install by request id), and `cancelInstall`;
progress is announced through the `plugin-manager/install-state` host
event, and pending builds return on the install result for approve-and-
retry. The Web manager store in
`packages/client/ui-plugin-manager/src/client/manager-store.ts` drives
exactly that surface (inspect, then install, then wait/cancel/recover,
then approve-builds-and-retry). On the SDK side, searched live: the
protocol plugin methods are only list, set-enabled, bundles, install,
remove, and set-bundle-enabled, the install params carry spec and
enabled only, the server install method forwards only the enabled flag,
and neither inspect/wait/cancel nor install-progress forwarding exists
anywhere in the SDK protocol, server, or clients. Rune's remote mapping
likewise reaches only the enabled option of `pluginManager/installBundle`.
Verdict: surface exists on the Host; the remainder is an SDK exposure
slice (wire + server + both clients, then the Rune dialog), which is
feasible follow-up work — on the remote path the endpoints are already
classified owner-only, so no new gateway surface is needed there. The
parity row 78 note and both README plugin bullets now say this.

### Remaining Partial/No rows, re-verified with exact unblocking actions

| Row | Status | Still accurate? | Exact unblocking action |
| --- | --- | --- | --- |
| 10 Share link (Partial) | Partial | Yes — accurate | Owner/deployment action: mount the liveshare bundle on the serving profile (local sdk profile or the remote host profile, with owner state under the harness home), provision and save a Relay address, and complete the owner sign-in once per Relay (only the Web dialog's browser flow obtains that credential). Then the Rune slice is the SDK shares wire plus gateway remote mapping plus a Share dialog. Evidence: no liveshare entry in the sdk-app patch or the sdk-rune patch (searched), and share creation hard-refuses with the relay-address-required and owner-login-required errors in the liveshare host. |
| 40 Custom palette/density (Partial, matches Web/Desktop Partial) | Partial | Yes — accurate | No Rune-only action closes it: Rune already has accent presets and per-role font size/family; a search finds no density setting and no custom palette editor. Closing needs the Web/Desktop surfaces to gain custom palette + density first (the row is Partial there too). |
| 60 Split/dock customization (No) | No | Yes — accurate | Owner decision first: choose between porting a dock framework (dockkit-style) and keeping the fixed layout with more presets; then a layout wave. Evidence: no dockkit or layout-customization code in `apps/rune/src` (searched); the inspector dock/overlay presentation is fixed responsive behavior, not user layout customization. |
| 82 Plugin-built pages (Partial) | Partial | Yes — accurate | Stays Partial under the recorded definition: the trigger verbs landed (`page_payload` create/cancel/undo/restore through action-cards/act, with its shaping test and the action-card-catalog scene), but native in-Rune rendering of plugin page slots has no host — the only slot code in `ui/` is the trigger card's placement choices. Native rendering is impossible on this headless native surface; a stricter reading would need embedding Web slot rendering in the browser pane, a product decision, not a slice. |
| 107 Auto-update (Partial) | Partial | Yes — accurate (runbook wording corrected, F-4) | Owner action per the row 107 runbook: choose a feed origin (COS bucket or GitHub Releases), set `DSH_RUNE_UPDATE_URL` in Rune's environment, provision publish credentials owner-side, publish binary-then-feed, purge the CDN feed path, and verify check/install/restart on a clean machine. Signing-key custody decides whether signed updates are required before any origin goes live. The client itself is complete and tested (feed parse, verify, atomic replace, restart-with-session, loopback fixture). |
| 111 Microphone (Partial) | Partial | Yes — accurate | Owner action: prepare the credential-free SenseVoice recognizer once in a Rune home (first-use model download) or provision a DeepSeek credential (owner sign-in or API key in the profile home), then complete one mic-to-draft transcription. The wire, mounts, capture, and stub-proved transcription flow are landed; no live provider path was exercised in this environment (no credential present, no model downloaded). |
| 119 Session lock (Partial) | Partial | Yes — accurate | Operator action: give a fixture `DSH_HOME` a DeepSeek credential, start two `dsh web` hosts on that home, export `DSH_RUNE_TEST_WEB_ORIGIN`/`_TOKEN` (and the `_2` pair), then run the ignored contention suite: the both-orders approval-waterfall race plus the kill-mux-mid-waterfall reconnect/replay check. Writer-held mapping and first-answer-wins are implemented and unit/fixture-tested; only the credentialed live proof is missing. |

### Scoped-definition rows, rechecked

- Row 65 (General settings) stays Yes under the scoped definition:
  language switching (row 38), shortcuts (row 64), and permission
  defaults (row 72) keep their own rows and are not re-claimed here.
  Row 38 flipping to Yes during the program does not break the
  definition — the General surface still does not claim the language
  switch as General content; the catalog-size figure in the row 38
  note was corrected (F-2).
- Row 86 (skills) stays Yes under the recorded definition: inventory
  plus client-side search plus the detail view over `skills/get`;
  management has no Host enable/disable referent, so there is nothing
  further to claim.
- Row 102 (forge) stays Yes under the recorded subprocess definition:
  typed `gh`/`glab` readiness for the remote host plus terminal
  sign-in. Merge-request listing for GitLab repositories and mounting
  the experimental forge providers are the named remainders if a
  stricter reading is required later; the README forge bullet now
  says the same (F-7).
- Row 100 (hunk apply/revert) stays Yes under the recorded Rune-native
  guarded definition (exactly-one-occurrence splice, refusal without
  writing, confirmation dialog, atomic workspace write); Web's hunk
  controls were not found in current Web code, so the definition is
  the Rune contract rather than a Web port.
- Row 47 (documents) stays Yes under the recorded browser-render
  definition: `file://` tabs rooted at the workspace for PDF/HTML/
  image, worker-thread PDF conversion for Office, extracted-text
  inspector preview as fallback. An inline rendered pane inside the
  inspector remains the named stricter reading.
- Row 116 (remote) stays Yes with the recorded snapshot-equivalence
  list: the `speech/follow` and `sessionStatus/follow` live streams
  have snapshot-equivalent reads and recorded rationale (no shipped
  Rune feature waits on either stream); private-CA hosts unsupported
  and pairing dying on host restart remain recorded limits. The final
  degraded-remote list is otherwise empty.

### Verification measured in this audit

- `check_parity.py`: 112 Yes / 7 Partial / 1 No across 120 rows; the
  English README counts match (the Chinese README counts were
  corrected to match, F-1).
- `check_line_cap.py`: passes, 164 files, max `host_state.rs` at
  800/800.
- `cargo test --manifest-path apps/rune/Cargo.toml`: 415 passed,
  0 failed, 6 ignored.
- `cargo clippy --all-targets -- -D warnings`: clean (exit 0).
- `check_i18n.py`: 0 files, 0 literals. `check_a11y.py`: 0 violations,
  0 tab warnings, 0 exceptions.
- Scenes: 94 registered (`--list-scenes`); all 94 rendered headlessly
  to a temp directory (`--scene <n> --snap <tmp> --size 1280x820
  --scale 2 --theme dark --settle`), 0 failures. README image
  references resolve: English 65 references (64 unique), Chinese 64
  references (63 unique), 0 missing in either. 94 committed PNGs in
  `docs/`; file stems are variant names (theme and capture variants),
  not a strict 1:1 scene mapping. No committed PNG was overwritten.
- Vitest, targeted at every package the program touched (touched-file
  discovery from the Phase A program base, grouped by package):
  sdk/server 9 files / 145 tests, sdk/client 1 / 97, sdk/protocol
  transport 1 / 20, session-controller 2 / 28, agent-preset-registry
  1 / 39, mcp-manager 3 / 117, liveshare viewer-access-policy 1 / 45,
  cli preset-composition + sdk parity 2 / 10 — 20 files, 501 tests,
  all passing. The speech, token-meter, and session-status Host
  packages were not touched as packages (mounts only, via the sdk-rune
  patch and the sdk-app bundle); they are covered through the sdk
  server speech-status and context-pressure specs above.
- Python: `uv run --group test pytest tests/test_client.py` in
  `python/sdk`: 37 passed.
- Typecheck: targeted `tsc -b` clean for sdk protocol, sdk server,
  sdk client, session-controller, agent-preset-registry, mcp-manager,
  liveshare, and sdk-app (8 roots).
- `pnpm run build:check`: fails the host aggregate with 5 errors in
  3 spec-harness files (sdk client fake-runtime x2, sdk server
  host-management x2, sdk server jobs x1); the client aggregate
  passes. Blame places every error line in program commits (the
  schedule client/server slices and the jobs slice; the jobs spec did
  not exist at the program base), so the failure is pre-existing
  relative to this audit phase and was not introduced here — but it
  is program-introduced, not base-tree pre-existing, and the earlier
  "pre-existing" shorthand for it should be read that way. Targeted
  per-package `tsc -b` passes because the aggregate host program
  applies stricter exact-optional-property and tuple checks to the
  spec harnesses. Recorded as a follow-up; not fixed in this
  audit-only phase (no product behavior is affected; the specs pass
  under vitest).
- Lint: `pnpm run lint` (host-contracts compile + repo-wide oxlint;
  no per-package lint script exists in the touched packages) exits 1
  with 20 findings, every one in a program-touched file (sdk server
  src x13, sdk client fake-runtime x2, sdk server jobs and
  speech-status specs x3, session-controller specs x2). Blame samples
  (the product-analytics and connector-catalog server methods, the
  schedule fake-runtime lines, the speech-status spec) land on
  program commits, so the findings are pre-existing relative to this
  audit phase and program-introduced, like the build:check errors
  above. Recorded as a follow-up; not fixed under the audit-only
  mandate.
- `pnpm run test:docs`: 19 gates pass, 2 fail. Repository references:
  21 findings, all pre-existing in this file's Phase C sections
  (lines 75-162 at audit start); the count is unchanged and this
  section adds none (it contains no commit hashes). Translation
  pairing: the apps/rune README sections are clean after the F-1/F-5
  to F-8 corrections and a pairing `--write` re-record of
  `apps/rune/README.i18n.yaml`; the remaining pairing findings are in
  the sdk protocol and sdk server README pairings, pre-existing from
  program phases that changed those READMEs without re-recording —
  recorded as a follow-up, outside this phase's rune-only pairing
  instruction.
- `git diff --check` clean at audit end; tree clean after the docs
  commits of this phase. No GUI was launched; scene renders went to a
  temp directory only.

## Final cleanup evidence: red gates and row 78 (2026-12-09)

Unit 3 (translation pairing and repository references): the sdk protocol
and sdk server README pairs were re-recorded with the pairing `--write`
command after confirming both sides already carry the same added method
rows and prose (the jobs slice updated both languages but never
re-recorded the hashes); the named pairs now check consistent. The
repository-references gate reports 21 findings, all commit-hash
references in this file's earlier Phase C sections. The gate script
resolves each candidate against the local object database and rejects
maintained commit identifiers by design (release tags or maintained
links are the accepted form), so the findings are valid references that
the gate bans as a class, not broken or moved references. Decision:
the historical sections are left unchanged (append-only record), the
count stays 21, and no new hashes are added here.

Unit 1 (build:check harness types): the five host-aggregate errors are fixed
at their types — a string-field helper for nested wire objects in the fake
runtime, typed mock parameters and a discriminated timing annotation in the
host-management spec, and a conditional spread for the exact-optional job
owner in the jobs spec. No casts to unknown and no weakened any types.
Measured: `pnpm run build:check` passes both aggregates after the fix
(host aggregate failed before with exactly those five errors). Honest
distinction: the host aggregate resolves the SDK client through its built
type entries, so the client and protocol built types were refreshed with
`tsc -b` before the passing run; on a clean tree the artifacts step builds
them first.

Unit 2 (lint): the live count at this unit was 18 findings in the touched
files (the two fake-runtime findings from the earlier count were resolved
by the Unit 1 types). All are fixed without behavior change: justified
require-await disables matching the Remote rejection convention,
unknown-view validation at the two wire boundaries, an iterator-return
guard, a removed assertion, a typed weekdays copy, typed mock arguments in
place of asymmetric matchers inside object literals, and a bridged session
id in place of a template literal. Measured: `pnpm run lint` exits 0.
Before: host aggregate check failed and lint reported the findings above.
After: both pass; `pnpm run test:docs` passes every gate except the
repository-references count recorded in the Unit 3 paragraph above
(21 findings, unchanged, no new hashes added by this closure).

Unit 4 (row 78, plugin manager SDK exposure): Partial to Yes. The SDK now
mirrors the Host plugin-manager install surface end to end. Protocol and
server: `plugins/inspect` (accepted/refused spec inspection with registry
choice), `plugins/install` extended with `requestId`, `approvedBuilds`,
`registry`, and `saveExact` plus `approvedBuilds` on the result (with the
existing `pendingBuilds`), `plugins/wait-install` lost-reply recovery,
`plugins/cancel-install`, and `plugins.install-state` progress forwarding
from the Host install-state event. TypeScript client: `inspectPlugin`,
extended `installBundle`, `waitForPluginInstall`, `cancelPluginInstall`.
Python client: `inspect_plugin`, `install_bundle`,
`wait_for_plugin_install`, `cancel_plugin_install`. Rune: the install
dialog inspects before installing (accepted name/version preview; a
refusal stays in the retained dialog), installs under a generated request
id with phase and registry-attempt progress and a Cancel action, lists
pending build approvals with an Approve-and-retry action, and recovers an
unconfirmed outcome through wait-install when the install reply is lost.
Remote mode maps inspect, the extended install options, wait, and cancel
to the gateway plugin-manager endpoints. Tests at every layer: server
spec (inspection accept/refuse and bad-spec refusal, install option
forwarding, wait recovery and null, cancel including unknown id,
progress forwarding, absent-manager gates), TypeScript client through the
fake runtime, Python client through its fake runtime, Rune pure tests
(inspection parsing, pending-build extraction, progress recording,
notification mapping, remote plans and shapes), and the
`install-plugin-progress` scene (`docs/install-plugin-progress.png`; its
element tree shows the inspection preview, Installing with attempt 1 of
2, and the Cancel install action). Final counts: 113 Yes / 6 Partial /
1 No across 120 rows. Remaining non-Yes rows and their exact unblocking:
row 10 (owner mounts the liveshare bundle, saves a Relay address, and
completes owner sign-in once; then an SDK shares wire plus a Share
dialog), row 40 (custom palette editing and density settings beyond
fonts), row 60 No (an open fork: port a dock framework or keep the fixed
layout with more presets), row 82 (native in-Rune rendering of
plugin-built page slots), row 107 (production feed origin, hosting,
publish credentials, and signing-key custody at the owner wall), row
111 (one live mic-to-draft transcription after preparing SenseVoice or
provisioning a DeepSeek credential), and row 119 (expose a Host
session-lock and multi-client coordination surface over the SDK, then
Rune lock and presence handling).

Final verification measured at this dispatch's end: `pnpm run
build:check` passes both aggregates; `pnpm run lint` exits 0; `pnpm run
test:docs` passes 20 gates and fails only repository references (21,
recorded decision above); vitest for the SDK server and client suites
742 passed; Python `test_client.py` 37 passed; `tsc -b` clean for
protocol, server, and client; `cargo test` 420 passed / 6 ignored;
`cargo clippy --all-targets -- -D warnings` clean; `check_i18n.py` and
`check_a11y.py` pass with 0 findings; `check_line_cap.py` passes (max
800 lines across 165 files); `check_parity.py` passes at 113 Yes / 6
Partial / 1 No; translation pairing consistent for the SDK protocol,
SDK server, and Rune README pairs; the `install-plugin-progress` scene
rendered with all README image references resolving; `git diff --check`
clean. No GUI was launched and nothing was pushed.

## User-feedback rework Slice 1 (Config tab removal)

The Settings dialog Config pager (Previous/Next, "1 of N") is deleted
with SettingsTab::Config. Extensions > Installed now lists a Built-in
plugin settings group (one clickable row per owning plugin, grouped by
settings_form::group_namespaces from profile and SDK inventory), an
Advanced configuration group for namespaces with no owning plugin row,
and an API keys group carrying every credential reference with the
existing write-only Set/Replace/Remove flow. Clicking a row opens the
plugin detail page inside Extensions (back link, initial, title,
description, per-namespace generated forms with Revision redacted
honesty line, Reset/Overridden affordances, per-namespace Save, Reload);
the composed plugin rows keep enable/disable, version/update state,
Configure (now opening the same detail), and install/remove actions.
Coverage is proven by settings_form::coverage tests plus an app-level
test asserting every fixture namespace is grouped or advanced exactly
once. The settings-config scene and PNG are replaced by
extensions-plugin-detail; parity rows 66, 68, and 78 stay Yes with the
counts unchanged at 113 Yes / 6 Partial / 1 No. Credential references
tied to a provider stay reachable in the API keys group until the
provider detail slice moves them.

## User-feedback rework Slice 2 (permission dropdown)

The Settings Permissions tab is deleted with SettingsTab::Permissions
and ui/settings/permissions.rs. The composer permission chip now opens
a rune_kit Popover anchored above the chip (Overlay::PermissionMenu,
Placement::TopStart on the composer-permission key). Its current-session
rows (Read Only, Workspace Write, Full access, shield icon, check on
the session preset) apply through App::select_current_permission_preset,
which runs the same `/permission <preset>` slash command through
run_slash_command and the normal send path a typed command uses; the
server preset event updates the local session. The popover footer keeps
the durable default for new sessions (same presets from
settings_form::permission_options, written through the existing
revision-fenced settings/mutate, danger preset two-step confirmation,
reset to base via unset when overridden) and the caption that a default
applies when a new session is created while the current session keeps
its preset. Applying a footer choice never changes the current session.
Tests: permission_menu_current_selection_runs_slash_command_and_closes,
permission_menu_default_selection_keeps_current_session,
permission_menu_danger_default_stays_open_until_confirmed,
permission_menu_reset_to_base_keeps_current_session, plus Runtime tests
permission_dropdown_opens_and_escape_returns_focus_to_the_chip,
permission_dropdown_outside_press_closes_it, and
permission_dropdown_arrows_rove_and_enter_applies_the_preset (open
focuses the current preset row, arrows rove, Enter applies and closes).
The settings-permissions scene and PNG are replaced by
permission-dropdown; the settings scenes are re-rendered without the
Permissions tab. Parity rows 16 and 72 stay Yes with the counts
unchanged at 113 Yes / 6 Partial / 1 No. Measured at this slice's end:
`cargo test` 434 passed / 0 failed / 6 ignored; `cargo clippy
--all-targets -- -D warnings` clean; check_parity, check_line_cap,
check_i18n, and check_a11y all pass; headless scenes re-rendered with
all README image references resolving; `git diff --check` clean. No
GUI was launched, nothing was pushed, and no protocol or server surface
changed.

## User-feedback rework Slice 4 (Models master-detail and Integrations)

Settings > Models is master-detail: provider rows are click targets
opening a provider detail page inside the Models tab (back link,
models with favorite/hidden/reasoning state read-only, the
provider-tied credential reference with Set/Replace and Remove through
the existing credentials wire, and — for patch-managed pi-ai routes —
an edit form and a two-step Remove provider). Shipped DeepSeek routes
(deepseek-official, deepseek-account) open read-only with schema-backed
facts only: official keeps its DEEPSEEK_API_KEY credential row,
account keeps its sign-in note and no credential row. Add/edit/remove
write the pi-ai `providers` dict in the profile patch through the
connector path (pure builders in profile_config/provider.rs, then
apply with dump validation, .bak backup, rollback, panel refresh, and
runtime restart); removing the current route's provider is refused
with a switch-models-first message. Provider-tied credential
references (each pi-ai route's apiKeyEnv plus DEEPSEEK_API_KEY) moved
from the Extensions API keys group to the provider detail page;
untied references stay in Extensions. The Integrations dialog (from
the picker plus button, the picker empty state, and Add provider on
the Models tab) lists Connected providers with a Default badge on the
current route, then Popular and Services catalog templates derived
from the pi-ai provider repertoire plus a hand-declared custom route;
each template opens a validated add form whose submit writes through
the same patch path and optionally stores the typed API key under the
form's credential reference. The profile dump parser now splits
llm-pi-ai providers per route, so an added provider appears in the
picker under its own id. Evidence: profile_config provider builder
and fixture round-trip tests, provider_templates repertoire tests,
dsh_state per-route dump tests, settings_form tied-ref tests, and
provider_forms validation/refusal tests. Scenes `integrations` and
`provider-detail` are new; `settings-models` re-rendered; `providers`
and `extensions-installed` re-render byte-identical. Parity rows 67
and 68 stay Yes with the counts unchanged at 113 Yes / 6 Partial /
1 No across 120 rows. Measured at this slice's end: `cargo test`
481 passed / 0 failed / 6 ignored; `cargo clippy --all-targets --
-D warnings` clean; check_parity, check_line_cap, check_i18n, and
check_a11y all pass; headless scenes re-rendered with all README
image references resolving; `git diff --check` clean. No GUI was
launched, nothing was pushed, and no protocol or server surface
changed. The live runtime restart after an add is covered by the
builder, fixture apply/rollback, and dump-parser tests; no live
profile was mutated in this worktree (no node_modules for the CLI
dump), so the end-to-end add against a real catalog provider remains
proven at the patch-text and composed-dump layers only.

## User-feedback fix pass, final integration (Defects 1-3 plus OpenCode addendum)

Three slices landed in order. The bundle slice makes Installed bundle rows clickable with a detail page: shipped bundles select and deselect through the plugin-manager path, catalog bundles open a prefilled install dialog, and core bundles (`dsh-base`, `dsh-sdk-app`) show a note with no install or remove action; members come from the composed profile inventory and a not-composed bundle shows an empty state (the SDK strips `BundleInfo.rows`, the named remainder for not-composed members). The layout slice fixes the integrations dialog at narrow width (wrapping protocol row, stacked label-plus-hint fields, truncating catalog and provider-detail rows, and the same flex-wrap fix in the schedule-create selector rows), rebuilds the composer bar around width tiers with a real main-column width and an inspector dock guard, moves staged attachments to their own wrapped row above the bar, and adds OpenCode Go and OpenCode Zen to the Popular catalog (Go keeps the pi-ai catalog route; Zen declares `openai-completions` at `https://opencode.ai/inference/openai/v1` itself). Visual evidence was read pixel by pixel from headless renders, not exit codes: scenes `integrations-custom-form` (900px and 1280px), `integrations` re-rendered tall so the full catalog fits the window (`docs/integrations.png`), `integrations-opencode-zen-form`, `composer-worst-case` at 900, 1100, and 1280, and `composer-worst-case-inspector` at 1100 (Minimal tier beside the docked inspector) and 1280 (Reduced), with PNGs under `docs/integrations-custom-form.png`, `docs/integrations-opencode-zen-form.png`, `docs/composer-worst-case-900.png`, `docs/composer-worst-case-1100.png`, `docs/composer-worst-case-1280.png`, `docs/composer-worst-case-inspector-1100.png`, and `docs/composer-worst-case-inspector-1280.png`. In every render the send button sits inside the composer card, the model chip truncates instead of overflowing, and all four protocol pills stay inside the dialog. Parity rows 67, 68, 78, and 90 stay Yes with the counts unchanged at 113 Yes / 6 Partial / 1 No. Measured at this slice's end: `cargo test` 491 passed / 0 failed / 6 ignored; `cargo clippy --all-targets -- -D warnings` clean; check_parity, check_line_cap, check_i18n, and check_a11y all pass; headless scenes re-rendered with all README image references resolving in both locales; `git diff --check` clean. No GUI was launched, nothing was pushed, and no protocol or server surface changed.

## Exploratory-Go fix pass evidence: rows 5, 15, 45, 46, 67, and 90 remain Yes (2026-12-10)

Integration-pass evidence for the exploratory OpenCode Go QA fixes (branch `dsh-69397111-928c`, headless only; no GUI launched). Rows 5, 15, 45, 46, 67, and 90 stay Yes with the counts unchanged at 113 Yes / 6 Partial / 1 No across 120 rows; `check_parity.py` passes and neither README changed. Row 15 (tool call tree and result inspection): Activity drill-down tool rows expand to the tool output (`6e93fc9c04`, strings `0faf7eaac9`; tests `tool_output_toggle_expands_and_collapses` and `tool_result_text_blocks_become_the_tool_output`; scenes `/tmp/opencode/job-c/d5-expanded-1280.png` and `d5-collapsed-1280.png`); pointer activation is proven by the unit toggle and scene, not pointer simulation.

Rows 45/46 (workspace file tree, file previews): depth-first pre-ordering (`ae2247b646`; `scan_skips_noise_and_orders_depth_first`; `/tmp/opencode/jobA-inspector/inspector-files-tree.png`), preview repaint on load and long-token wrapping (`32aa8fa709`, `09da1f3ace`; `preview_completion_marks_view_changed_and_lands_preview`, `stale_preview_is_dropped_without_resurrecting_the_previous_file`; `/tmp/opencode/jobA-inspector/inspector.png`, `inspector-preview-narrow.png`), and folder-row a11y labels (`af1716209b`). Row 67 (provider and model configuration): Go route api derivation (`43bcf71e5d`; `added_go_model_derives_the_sibling_protocol`, `opencode_go_catalog_facts_cover_the_shipped_siblings`) with initialize resolution pinned by `packages/llm/llm-pi-ai/tests/rune-go-form.spec.ts` (`cff91d094c`), and single-identity provider detail (`be4097b9a5` plus poll hunks in `32aa8fa709`; `integrations_open_clears_detail_identity_and_shared_form`, `save_with_a_mismatched_spec_writes_nothing`; `/tmp/opencode/job-b/provider-detail-final.png`); a live turn through the repaired built-in entry remains unproven.

Row 90 (model route picker): small-height dialog scrolling reaches the picker (`abcbfe3d17`) and the sidebar docks in flow at narrow widths (`a1cdbf531f`; `sidebar_docks_in_flow_until_compact_widths`; `/tmp/opencode/job-c/d3-models-900.png`, `d3-settings-900.png`, `d3-chat-900.png`); many-provider picker overflow and sub-760px drawer behavior remain unproven headlessly, and only Settings, the model picker, chat, and the drill-down were rendered among the 32 dialog sites. Row 5 (session rename): the title-event transition now closes the rename dialog in the same bridge step that applies the title (`cc49e4591f`; `session_title_event_clears_pending_rename_overlay_on_match`, mutation-checked; `rename_success_response_applies_title_and_clears_overlay`; `/tmp/opencode/integration/rename-session.png`).
## Inspector image preview evidence: rows 46 and 51 remain Yes (2026-12-10)

Rows 46 (file previews) and 51 (file actions and save original) stay Yes with the counts unchanged at 113 Yes / 6 Partial / 1 No across 120 rows; check_parity.py passes and neither README changed. Headless renders only; no GUI was launched and nothing was pushed.

Root cause, from the live screenshot and a headless before-render of inspector-image (broken-image glyph plus the literal alt text preview in the preview pane): the inspector preview preload in app/poll.rs called cache.load(bytes) and dropped the only strong Image handle, while the Rune cache holds entries weakly and its decoder skips jobs whose state has no strong owner, so the decode was abandoned. The view then built its image through rune_kit Markdown with a per-frame cache.load callback; Markdown filters out not-ready images and draws the glyph plus alt text, dropping that handle too, so every frame restarted from pending. Poll also had no readiness signal for the async decode, unlike the F1 text path whose InspectorEvent Preview arm marks the view changed. Fix (36354547b2): state keeps the decode handle (file_image_handle beside file_image), poll reports the ready transition once, and the preview renders the stored handle directly with el().pixels() scaled to the pane width (capped at natural width); pending draws nothing and a decode error shows the new inspector.files.image_unavailable hint (en and zh catalogs). Corrupt bytes land and report failure through the same transition, covered by corrupt_image_preview_lands_bytes_and_reports_decode_failure. Tests image_preview_completion_marks_view_changed_and_lands_image_bytes and stale_image_preview_is_dropped_without_resurrecting_the_previous_file mirror the F1 text tests, including the stale-selection drop for images.

Row actions (c0b2b161df): the selected row Open, Save original, Copy path and Copy image moved off the name row onto a flex-wrapped sub-row inside the row container, aligned under the name; the name keeps full row width with grow/min_w(0) truncation, and the preview header flex-wraps at narrow widths. Scene evidence read back in pixels (temp renders under /tmp/opencode/inspector-fix/): inspector-image after the fix shows the action-card screenshot itself in the preview pane at pane width, with no glyph and no placeholder text; inspector-image-narrow at the 280pt inspector minimum shows the full action-card.png name, Copy image wrapped to the sub-row second line inside the pane, Edit wrapped in the preview header, and the image rendered; inspector-files-tree shows timeline.rs in full with its actions on the sub-row. Regression renders read back unchanged in behavior: inspector (text preview), inspector-files-tree-collapsed (roots only), inspector-files-tree-expanded (one folder open), inspector-preview-narrow (long tokens wrap at 180pt), and document-preview (PDF text).

Measured at this slice end: cargo test 574 passed / 0 failed / 6 ignored (571 passed before this fix; the three additions are the image tests above); cargo clippy --all-targets -- -D warnings clean; check_parity.py, check_line_cap.py, check_i18n.py, and check_a11y.py all pass; git diff --check clean.

## Full exploratory QA pass evidence (2026-12-10)

Full-pass evidence for the exploratory QA fixes on branch dsh-69397111-928c (headless only in the fix slices; the amendment live pass was BLOCKED before any launch, see docs/exploratory-qa-full.md). Every row below keeps its status; the counts are unchanged at 113 Yes / 6 Partial / 1 No across 120 rows, with no downgrades; check_parity.py passes and the README counts line is untouched. Row features were verified against docs/parity.md before writing this table.

| Row | Status | Evidence commits |
| --- | --- | --- |
| 15 | Yes | 6c433a49cd |
| 18 | Yes | 6c433a49cd |
| 24 | Yes | ec11d5b720 |
| 34 | Yes | 4f7aaad2d6, 6f074c1968 |
| 38 | Yes | e44aca2102 |
| 41 | Yes | 7164f68467 |
| 43 | Yes | bc659343d9 |
| 46 | Yes | 049af8c82b |
| 65 | Yes | e44aca2102 |
| 66 | Yes | 06566f9320 |
| 67 | Yes | 06566f9320, c7e115f707 |
| 68 | Yes | 06566f9320, c7e115f707 |
| 72 | Yes | e44aca2102 |
| 78 | Yes | 838eec03a3 |
| 80 | Yes | 28bcfdb96c |
| 83 | Yes | 838eec03a3 |
| 84 | Yes | 06566f9320 |
| 86 | Yes | 838eec03a3 |
| 90 | Yes | 4068968f9e |
| 118 | Yes | 4e0dad0f54 |

Catalog key counts measured for this records slice: locales/app/en.json and locales/app/zh.json carry 1,291 keys each; the README (en/zh) and parity row 38 notes were updated to 1,291 and nowhere else.

## OpenCode Go template fix evidence: row 67 remains Yes (2026-12-10)

Root cause, measured from the shipped template and form code plus a live probe: the `opencode-go` template pre-filled the Zen credential reference `OPENCODE_API_KEY`, showed an editable empty Base URL field that invited the truncated `https://opencode.ai/inference/go` value in the user report, and left detection to fetch `{base}/models` (404 measured at `/inference/go/models` with the Go store reference read in-process; `/inference/go/openai/v1/models` answers 200 with a bearer alone and no session header, returning this account's 10-model list including `muse-ember-1.1-free`, but that account-filtered mixed list cannot route as one llm-pi-ai entry because a route protocol and endpoint override every model on the entry). The add form also refused `muse-ember-1.1-free` before writing because sibling derivation required an endpoint on the entry and the catalog template writes none, unlike the provider-detail path whose existing entry carries one (`eb6392d1d8` pins the failures red-first; `42ff512364` generalizes the one shared resolver in `profile_config/provider.rs` to derive protocol and endpoint from agreeing siblings or the template's evidenced model and refuses already-configured providers before derivation; `c513351283` seeds the catalog checklist, hides the base field and detection button for catalog templates, and joins hand-added ids to checked models).

Behavior now: clicking OpenCode Go opens the form with `OPENCODE_GO_API_KEY`, no Base URL field, the 33 installed catalog models with `deepseek-v4.1-flash` preselected, and an honest note that no endpoint check runs; adding `muse-ember-1.1-free` in Model IDs writes `openai-completions` with `https://opencode.ai/inference/go/openai/v1`, catalog-only selections write no route protocol or endpoint so per-model catalog routing survives, mixed-protocol selections with an unknown id still refuse inline, and detection HTTP failures on other templates now name the path tried. Evidence: tests `template_add_of_an_unaccounted_go_model_writes_protocol_and_endpoint`, `unaccounted_model_derives_the_sibling_protocol_and_endpoint`, `catalog_ids_carry_a_protocol_and_an_endpoint`, `go_template_form_seeds_the_catalog_checklist`, `go_effective_models_join_selection_and_manual_additions`, `go_detection_never_starts`, `configured_go_refuses_before_protocol_derivation`, and `detection_http_error_names_the_path_tried`; TS harness `packages/llm/llm-pi-ai/tests/rune-go-form.spec.ts` (`c688318248`, 5 tests: the template-written muse-ember entry initializes at the Go endpoint, a catalog-only entry keeps per-model api and baseUrl, and the pre-fix shape still throws needs-an-api); scenes `integrations-opencode-go-form` and `integrations-opencode-go-catalog-models` captured headlessly and read back in pixels (`docs/integrations-opencode-go-form.png`, `docs/integrations-opencode-go-catalog-models.png`), with `integrations`, `integrations-detected-models`, and `integrations-opencode-zen-form` re-rendered under `/tmp/opencode/go-fix/` and read back unchanged in behavior (Detect button and base fields intact for non-catalog templates).

Measured at this slice end: cargo test 627 passed / 0 failed / 6 ignored; `cargo clippy --all-targets -- -D warnings` clean; check_parity, check_line_cap, check_i18n, and check_a11y all pass (113 Yes / 6 Partial / 1 No across 120 rows, unchanged; neither README changed); targeted vitest over `rune-go-form.spec.ts` and `zen-proxy.spec.ts` 100 passed. Headless scene capture only; no GUI was launched, temp scene renders stayed outside the tree, no user-home profile files were edited, and no credential value was printed or committed (live probes read the `OPENCODE_GO_API_KEY` store reference in-process and reported statuses and model ids only).
