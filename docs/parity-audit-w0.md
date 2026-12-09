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
