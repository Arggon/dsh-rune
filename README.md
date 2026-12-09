---
description: "DSH Rune is a native desktop client for DeepSeek Harness drawn with Rune: sessions, workspaces, automation tasks, plugins, code review, providers, approvals, and file changes."
---

# DSH Rune

English | [中文](README.zh.md)

![A finished turn in DSH Rune, dark theme](docs/chat-dark.png)

## Summary

DSH Rune is a native desktop client for DeepSeek Harness. It renders the transcript in Rune,
anomalyco's GPU UI framework: no Electron, no Chromium, one Rust binary. The design uses
anomalyco's OpenCode design language (Inter, IBM Plex Mono, flat hairlines, spring motion)
with DeepSeek Harness identity: the whale mark, DeepSeek blue, DSH's bluish neutral ramp, and
the Session Spine.

The client drives the `sdk` profile over newline-delimited JSON-RPC on stdio. It reads
persisted session logs directly from `$DSH_HOME`, so existing Harness sessions appear in the
sidebar without an import step.

The same rail now opens the Host's workspaces, automation tasks, and composed plugins, and the
session header opens a review of every file a turn changed. All of it uses one navigation
model: the session stays alive while a panel is open.

This is a community client, not an official DeepSeek product. See
[DeepSeek Harness brand usage guidelines](../../BRAND_GUIDELINES.md).

## Screenshots

| Dark | Light |
| --- | --- |
| ![Finished turn](docs/chat-dark.png) | ![Finished turn in light mode](docs/chat-light.png) |
| ![Working turn with a running tool](docs/working.png) | ![Approval dialog](docs/approval.png) |

| Empty | Question | Narrow |
| --- | --- | --- |
| ![Empty state](docs/empty.png) | ![Structured question](docs/question.png) | ![Narrow window](docs/narrow.png) |

| Workspaces | Automation tasks | Plugins |
| --- | --- | --- |
| ![Workspace registry](docs/workspaces.png) | ![Automation tasks](docs/automation.png) | ![Composed plugins](docs/plugins.png) |

| Review changes | Provider routes | Connector authorization |
| --- | --- | --- |
| ![Review pane with a line diff](docs/changes.png) | ![Provider and model picker](docs/providers.png) | ![Connector authorization dialog](docs/connector-auth.png) |

| Trajectory | Statistics |
| --- | --- |
| ![Turns, steps, and tool calls](docs/trajectory.png) | ![Per-turn time and token statistics](docs/statistics.png) |

| Inspector | Environment | Actions |
| --- | --- | --- |
| ![Workspace files and preview](docs/inspector.png) | ![Git, subagents, tasks, and jobs](docs/environment.png) | ![Composer actions](docs/actions.png) |

| Terminal | Settings | Plugin configuration | Account |
| --- | --- | --- | --- |
| ![Interactive PTY terminal](docs/terminal.png) | ![Tabbed settings](docs/settings.png) | ![Generated plugin settings form](docs/settings-config.png) | ![DeepSeek account settings](docs/settings-account.png) |

| Profile patch | Add connector | File editor |
| --- | --- | --- |
| ![Validated profile patch editor](docs/profile-editor.png) | ![MCP connector form](docs/connector-form.png) | ![Workspace file editor](docs/file-editor.png) |

| Feedback dialog | Image attachment | File references | Queued prompt | Skills |
| --- | --- | --- | --- | --- |
| ![Category and optional note for a reply rating](docs/feedback-dialog.png) | ![Staged image chip in the composer](docs/attachment.png) | ![Workspace file completion after @](docs/references.png) | ![Queued prompt with edit and remove actions](docs/queued.png) | ![Host skill inventory](docs/skills.png) |

| Uploaded file attachment |
| --- |
| ![Uploaded file staged in the composer](docs/attachment-file.png) |

| Failed turn retry |
| --- |
| ![Retry action on a failed turn](docs/retry.png) |

| Plan and todos |
| --- |
| ![Todo progress above the composer](docs/todos.png) |

| Runtime diagnostics |
| --- |
| ![Runtime settings with update check and diagnostics](docs/runtime.png) |

| Plugin recommendation | Markdown, code, and copy |
| --- | --- |
| ![Action card recommending a plugin](docs/action-card.png) | ![Markdown table, highlighted code, and Copy code](docs/markdown.png) |

| Embedded browser |
| --- |
| ![Embedded Chromium pane showing Example Domain](docs/browser.png) |

| About DSH Rune |
| --- |
| ![About panel with version and runtime paths](docs/about.png) |

| API keys |
| --- |
| ![Config page listing API-key presence and masked values](docs/credentials.png) |

| Discover |
| --- |
| ![Plugin market indexes and search results](docs/discover.png) |

| Market detail |
| --- |
| ![Market entry long description](docs/market-detail.png) |

| Pull requests |
| --- |
| ![GitHub pull requests in the Review page](docs/pull-requests.png) |

| Pull request diff |
| --- |
| ![Unified diff for one pull request](docs/pull-diff.png) |

| Pull request review |
| --- |
| ![Comment review for one pull request](docs/pr-review.png) |

| Line-level review comment |
| --- |
| ![Inline review comment with file and line](docs/pr-inline.png) |

## What works

- **Sessions from disk.** `$DSH_HOME/sessions/<workspace>/<id>/session.v4.jsonl.zstd` is
  decoded on a worker thread (multi-frame zstd included) and replayed through the same event
  reducer the live runtime uses. Opening a persisted session and sending resumes it first.
  The rail supports search, a pinned section, Today/Yesterday/This week/Older groups, local archive,
  unread marks, renaming, Markdown and persisted-archive export, forking at the latest completed
  turn, and a right-click menu that can
  open a saved session in a separate Rune window.
- **Deep links.** Launch with `dsh-rune --session <id>` or `dsh-rune dsh://session/<id>`;
  once the history scan finishes, that persisted session opens directly. General registers Rune as
  the desktop `x-scheme-handler/dsh` through a `.desktop` entry and `xdg-mime`.
- **Live turns.** Prompt, queued input, step activity, tool calls and results, reasoning,
  token usage, retries, compactions, commands, subagent notices, and turn-end failures.
  Completed replies expose Copy and Helpful / Not helpful actions; ratings are stored in the
  shared session log through the message-feedback service, with a category and optional note
  in the feedback dialog. Queued prompts can be edited, removed, or steered into the
  running turn.
  The `todo/write` projection renders as a Plan strip above the composer with done count and
  per-item state. `action-card` fences become recommendation cards with an Enable plugin action. A failed turn exposes Retry, which submits the Host's empty continuation prompt. Every
  completed turn exposes Edit prompt and Regenerate: both fork at the prior turn's closing seq
  and replay the edited or original prompt in the child session.
- **Approvals and questions.** `approval/request` renders one-operation Allow/Reject; the
  `ask_user_question` tool renders structured options. Unanswered dialogs fail closed.
- **Model routes.** `deepseek-flash` and `deepseek-v4-pro` are offered; changing the route
  restarts the runtime and resumes the session on the new route. The picker reads the
  composed profile, so every enabled provider appears, with its reasoning efforts.
- **Workspaces.** The Host's project directories are listed with their session counts and
  default marker. **Add workspace** picks a directory with the native chooser and appends it
  to the Host store; each row can rename or remove it. Starting a session in one sets the
  session working directory before the first prompt.
- **Automation tasks.** The Host schedule store is listed with status, repeat kind, next run,
  and delivery target. Pause/Resume, Run now, and Delete use `schedule/edit` and
  `schedule/run` through the Host scheduler, with conflict codes surfaced. New tasks and
  their recommended templates start a session with a ready-to-send instruction for the
  schedule tools.
- **Plugins.** Every entry in the composed `sdk` profile is grouped by bundle with its
  effective state and installed package version. Check updates queries each package's npm registry
  latest version and shows a Registry badge when it differs. When the runtime mounts the plugin manager, install and remove use
  `plugins/install` / `plugins/remove`, Enable/Disable uses `plugins/set-enabled`, and
  `plugins/list` adds the live fiber phase and read-only mark. Without the manager the
  installer falls back to the official `dsh plugin --profile sdk` command on a worker thread.
- **Bundles.** When the manager reports bundles, Plugins groups them under Bundles with
  version, description, selection state, and Select/Deselect through
  `plugins/set-bundle-enabled`. Core base and SDK-app bundles are protected.
- **Discover.** The plugin market lists configured JSON or Git index sources through
  `market/list-indexes`, adds or removes sources with `market/set-indexes`, and searches the selected index
  through `market/search`; Details reads the entry's long description through
  `market/read-detail` and renders its Markdown. Category chips filter the search. Results show title, package, default version, installation status,
  and description; Install passes the entry's default spec to `plugins/install`.
- **Review.** Write, edit, and apply-patch results carry their applied hunks; the review pane
  collects them per file and renders added, removed, and context lines. The Pull requests tab
  runs `gh pr list` in the repository, shows draft/review state, opens a PR in the browser,
  loads its unified diff through `gh pr diff`, submits an approve or comment review through
  `gh pr review`, opens a prefilled line comment by clicking an added diff line and posts it
  through the GitHub review API, starts
  `gh auth login` in a terminal tab for GitHub sign-in, or starts a session asking the agent to
  review it.
- **Onboarding.** A first-run card covers the main shortcuts and Discover, and stays dismissed
  in session state after **Got it**.
- **Session views.** Chat, Trajectory, and Statistics are tabs over the same session. The
  trajectory derives turns, steps, tool calls, durations, and token usage from the persisted
  event stream; statistics aggregate wall time, tool time, cache reads, and output speed.
- **Inspector.** A right panel opens workspace files (gitignore-aware, with bounded previews,
  Open in the desktop application, and an Edit action that saves UTF-8 text atomically after a
  workspace path check; Save writes a copy through the native save dialog; dragging its edge
  resizes the dock; PDFs and Office/HTML documents render
  text previews through pdftotext or LibreOffice and images through Rune's image cache),
  timeline reports and goals, a searchable session event log, and an environment card with git facts,
  subagents that open their child session in a new window, team tasks, and background jobs.
- **Copy.** Replies and each fenced code block have their own Copy action.
- **Browser.** The embedded Chromium pane opens arbitrary HTTP(S) URLs with a tab bar, address
  field, back/forward/reload, and Copy-free page input. Usage and top-up links open here instead
  of the system browser. **Host UI** opens the configured Web client, so plugin-built pages and
  remote or Liveshare viewer URLs render in the same pane; set `DSH_WEB_URL` for a non-default
  Host URL. The engine is the on-demand OpenCode Browser Engine sidecar: set
  `OPENCODE_BROWSER_ENGINE_BIN` in a debug build, or compile with
  `OPENCODE_BROWSER_ENGINE_SOURCE` and `OPENCODE_BROWSER_ENGINE_TRUST`; see
  [browser-engine.md](docs/browser-engine.md) for acquisition, trust, and the Linux sandbox caveat.
- **Drafts.** Unsent composer text is saved per session and restored after switching,
  opening another window, or restarting.
- **Actions.** The composer's plus button and `Ctrl+K` open Model, Timeline and inspector,
  Goal, Plan, Compact, Permission, Attach image, Attach file, and Settings. Goal and
  permission prefill the composer; Plan and Compact run through the native command path.
  Typing `/` lists the session's live commands from `commands/list` and completes the
  selected name. Image paths stage a PNG, JPEG, WebP, or GIF for the next prompt; typing `@`
  completes workspace-relative file paths. Attach file uploads a non-image file to the Host
  and stages its receipt for a durable file block.
- **System tray.** A status-notifier icon exposes Show window, Hide to tray, New window, and Quit.
  Closing the main window hides it instead of exiting, and activating the icon restores it.
  Quitting while a turn is active asks for confirmation first.
- **Terminal.** The inspector's Term tab opens an interactive PTY in the session workspace,
  with the shell's screen rendered in Rune and keyboard input forwarded to the child.
  Multiple shell tabs can be opened, switched, and closed independently. Copy writes the
  visible screen to the clipboard and Paste forwards clipboard text into the active shell.
  Older/Newer/Live move through the retained scrollback. General sets the shell path and
  retained line count for new tabs.
- **Settings.** General, Models, Permissions, Plugins, Config, Account, Runtime, and Profile
  pages cover appearance, paths, active route, the read-only agent preset roster from
  `presets/list`, policy state, plugin counts, generated configuration forms, account status
  and balances, browser sign-in, local sign-out, account notifications with actions and dismiss,
  declared API-key
  credentials with masked presence, and launch diagnostics. Desktop notifications for approvals and failed turns can be toggled, and
  General can browse for a workspace directory, open it in the desktop file manager, and
  install or repair a `dsh` launcher in `~/.local/bin` that runs the checkout's CLI through
  tsx.
- **Skills.** The Host skill registry is listed with name, routing description, source,
  provider, and model/user invocation flags. Discovery follows the active workspace.
- **Connectors.** Configured MCP client entries appear under Plugins with server name,
  transport, command or URL, and enabled state, read from the composed profile. A runtime that
  mounts the MCP manager adds the live connection state and a Restart action through
  `connectors/list` and `connectors/restart`. A connector waiting for OAuth offers
  Authorize, which starts `connectors/authorize` and shows the browser URL; the runtime mounts
  a loopback host web server for the callback. Cancel attempt and local Sign out use the
  matching SDK methods.
- **Profile configuration.** Settings → Profile opens the raw `cordis.patch.yml` editor, adds
  MCP connectors, and toggles plugins with id-targeted overrides. Saves keep a `.bak`, run
  `dsh --profile sdk --dump-config`, and restart the runtime only when validation passes.
- **Design system.** One inset content card on a page, a 256-point session rail, a 696-point
  transcript column, a 720-point composer dock, and the Session Spine: a hairline per turn
  with a status dot (accent while running, danger on failure).

## Panels

The rail switches between the session and four Host panels; the session keeps its runtime and
resumes normally when it comes back. Panels read on a worker thread; no panel touches a pipe or
a store from the view.

| Panel | Source | Actions |
| --- | --- | --- |
| Workspaces | `$DSH_HOME/storages/workspace.json` | Start a session in a workspace |
| Automation tasks | `$DSH_HOME/storages/schedule.json` | Refresh; create a task with the agent |
| Plugins | `dsh --profile sdk --dump-config` | Install or remove a package |
| Review | Write/edit result `meta.diffs` | Browse files and hunks; ask for a review |
| Providers | Profile adapter entries | Apply a route and reasoning effort |

Automation tasks are Host-owned: the panel reads the durable store and links creation to the
schedule tools instead of writing the store behind the Host's back. Plugin changes are applied
by `pnpm` in the profile and require the runtime restart the client performs.

## Web parity

This wave moves the session surface closer to the Web GUI while keeping the native client
model. It is not full parity yet; the table records what is native and what still needs work.
The living, complete checklist is [docs/parity.md](docs/parity.md).

| Surface | In DSH Rune now | Next |
| --- | --- | --- |
| Chat, Trajectory, Statistics | Native tabs over the same events | Token streaming when the SDK exposes deltas |
| Workspace files | Inspector tree, bounded previews, and atomic text editing | Uploads and file references |
| Timeline | Goals and plugin timeline reports | Full timeline tree and controls |
| Session log | Bounded, newest-first event list | Filtering and export |
| Environment | Branch, worktree, diff counts, subagents, tasks, jobs | Connector accounts and remote environments |
| Actions | Model, Plan, Compact, Goal, Permission, Settings | Session export archive |
| Terminal | Interactive PTY in the inspector | Colors, copy/paste, scrollback |
| Connectors and MCP | Configured inventory, add form, profile patch install | Host connector API, OAuth |
| Plugin configuration | Generated forms over `settings/describe` and `settings/mutate`, plus raw patch editing | Array/dict editors and field reset |
| GitHub code review | Local hunks and review pane | Change requests through a forge provider |
| Settings | General, models, permissions, plugins, configuration forms, runtime, profile | Account, remote connection |

The Web GUI talks to the Host's Typert gateway and WebSocket API and mounts dozens of client
packages; the SDK profile exposes the agent loop, session logs, and a smaller image of the
Host. Full parity means either adopting that Host protocol or implementing each surface
natively. This wave closes the terminal and settings gaps and adds validated profile editing,
so plugin state and connector entries are changeable without hand-editing YAML. OAuth connector
authorization and structured per-plugin forms remain the next Host-bound work.

## Run it

Requirements:

- Rust 1.99 or newer (the crate uses edition 2024).
- A DeepSeek Harness checkout with `node_modules` installed (the SDK profile is launched
  from TypeScript source through `tsx`).
- A Vulkan-capable GPU and a Wayland or X11 session. Rune renders with wgpu and needs no
  system webview.

```sh
cd apps/rune
cargo run
```

The first build compiles Rune and its GPU stack. Rune is pinned to a `dev` revision; every
Rune dependency and every `[patch.crates-io]` entry must keep the same revision
(`9a5d05d872a9ee3e07b7fb8f8a37e54f40a2e6d4` today).

The app finds the runtime checkout in this order: `DSH_RUNE_REPO`, the parent of
`DSH_INSTALL_DIR`, an ancestor walk from the working directory, then the current directory.
It runs:

```text
node --import tsx/esm apps/cli/src/bin.ts --profile sdk \
  --patch apps/cli/src/sdk-source.cordis.patch.yml
```

with the checkout root as the child's working directory and `TSX_TSCONFIG_PATH` set. `pnpm`
is deliberately not used: its banner would corrupt the JSON-RPC stream.

## Configure

| Variable | Default | Meaning |
| --- | --- | --- |
| `DSH_RUNE_REPO` | auto-detected | Harness checkout containing `apps/cli` and `node_modules` |
| `DSH_RUNE_WORKSPACE` | current directory | Session working directory passed to `initialize` |
| `DSH_RUNE_PROVIDER` | `deepseek-official` | Provider route mounted by the runtime |
| `DSH_RUNE_MODEL` | `deepseek-flash` | Model id for new sessions |
| `DSH_RUNE_EFFORT` | provider default | Reasoning effort: `off`, `low`, `high`, or `max` |
| `DSH_HOME` | `~/.dsh` | Harness home for credentials, profiles, and session logs |
| `DSH_RUNE_NODE` | auto-detected | Node executable when it is not on `PATH` |

`deepseek-official` needs a DeepSeek API key in the runtime environment. On a machine signed
in to DeepSeek, `DSH_RUNE_PROVIDER=deepseek-account` uses the account grant. Model errors are
shown in the transcript with actionable copy; the raw provider detail is not hidden.

## Keys

| Keys | Action |
| --- | --- |
| `Ctrl+N` | New session |
| `Ctrl+B` | Toggle the session rail |
| `Ctrl+,` | Settings |
| `Ctrl+1` | Session |
| `Ctrl+2` | Workspaces |
| `Ctrl+3` | Automation tasks |
| `Ctrl+4` | Plugins |
| `Ctrl+6` | Discover |
| `Ctrl+5` | Review changes |
| `Ctrl+I` | Toggle the inspector |
| `Ctrl+K` | Actions menu |
| `Ctrl+Shift+C` | Chat tab |
| `Ctrl+Shift+A` | Account settings |
| `Ctrl+Shift+F` | Plugin configuration forms |
| `Ctrl+Shift+T` | Trajectory tab |
| `Ctrl+Shift+K` | Fork the current session |
| `Ctrl+Shift+L` | Skills inventory |
| `Ctrl+Shift+U` | Check plugin updates |
| `Ctrl+Q` | Quit; confirms while a turn runs |
| `Ctrl+Shift+S` | Statistics tab |
| `Ctrl+Shift+X` | Terminal tab |
| `Enter` | Send |
| `Shift+Enter` | New line |
| `Escape` | Close the open dialog (approvals answer `cancelled`) |

## Headless scenes

Debug builds include Rune's agent tooling. Every scene is a real app state, so a snapshot
covers layout, typography, focus, and accessibility without a display server.

```sh
cargo run -- --list-scenes
cargo run -- --scene review --snap out.png --size 1280x820 --scale 2 --theme dark --settle
cargo run -- --scene approval --snap approval.png --size 1280x820
cargo run -- --scene working --tree tree.json
```

Scenes: `empty`, `chat`, `review`, `changes`, `working`, `approval`, `question`, `models`,
`settings`, `settings-models`, `settings-profile`, `offline`, `light`, `workspaces`,
`automation`, `plugins`, `providers`, `trajectory`, `statistics`, `inspector`, `environment`,
`actions`, `terminal`, `profile-editor`, and `connector-form`.

`cargo run` needs a GPU for snapshots. On a headless host use a Vulkan software driver, or
inspect the element tree with `--tree` where the renderer can fall back.

## How it is built

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | `AppSpec`, setup, poll, keys, scenes |
| `src/app.rs` | App state, runtime lifecycle, bridge events, overlays |
| `src/runtime/` | Launch discovery, stdio JSON-RPC transport, approvals, shutdown |
| `src/history.rs` | Bounded zstd/JSONL session discovery and replay |
| `src/dsh_state.rs` | Host workspace, schedule, plugin, and provider readers |
| `src/review.rs` | Tool diff narrowing and unified line diffs |
| `src/trajectory.rs` | Turns, steps, tools, statistics, and Host records from events |
| `src/workspace_files.rs` | Gitignore-aware file tree, previews, and git facts |
| `src/terminal.rs` | PTY session, screen snapshots, and input |
| `src/connectors.rs` | MCP connector inventory and profile paths |
| `src/host_state.rs` | SDK `plugins/*` and `connectors/*` projection |
| `sdk-rune.cordis.patch.yml` | Loopback OAuth callback server and preset registry for the SDK runtime |
| `src/profile_config.rs` | Validated profile patch read, write, backup, and entry builders |
| `src/model/` | Session, turn, and item model; event reducer; fixtures |
| `src/theme.rs` | Design tokens, type scale, metrics, springs |
| `src/brand.rs` | Whale mark and `DSH | Rune` wordmark |
| `src/ui/` | Shell, sidebar, tabs, timeline, inspector, composer, dialogs, settings, profile, panels |

The bridge keeps all I/O on worker threads: a reader, a writer, a stderr ring, a timer, and a
reaper. The UI drains typed events in `poll` and never blocks on a pipe. Approvals and
questions are answered from the UI thread after the dialog decision, so the reader keeps
streaming while a turn waits.

Files stay under Rune's 800-line cap. Behaviour with phases is an explicit enum plus one
transition path; the runtime, turn, overlay, and session-loading states follow that rule.
There is no file or network I/O in a view.

## Tests

```sh
cargo test
```

Unit tests cover launch resolution, frame framing and classification, the event reducer,
approval and question shapes, session-log decoding (including multi-frame zstd and corrupt
tails), workspace and schedule stores, profile dump parsing, package validation, and review
hunk rendering, trajectory aggregation, statistics, and workspace scanning. The ignored
`runtime::client` smoke test boots a real runtime when a complete checkout is present. The
terminal suite covers parser snapshots, a real PTY printf round trip, resize, dirty state, and
idempotent close; connector parsing is tested against real dump fixtures; profile patch
builders are tested for id-targeted overrides, connector entries, duplicate refusal,
backup/restore, and a real CLI validation round trip; the SDK host records are parsed and
bounded before they reach the views.

```sh
DSH_RUNE_REPO=/path/to/deepseek-harness cargo test -- --ignored
```

## Updating Rune

1. Pick a new `anomalyco/rune` `dev` revision and update every Rune dependency and patch to
   the same revision.
2. Run `cargo check` and confirm there is no `Patch ... was not used` warning and no second
   copy of Rune in `cargo tree`.
3. Re-render the scenes above and compare them with `docs/`.

## Limits

- The SDK profile commits one assistant message per model step and exposes no token deltas.
  The client shows activity as it happens (turns, tool calls, results) and commits the whole
  message when the step lands; it does not fake typing.
- Stopping a turn has no wire method. Stop restarts the runtime, resumes the session, and
  lets the repaired `interrupted` turn close.
- The automation panel is read-only: the SDK exposes no schedule mutation, so creation and
  edits go through the schedule tools in a session. Run-now, pause, and delete are absent.
- Plugin install and remove need `pnpm`, network access, and a Profile the user owns,
  `~/.dsh/profiles/sdk`; they are not exercised against the network by the tests.
- Review covers hunks reported by filesystem write/edit tools. Read-only tools, renames, and
  Host-side changes outside those results do not appear.
- Provider routes come from the composed profile; edits to `cordis.patch.yml` need a profile
  refresh (the panels' Refresh button), not a client restart.
- The inspector is read-only: files preview at most 64 KiB and cannot be edited; the tree
  respects `.gitignore` and skips noise directories.
- Per-plugin settings, connector installation and OAuth, remote environments, forge change
  requests, and the full settings backend are not native yet; see the parity table.
- The terminal renders plain text from the VT parser, without per-cell color, copy/paste, or
  scrollback; connectors can be added through the profile patch, but OAuth authorization
  remains Host-bound.
- Profile editing is raw YAML with composition validation only: it does not type-check every
  plugin config, and environment secrets entered in the connector form are stored in plain
  YAML. Enabling a Conditional entry overrides its gate only when the loader accepts the id.
- The live phase and SDK-backed toggle require a runtime that implements the host-management
  methods. Older SDK runtimes still list the composed profile and use the profile patch
  fallback; connector state then shows only the configured entry.
- OAuth authorization needs a browser and the credentials service, and Sign out deletes only
  the local grant; it does not revoke tokens at the provider. The callback server binds an
  ephemeral loopback port and exists only while the Rune-owned runtime runs.
- DeepSeek account sign-in opens the Platform browser flow and returns through the same
  loopback server; account sign-out removes only the local grant and keeps API keys.
- The preset roster is informational: the runtime enables the preset registry for inventory,
  but the SDK server still composes each session from its configured route rather than a
  selected preset. The shipped standard, PTC, minimal, and Cordis declarations ride as extra
  patches, with standard as the registry default.
- File attachments, drag/drop, the browser pane, and a multi-window command palette are not
  part of this version. Image attachments are staged from a path; the workspace editor, PTY,
  and file preview are text-first.
- One runtime serves one window. A second client on the same `$DSH_HOME` is subject to the
  session lock.
