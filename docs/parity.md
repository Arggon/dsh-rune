# DSH Rune parity matrix

Living inventory of the DSH Web and Desktop surfaces. `Rune` records the current state:

- **Yes** — native surface with equivalent behavior.
- **Partial** — present but narrower than Web/Desktop.
- **No** — absent.

Everything marked No or Partial is in scope. The wave column names the implementation
group; a row closes only when its behavior, tests, scenes, and docs land together.
Evidence for changed rows is recorded in [parity-audit-w0.md](parity-audit-w0.md).

## Sessions and conversation

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 1 | Create and resume sessions | Yes | Yes | Yes | — |
| 2 | Persisted session replay from disk | Yes | Yes | Yes | — |
| 3 | Multiple session tabs | Yes | Yes | Yes | — |
| 4 | Session search and filtering | Yes | Yes | Yes | — |
| 5 | Session rename | Yes | Yes | Yes | — |
| 5a | Session fork | Yes | Yes | Yes | — |
| 6 | Session archive | Yes | Yes | Yes | — |
| 7 | Session pinning and grouping | Yes | Yes | Yes | — |
| 8 | Unread and activity state dots | Yes | Yes | Yes | S1 |
| 9 | Session export or archive download | Yes | Yes | Yes | — |
| 10 | Share or public deployment link | Yes | Yes | Partial | S9 |
| 11 | Live prompt streaming | Yes | Yes | Yes | S2 |
| 12 | Markdown, tables, and syntax highlighting | Yes | Yes | Yes | S2 |
| 13 | Code block copy and message copy | Yes | Yes | Yes | S2 |
| 14 | Reasoning disclosure | Yes | Yes | Yes | — |
| 15 | Tool call tree and result inspection | Yes | Yes | Yes | S2 |
| 16 | Approvals | Yes | Yes | Yes | — |
| 17 | Structured user questions | Yes | Yes | Yes | — |
| 18 | Plan mode cards and approval | Yes | Yes | Yes | S3 |
| 19 | Goal bar and goal controls | Yes | Yes | Yes | S3 |
| 20 | Todo list and progress | Yes | Yes | Yes | — |
| 21 | Background jobs panel | Yes | Yes | Yes | S3 |
| 22 | Subagent catalog and continuation | Yes | Yes | Yes | — |
| 23 | Agent-team task board | Yes | Yes | Yes | S3 |
| 24 | Workflow-run transcript nodes | Yes | Yes | Yes | S3 |
| 25 | Deliverables and changed-file cards | Yes | Yes | Yes | S4 |
| 26 | File references and `@` mentions | Yes | Yes | Yes | S4 |
| 27 | Attachments, images, and file upload | Yes | Yes | Yes | S4 |
| 28 | Slash commands and command palette | Yes | Yes | Yes | — |
| 29 | Message edit and regenerate | Yes | Yes | Yes | — |
| 30 | Like/dislike and feedback dialog | Yes | Yes | Yes | — |
| 31 | Queued prompt editing | Yes | Yes | Yes | — |
| 32 | Context compaction controls | Yes | Yes | Yes | S3 |
| 33 | Token, time, and cache statistics | Yes | Yes | Yes | — |
| 34 | Session log viewer | Yes | Yes | Yes | S1 |
| 35 | Draft persistence across navigation | Yes | Yes | Yes | S1 |
| 36 | Desktop and system notifications | Yes | Yes | Yes | S8 |
| 37 | Sounds and attention settings | Yes | Yes | Yes | S8 |
| 38 | UI language switching | Yes | Yes | Yes | S7 |
| 39 | Theme: light, dark, system | Yes | Yes | Yes | — |
| 40 | Custom palette and density | Partial | Partial | Partial | S7 |
| 41 | Responsive and narrow layouts | Yes | Yes | Yes | S7 |

## Navigation and workspace

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 42 | Workspace picker and counts | Yes | Yes | Yes | — |
| 43 | Add, rename, and remove workspaces | Yes | Yes | Yes | W1 |
| 44 | Workspace default marker | Yes | Yes | Yes | — |
| 45 | Workspace file tree | Yes | Yes | Yes | — |
| 46 | File previews | Yes | Yes | Yes | — |
| 47 | Office, PDF, HTML, and image previews | Yes | Yes | Yes | W2 |
| 48 | File editing and saving | Yes | Yes | Yes | — |
| 49 | File upload and download | Yes | Yes | Yes | W2 |
| 50 | File drag and drop | Yes | Yes | Yes | W2 |
| 51 | File actions and save original | Yes | Yes | Yes | W2 |
| 52 | Native directory picker | Yes | Yes | Yes | — |
| 53 | Open file or directory in app | Yes | Yes | Yes | — |
| 54 | Sidebar terminal | Yes | Yes | Yes | W4 |
| 55 | Multiple terminal tabs | Yes | Yes | Yes | — |
| 56 | Terminal colors, copy/paste, scrollback | Yes | Yes | Yes | — |
| 57 | Session terminal settings | Yes | Yes | Yes | W4 |
| 58 | Right-sidebar docking and resizing | Yes | Yes | Yes | — |
| 59 | Floating session panel | Yes | Yes | Yes | W5 |
| 60 | Split and dock layout customization | Yes | Yes | No | W5 |
| 61 | Embedded document preview sidebar | Yes | Yes | Yes | W2 |
| 62 | Browser tabs | Yes | Yes | Yes | W6 |
| 63 | Left-session tree grouping | Yes | Yes | Yes | S1 |
| 64 | Keyboard shortcut customization | Yes | Yes | Yes | W7 |

## Settings and configuration

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 65 | General settings | Yes | Yes | Yes | C1 |
| 66 | Plugin settings forms | Yes | Yes | Yes | — |
| 67 | Provider and model configuration | Yes | Yes | Yes | C3 |
| 68 | API keys and credentials | Yes | Yes | Yes | — |
| 69 | DeepSeek account sign-in and sign-out | Yes | Yes | Yes | — |
| 70 | Plan, usage, and billing links | Yes | Yes | Yes | — |
| 71 | Account notifications | Yes | Yes | Yes | C3 |
| 72 | Permission defaults | Yes | Yes | Yes | — |
| 73 | Agent-loop settings | Yes | Yes | Yes | — |
| 74 | Shell settings | Yes | Yes | Yes | C2 |
| 75 | Subagent settings | Yes | Yes | Yes | — |
| 76 | Web search and fetch settings | Yes | Yes | Yes | — |
| 77 | Session-log upload setting | Yes | Yes | Yes | — |
| 78 | Plugin manager: install, retry, compose | Yes | Yes | Yes | P1 |
| 79 | Plugin versions and update checks | Yes | Yes | Yes | — |
| 80 | Plugin market discovery | Yes | Yes | Yes | — |
| 81 | Plugin recommendations | Yes | Yes | Yes | P2 |
| 82 | Plugin-built pages and custom UI | Yes | Yes | Partial | P3 |
| 83 | Connector catalog and official connectors | Yes | Yes | Yes | P4 |
| 84 | Custom connector add/edit/remove | Yes | Yes | Yes | P4 |
| 85 | Connector accounts | Yes | Yes | Yes | — |
| 86 | Skill inventory and management | Yes | Yes | Yes | P5 |
| 87 | Onboarding and welcome notices | Yes | Yes | Yes | — |
| 88 | In-product update check | No | Yes | Yes | D1 |
| 89 | Product telemetry preference | No | Yes | Yes | C1 |

## Agents, automation, and review

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 90 | Model route picker | Yes | Yes | Yes | — |
| 91 | Agent preset roster | Yes | Yes | Yes | — |
| 92 | Agent preset selection and default | Yes | Yes | Yes | A1 |
| 93 | Agent preset composition editor | Yes | Yes | Yes | A1 |
| 94 | Subagent model controls | Yes | Yes | Yes | A2 |
| 95 | Schedule inventory | Yes | Yes | Yes | — |
| 96 | Schedule create with templates | Yes | Yes | Yes | A3 |
| 97 | Schedule edit, pause, and delete | Yes | Yes | Yes | A3 |
| 98 | Reminders and notifications | Yes | Yes | Yes | A3 |
| 99 | Local change review | Yes | Yes | Yes | — |
| 100 | Hunk apply and revert | Yes | Yes | Yes | R1 |
| 101 | GitHub pull-request review | Yes | Yes | Yes | — |
| 102 | Forge authentication and connections | Yes | Yes | Yes | R2 |

## Desktop shell and platform

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 103 | Native window and quit lifecycle | n/a | Yes | Yes | D1 |
| 104 | Close-to-tray and tray menu | n/a | Yes | Yes | — |
| 105 | Quit interruption confirmation | n/a | Yes | Yes | D1 |
| 106 | About panel | n/a | Yes | Yes | — |
| 107 | Auto-update install and restart | n/a | Yes | Partial | D1 |
| 108 | CLI command install and repair | n/a | Yes | Yes | D2 |
| 109 | Deep links (`dsh://`) | n/a | Yes | Yes | — |
| 110 | Embedded Platform browser | n/a | Yes | Yes | D3 |
| 111 | Microphone access | n/a | Yes | Partial | D3 |
| 112 | DevTools and diagnostics | n/a | Yes | Yes | D2 |
| 113 | System tray and OS notifications | n/a | Yes | Yes | — |
| 114 | Multi-window support | n/a | Partial | Yes | D3 |

## Cross-cutting

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 115 | Product analytics | Yes | Yes | Yes | X1 |
| 116 | Remote connection and access | Yes | Yes | Yes | X1 |
| 117 | Accessibility and focus semantics | Yes | Yes | Yes | X2 |
| 118 | Full keyboard navigation | Yes | Yes | Yes | X2 |
| 119 | Session lock and multi-client coordination | Yes | Yes | Partial | X2 |
## Row notes

- Row 83 is Yes: Extensions > Connectors lists the official connector catalog (connectors/catalog over the embedded official-bundles catalog: localized title and description per entry) below configured servers; Install runs plugins/install and installed entries show Installed, after which the normal connector rows and Authorize path apply. The catalog is generated at build time, so its freshness follows the serving build (recorded drift risk in the SDK method doc).
- Row 81 is Yes: plugin-recommendation cards render from action-cards/describe catalog text (cached per card; available/installable/refused), installable connectors offer Connect through plugins/install, installed connectors link to Extensions, and failed builds list their pending install scripts with Approve. Personalized-page cards (row 82) send create/cancel/undo/restore with the {slot, customLocation} payload through action-cards/act. Row 82 stays Partial under this definition: Rune can trigger personalized pages, which render in the Host UI browser pane, but native in-Rune rendering of plugin-built page slots is impossible for a headless native surface and is the named remainder.
- Row 98 is Yes: the Host `schedule/changed` event forwards as the empty `schedule.changed` SDK notification (protocol, server, TypeScript and Python clients), Rune refetches the automation catalog on it (re-requesting when a catalog request is already in flight), and schedule-sourced user-message deliveries refresh the catalog and post a desktop notification only while the window is unfocused. Recorded choice: delivery notifications follow the informational pattern (unfocused only), like turn completion.
- Row 100 is Yes under the recorded Rune-native guarded definition: revert replaces the recorded post-image with the recorded pre-image where the current file contains that text exactly once, and apply is the inverse; zero or multiple occurrences, empty or no-change sides, and binary or oversized files refuse in the confirmation dialog without writing. Batch revert runs newest-first and batch apply oldest-first. Writes go through the atomic workspace write after a confirmation dialog; the applied/reverted mark is client-local pane state, because apply/revert is a filesystem effect (like a terminal edit) and records no session event; the recorded review collection is stale after an operation. Web's hunk controls were not found in current Web code, so this definition is the Rune contract rather than a Web port.
- Row 65 is Yes under the scoped definition that separately tracked rows keep their own rows: language switching is row 38, shortcuts are row 64, and permission defaults are row 72, so they are not re-claimed here. The closable General content is complete: the Developer tools toggle (`ui-settings.enabled`), Action cards toggle (`action-cards.enabled`), Transcript view, Performance & usage, and Link opening (all `ui-chat`), and Enter while busy (`ui-conversation.busyEnter`) are hand-written General rows with revision-fenced mutate and fold-back over namespaces the SDK profile now registers; per-role font size landed earlier. Rune-local effects: busy-Enter steers the queued prompt when set to steer, chat links open in the embedded browser or externally per Link opening, Transcript view hides reasoning under compact and expands it under verbose, Performance compact drops cache-read detail, Developer tools off hides the Environment inspector tab, and Action cards off suppresses card actions. A namespace the runtime does not serve shows as Not served.
- Row 96 is Yes: Automation's New task opens a structured create dialog (timing discriminated controls for at/after/every/daily/weekly/cron/rrule, zone and weekday fields for clock kinds, target current-session/new-once/fresh) submitting schedule/create, and the empty catalog shows the Web task manager's eight recommendation tiles with the same new-session prefill prompts. Creation options such as an agent preset for new sessions use the Host defaults (the dialog carries no preset field).
- Row 86 is Yes under the recorded definition (management has no Web/UI referent because no host enable/disable exists, so the closable content is inventory plus detail plus search): the Skills tab inventories Host skills with client-side search, and each row opens a detail view rendering the skill body from skills/get (when-to-use and source shown; the resource base stays host-side by SDK design).
- Row 102 is Yes under this definition: subprocess forge readiness parity. Rune probes the forge CLI for the repository remote's host on a worker thread — `gh auth status --hostname <host>` for GitHub hosts and `glab auth status --hostname <host>` for hosts naming gitlab (gitlab.com or a self-hosted gitlab host) — with failures typed Ready/Unauthenticated/Unavailable, shows the typed badge on the Pull requests tab, and signs in with `gh auth login --hostname <host> --web` or `glab auth login --hostname <host>` in a terminal. Recorded decision, unchanged: Rune uses the CLI-subprocess path rather than mounting the experimental forge providers in the sdk profile, so full forge-provider bundle connections are explicitly out of this row's definition. The pull-request list itself remains GitHub (`gh pr list`); on a known-GitLab repository the tab shows that merge requests are not listed yet instead of running `gh`. MR listing and forge-bundle connections are the named remainders if a stricter reading is required later.
- Row 78 is Yes: the SDK now mirrors the full plugin-manager install surface (protocol, server, TypeScript and Python clients): `plugins/inspect` spec checks, `plugins/install` with `requestId`, `approvedBuilds`, `registry`, and `saveExact` plus `pendingBuilds`/`approvedBuilds` on the result, `plugins/wait-install` lost-reply recovery, `plugins/cancel-install`, and `plugins.install-state` progress forwarding. The install dialog inspects before installing (accepted name/version preview, refusal shown in the retained dialog with Retry), runs under a generated request id with phase/attempt progress and a Cancel action, lists pending build approvals with an Approve-and-retry action, and recovers an unconfirmed install outcome through wait-install instead of failing it. Dialog-state retention and two-step removal confirmation from the Rune-only half are unchanged. The CLI fallback (no ready runtime) still cannot honor an install-disabled choice; that path is the documented fallback, not the SDK surface. Bundle rows in Installed are click targets opening a bundle detail page (scenes `extensions-bundle-detail` and `extensions-bundle-detail-not-installed`, `docs/extensions-bundle-detail.png` and `docs/extensions-bundle-detail-not-installed.png`): shipped bundles select and deselect through the plugin-manager path, catalog bundles open a prefilled install dialog, and core bundles (`dsh-base`, `dsh-sdk-app`) show a note with no install or remove action. Members come from the composed profile inventory; a bundle that is not composed into the serving profile shows an honest empty state. Remainder: the SDK strips `BundleInfo.rows`, so members for a not-composed bundle cannot be listed until the wire carries them. Extensions search is one shared field below the tab bar (hidden on Profile and on detail pages): it live-filters every Installed group by name, package or id, description, and state label, including Rune-patch composed rows such as `llm-zen-proxy` (scenes `extensions-installed-search` and `extensions-installed-search-none`, `docs/extensions-installed-search.png` and `docs/extensions-installed-search-none.png`); Connectors and Skills filter through the same field, Discover uses it as the market query, and clearing it restores the full lists.
- Row 84 is Yes: connector rows offer Edit, Remove (two-step), and Enable/Disable beside Restart/Authorize. Edit parses the exact inserted patch block (parse_connector_block, never the truncated dump detail) into the form; replace/remove/enable are profile_config builders that splice only the inserted block and preserve surrounding patch text byte-for-byte, then run the existing validated apply path (backup, dump-config validation, rollback). Connectors composed from lower layers rather than inserted in the patch still need the raw editor.
- Row 72 is Yes: the composer permission chip opens a dropdown anchored above it (placement TopStart, focus returns to the chip). Its current-session rows (Read Only, Workspace Write, Full access, with a check on the session preset) apply through the same `/permission <preset>` slash-command send path (`run_slash_command`) a typed command uses. The dropdown footer carries the durable default for new sessions: the same presets derive from the presets table in the describe value, else the shipped read-only/workspace-write/danger-full-access, always including the current default, written through settings/mutate on the permission namespace (defaultPreset, revision-fenced); a user-overridden default resets to base via unset, and danger-full-access as a default requires a two-step confirmation. Applying a footer choice never changes the current session, and the footer keeps the caption that the default applies when a new session is created. When the runtime does not serve the permission namespace the footer shows the unavailable line (the Web whileServed pattern); a custom-preset catalog beyond the served table is the named follow-up in README Limits.
- Row 66 is Yes: plugin forms carry the composition base and raw user layer from settings/describe; a field is Overridden when the user layer carries its path (presence, not value inequality), and Reset stages an unset that reverts the draft to the base value. Structured array/dict values still edit as JSON text.
- Row 8 is Yes: reading records are Host-shared through the SDK `session-status/list` and
  `session-status/mark` wire (protocol, server, TypeScript and Python clients), delegating to the
  `sessionStatus` Host service the sdk-rune patch now mounts beside its Web mount. Rune fetches the
  records on the host-state refresh cycle and overlays them on the local `SessionState` cache (manual
  mark follows the Host record; a record read through its latest completed turn advances the local
  read time), and pushes its own marks: the session-menu unread toggle and open-session
  acknowledgements write through to the Host, so marks are visible to every client. Recorded
  divergences from Web: sync is refresh-based (the Host follow stream is not bridged as a live
  subscription), and the failed dot stays driven by live run status rather than the record's failed
  turn flag.
- Row 15 is Yes: `tool/ptc-dispatch-start` and `tool/ptc-dispatch` fold into nested sub-call rows under their root `run_code` card, keyed by `parentCallId`/`subCallId` like the Web fold. Rows show name, argument summary, status, duration (from the two events' envelope times, which the dispatch type contracts name as the timing source), result preview, and error text, recursing for nested dispatches; the root card shows its own duration and a sub-call count. A settle without a start lands as a settled row with no start time, duplicate starts and unknown roots or parents are dropped, and an unsettled sub-call stays Running. Recorded divergences from Web: sub-call rows are previews rather than individually expandable blocks, there is no shared-activity header, and an interrupted sub-call is not rewritten into a synthetic interrupted result.
- Row 21 is Yes: the SDK carries `jobs/list`, `jobs/kill`, and `jobs/observe` plus the `jobs.changed` notification (protocol, server, TypeScript and Python clients), mirroring the Host `job` controller's roster, kill, and follow shapes over the job registry. Rune overlays the live roster on the session-log fold, refetches on lifecycle notices, resumes output reads on output notices, and the Environment panel's running rows carry the two-press Stop control (arm, then confirm; a `job_not_found` refusal notifies and refetches) with an expandable live-output viewer showing the last output lines, gap, and error state. One recorded divergence from Web: an armed kill stays armed until another press or a session switch (Rune's confirmations do not timer-disarm), and running-row duration is not ticked live.
- Row 32 is Yes: compaction cards fold counts and the expandable summary, the composer
  Compact chip dispatches `/compact`, and the composer context meter shows the Host
  token-meter `contextPressure` projection (provider-reported pressure tokens, the
  next-request projection repricing surface movement since the sample, and the newest
  route context window; deliberately summary-excluded). Delivery is end to end on both
  paths: locally the SDK `session/context-pressure` wire reads the projection snapshot
  for the open Session (server spec proves real producer values against the mounted
  token-meter), and remotely the same bridge method maps to the gateway
  `session/projections` unary, which returns the same snapshot values. Rune fetches on
  its existing refresh cadence and on session-status transitions (no new polling loop),
  parses the projection into the session model, and renders percent plus projected/window
  tokens (percent only when narrow; warning/danger bands near the limit). No occupancy
  figure is derived from cumulative usage totals.
- Row 47 is Yes under this definition: a rendered preview is full-fidelity
  rendering in the embedded Browser view. PDF, HTML, and image files open as
  `file://` tabs rooted at the workspace (`render_source` refuses paths
  outside it); Office documents convert to PDF on a worker thread and open
  from their temp directory root. The inspector extracted-text preview is the
  fallback, and images also render inline through the image cache. An inline
  rendered document pane inside the inspector is a stricter reading that is
  not claimed.
- Row 10 stays Partial (path b: owner prerequisites named). The Host share surface
  exists: the opt-in liveshare bundle serves owner-only `liveshareShares/*` remotes
  (create/list/stop/relay/setRelay/identity and probes), and Web's Share dialog drives
  them. It is not reachable from Rune's shipped profiles today: shipped profiles do
  not include the liveshare layer, and creating a share hard-refuses without (1) a
  saved Liveshare Relay address (no deployment default exists) and (2) a verified
  owner credential for that Relay, which only the Web dialog's browser sign-in flow
  obtains (window navigation plus polling over same-origin routes Rune does not
  drive). Exact prerequisites to close: the owner/deployment mounts the liveshare
  bundle on the serving profile (local sdk profile or the remote host profile, with
  owner state and credential files under the harness home), provisions and saves a
  Relay address, and completes the owner sign-in once per Relay; then the Rune slice
  is the SDK shares wire plus remote mapping plus a Share dialog (link text with copy
  and the credential warning; no fabricated link in the meantime).
- Row 40 stays Partial, matching Web and Desktop: Rune now has accent presets
  and per-role font size and family, but custom palette editing and density
  settings beyond fonts remain; the row is closed-for-parity at Partial.
- Row 112 is Yes: the Electron DevTools equivalent is the headless tooling set (--trace/--tree/--scene/--snap) plus Settings > Runtime diagnostics (phase, Rune version, SDK profile path, harness home, browser-engine status, redacted stderr with Copy stderr and Copy report); a fatal runtime failure writes one bounded redacted report file under rune/diagnostics on the transition, and the Activity session-log viewer serves as the session-log scene.
- Row 111 stays Partial: the composer mic control maps permission (typed denied copy, no audio captured), captures through the framework AudioInputStream to a 16 kHz mono PCM WAV (golden-tested encodeWave port), and now transcribes through the SDK `speech/transcribe` wire (protocol, server, TypeScript and Python clients; catalog, configure, prepare, and cancel-preparation ride the same slice), inserting the transcript into the composer draft only. The sdk-rune patch mounts the speech provider registry, the credential-free local SenseVoice recognizer (model downloads on first prepare), the DeepSeek cloud recognizer, and the speech Remote controller; the wire is proven end to end in tests with stub providers at the controller boundary and typed errors (intake limits 4 MiB / 120 s, provider failures) pass through without touching the draft. The row stays Partial because no live provider path is exercised yet: SenseVoice's first-use model download and a DeepSeek credential (owner DeepSeek account sign-in or API key in the Rune profile home) are the two live options, and neither was run here. Owner action to close: prepare SenseVoice once (or provision the DeepSeek credential) in a Rune home and complete one mic-to-draft transcription. Platform honesty: Linux grants capture on open (PipeWire/PulseAudio, no fake prompt); macOS permission comes from the framework Recorder TCC state; the pinned Recorder file backend has no Linux or Windows port.
- Row 107 stays Partial at the owner wall: the single-binary update client is complete (static JSON feed per channel, scheduled poll with backoff and jitter, verified download, atomic replace, restart with the active session) but no production feed origin, hosting, or publish credentials exist yet, so the row is not configured by default and polling stays silent. Runbook: (1) choose the channel layout and origin (COS bucket or GitHub Releases) and set DSH_RUNE_UPDATE_URL in the environment Rune runs in (it is read at startup); (2) pick a test release id and bump the feed version last; (3) provision publish credentials in the owner dotenv, never in the repo; (4) build the binary, upload binary first, then the per-channel feed JSON last; (5) purge the CDN cache for the feed path; (6) verify on a clean machine that check, install, and restart land; (7) bump the feed version to release. Signing-key custody decides whether signed updates are required before any origin goes live. Multi-window stale-process limitation: each Rune process replaces only its own executable file; other running windows keep their in-memory image until restarted (row 114 covers the window model).
- Row 115 is Yes: 9 of 25 ProductEventMap events are wired at Rune action points through the policy gate (launch, send, model switch, thinking switch, branch, sidebar, plugin toggle, install result, preset switch) and 16 are excluded with equivalence rationale in analytics_events (no in-app auth/onboarding/upgrade pages, Host-only context compression, no more-menu or code-work toggle surface).
- Row 116 is Yes. Resolved in closure pack 2: `connectors/authorize`,
  `connectors/cancel-authorization`, and `connectors/sign-out` (new `mcpManager`
  remotes), `presets/composition` and `presets/set-default` (new `agentPresets`
  remotes), `session/working-directory/set` (new `session/workingDirectorySet`
  remote), and cwd-form `skills/list` (session-scoped adaptation). Resolved in
  closure pack 3: `skills/get` in cwd form (new session-scoped `skills/get` remote
  returning the body plus inventory fields, withholding path and resource base;
  Rune maps it like list against the active remote session and stays
  typed-unsupported with no active session) and `session/working-directory/get`
  (new `session/workingDirectoryGet` remote mirroring set, mapped in Rune; no
  Rune caller today, so the mapping is completeness only). The live
  `speech/follow` / `sessionStatus/follow` streams have recorded
  snapshot-equivalence rationale, not silent degradation: Rune's mic flow is
  capture-then-transcribe over the unary wire and never reads the catalog or
  follows preparation, so no shipped feature waits on `speech/follow`; reading
  dots sync refresh-based over the mapped `session-status/list` snapshot (the
  recorded row 8 divergence). Private-CA hosts remain unsupported (webpki roots
  only) and pairing dies on host restart (manual re-pair), as before.
- Row 60 stays No: split and dock layout customization is an open fork between
  porting a dock framework (`dockkit`-style) and keeping the fixed layout with
  more presets; no toggle is faked in the meantime.
- Row 38 is Yes: the catalog carries 1,291 keys per locale with identical en/zh key sets
  (asserted by the catalog parity test), `scripts/check_i18n.py` passes with an empty
  allowlist, and Settings > General > Language persists the choice and switches
  immediately (scenes `settings-zh` and `chat-zh`). The Simplified Chinese strings are
  agent-drafted; owner review of the zh copy remains a recorded follow-up in the README
  Limits. Host-supplied text (session titles, model and provider names, file paths,
  runtime error strings) stays untranslated data, as do the eight automation
  recommendation prefill prompts and the ask-for-a-review draft, which are instruction
  templates inserted as editable drafts while their displayed labels are localized.
- Rows 117 and 118 are Yes: `scripts/check_a11y.py` passes with zero violations, zero
  exceptions, and zero tab warnings. Tab groups (Settings, Extensions, inspector,
  session Chat/Activity, open-session tabs, terminal tabs, connector transport) and the
  sidebar session list plus inspector tree rove with arrow keys through the framework
  `focus_group` mechanism with `focus_selected` on the active item, covered by
  Runtime-level tests (arrow roving, Enter activation, Escape close). Modal dialogs
  keep the kit modal trap, autofocus their primary field (install-plugin package,
  schedule-create title), close on Escape through the kit `on_close` path, and hand
  focus back to the pre-dialog element captured at the poll edge. The default keyboard
  focus ring is wired from the theme focus token in the entry view
  (`Cx::focus_ring`), and the locked keyboard-map enumeration test stays green.
- Row 90 is Yes: the model picker opens with a search field matching model name, model id, and provider (ranked label/id prefix, then substring, then provider), plus and sliders buttons, Favorites and Recent sections (recents capped at eight successful selections, favorites excluded from Recent), provider groups that collapse when nothing matches, and a no-results state offering Add provider. Each row's reasoning affordance opens an anchored submenu (Default plus the levels that model declares support for: Low, High, and Max on DeepSeek routes, the declared `reasoningEfforts` levels on pi-ai routes, and Default only on id-only models) that checks the effective level, stores the choice per model, and applies it through the same route path as a row click; a stored or carried-over level the target model does not support is dropped before apply, so the restart cannot send it to `initialize`; Ctrl+F toggles the selected model's favorite. The sliders button opens Manage models, where every catalog model carries a visibility toggle; hidden models leave all picker sections until re-enabled, and Back returns with the search text intact. Favorites, recents, hidden marks, and per-model reasoning persist in client-local session state, extended additively so older state files load with empty picker stores. The picker catalog carries no pricing or capability fields, so no Free badge is shown and the submenu footer carries only provider label and route id. Evidence: `model-picker`, `manage-models`, and `providers` scenes (`docs/model-picker.png`, `docs/manage-models.png`, `docs/providers.png`) plus the picker unit and runtime tests. Row 67 stays Yes on the same picker evidence: Settings > Models opens this picker and shows the current route and reasoning. The `integrations-custom-form` scene (`docs/integrations-custom-form.png`, rendered at 900px wide) covers the add-provider form at narrow width: all four protocol pills wrap inside the dialog and each label-plus-hint pair stacks on separate lines.
- Rows 67 and 68 stay Yes: Settings > Models is master-detail, so each provider row opens a detail page with its models (favorite, hidden, and stored reasoning state shown read-only), its tied API-key credential reference (masked status, Set/Replace, and Remove through the credentials wire), and, for patch-managed pi-ai routes, schema-backed edit fields (display name, base URL, credential reference, model ids) saved through the validated profile patch with backup and rollback, plus a two-step removal that refuses to remove the current route's provider. Shipped DeepSeek routes stay read-only (official keeps its credential row; account keeps its sign-in note). Provider-tied references moved here from the Extensions API keys group, which keeps only untied references. The Integrations dialog adds providers end-to-end: Connected rows carry a Default badge on the current route, and Popular, Services, and Custom templates list only pi-ai repertoire routes addable by one credential reference (catalog providers from the generated provider data, plus a hand-declared route with protocol, endpoint, and models); OpenCode Go and OpenCode Zen sit in Popular after OpenRouter: Go keeps the pi-ai catalog route with `OPENCODE_GO_API_KEY`, writes no route endpoint for catalog models, and derives the protocol and endpoint from sibling catalog models when an unknown id is added, while Zen declares `openai-completions` with `https://opencode.ai/inference/openai/v1` itself because `opencode-zen` is not a pi-ai catalog key and uses `OPENCODE_API_KEY`. Its form validates before any profile write and stores an optional typed API key under the form's reference. The dump parser splits pi-ai providers per route, so an added provider appears in the picker under its own id. Evidence: `integrations`, `provider-detail`, and `settings-models` scenes (`docs/integrations.png`, `docs/provider-detail.png`, `docs/settings-models.png`), plus the `integrations-custom-form` and `integrations-opencode-zen-form` scenes (`docs/integrations-custom-form.png`, `docs/integrations-opencode-zen-form.png`), and the `integrations-opencode-go-form` and `integrations-opencode-go-catalog-models` scenes (`docs/integrations-opencode-go-form.png`, `docs/integrations-opencode-go-catalog-models.png`); `providers` and `extensions-installed` re-render byte-identical, plus the provider builder, fixture round-trip, dump-parser, tied-reference, and form-validation tests. The add form also detects advertised models for templates with an endpoint (typed per-protocol failures naming the path tried, manual ids as fallback), auto-detects for the Zen proxy template against its loopback endpoint, and for OpenCode Go lists the installed catalog models instead (no base URL field, no endpoint check, hand-added ids joining the checked models); the SDK patch mounts `llm-zen-proxy` disabled and the proxy template checkbox flips it enabled in the same validated patch write as the route add. Evidence: the `integrations-detected-models`, `integrations-zen-proxy-form`, and `integrations-zen-proxy-unreachable` scenes (`docs/integrations-detected-models.png`, `docs/integrations-zen-proxy-form.png`, `docs/integrations-zen-proxy-unreachable.png`), plus the detection-core, provider-form, profile-patch, and patch-mount tests.
