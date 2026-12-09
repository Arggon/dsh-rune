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
