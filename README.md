---
description: "DSH Rune is a native desktop client for DeepSeek Harness drawn with Rune: sessions, workspaces, automation tasks, extensions, code review, providers, approvals, and file changes."
---

# DSH Rune

English | [中文](README.zh.md)

![A finished turn in DSH Rune, dark theme](docs/chat-dark.png)

## Summary

DSH Rune is a native desktop client for DeepSeek Harness. It renders the transcript in Rune,
anomalyco's GPU UI framework: no Electron and no system webview for the main interface, in
one Rust binary. The optional browser pane embeds a Chromium engine sidecar. The design uses
anomalyco's OpenCode design language (Inter, IBM Plex Mono, flat hairlines, spring motion)
with DeepSeek Harness identity: the whale mark, DeepSeek blue, DSH's bluish neutral ramp, and
the Session Spine.

The client drives the `sdk` profile over newline-delimited JSON-RPC on stdio. It reads
persisted session logs directly from `$DSH_HOME`, so existing Harness sessions appear in the
sidebar without an import step.

The same rail now opens the Host's workspaces, automation tasks, and extensions (installed
plugins, discovery, connectors, skills, and profile), and the session header opens a review of
every file a turn changed. All of it uses one navigation
model: the session stays alive while a panel is open.

This is a community client, not an official DeepSeek product. See
[DeepSeek Harness brand usage guidelines](https://github.com/deepseek-ai/deepseek-harness/blob/main/BRAND_GUIDELINES.md).

## Screenshots

| Dark | Light |
| --- | --- |
| ![Finished turn](docs/chat-dark.png) | ![Finished turn in light mode](docs/chat-light.png) |
| ![Working turn with a running tool](docs/working.png) | ![Approval dialog](docs/approval.png) |

| Live streaming |
| --- |
| ![Provisional assistant text before the Working row](docs/streaming.png) |
| ![Agent preset picker with the staged Minimal preset](docs/presets.png) |
| ![Preset composition editor in Extensions Profile](docs/presets-editor.png) |

| Empty | Question | Narrow |
| --- | --- | --- |
| ![Empty state](docs/empty.png) | ![Structured question](docs/question.png) | ![Narrow window](docs/narrow.png) |

| Workspaces | Automation tasks | Extensions |
| --- | --- | --- |
| ![Workspace registry](docs/workspaces.png) | ![Automation tasks](docs/automation.png) | ![Installed plugins in the Extensions view](docs/extensions-installed.png) |

| Review changes | Provider routes | Connector authorization |
| --- | --- | --- |
| ![Review pane with a line diff](docs/changes.png) | ![Provider and model picker](docs/providers.png) | ![Connector authorization dialog](docs/connector-auth.png) |

| Activity | Activity drill-down |
| --- | --- |
| ![Turns, steps, tool calls, and per-turn statistics](docs/activity.png) | ![One step with tool calls and its session-log events](docs/activity-drilldown.png) |

| Inspector | Environment | Attach options |
| --- | --- | --- |
| ![Workspace files and preview](docs/inspector.png) | ![Git, goals, subagents, tasks, and jobs](docs/environment.png) | ![Attach image, file, or workspace reference](docs/attach-chooser.png) |

| Terminal | Settings | Plugin configuration | Account |
| --- | --- | --- | --- |
| ![Interactive PTY terminal](docs/terminal.png) | ![Tabbed settings](docs/settings.png) | ![Plugin settings detail page](docs/extensions-plugin-detail.png) | ![DeepSeek account settings](docs/settings-account.png) |
| ![Models settings with agent presets and subagent routes](docs/settings-models.png) | | | |

| Permission dropdown |
| --- |
| ![Permission dropdown on the composer chip](docs/permission-dropdown.png) |

| Model picker | Manage models |
| --- | --- |
| ![Model picker with search, favorites, and recents](docs/model-picker.png) | ![Manage models visibility list](docs/manage-models.png) |

| Integrations | Provider detail |
| --- | --- |
| ![Integrations dialog with connected providers and add-provider templates](docs/integrations.png) | ![Provider detail page in Settings Models](docs/provider-detail.png) |

| Integrations custom form |
| --- |
| ![Integrations custom-provider form at narrow width with wrapped protocol pills](docs/integrations-custom-form.png) |

| Bundle detail | Bundle not installed |
| --- | --- |
| ![Bundle detail page for a core bundle](docs/extensions-bundle-detail.png) | ![Bundle detail page for a bundle that is not installed](docs/extensions-bundle-detail-not-installed.png) |

| Extensions: Profile | Add connector | File editor |
| --- | --- | --- |
| ![Extensions Profile tab with patch and config paths](docs/extensions-profile.png) | ![MCP connector form](docs/connector-form.png) | ![Workspace file editor](docs/file-editor.png) |

| Feedback dialog | Image attachment | File references | Queued prompt |
| --- | --- | --- | --- | --- |
| ![Category and optional note for a reply rating](docs/feedback-dialog.png) | ![Staged image chip in the composer](docs/attachment.png) | ![Workspace file completion after @](docs/references.png) | ![Queued prompt with edit and remove actions](docs/queued.png) |

| Uploaded file attachment |
| --- |
| ![Uploaded file staged in the composer](docs/attachment-file.png) |

| Failed turn retry |
| --- |
| ![Retry action on a failed turn](docs/retry.png) |

| Sidebar unread |
| --- |
| ![Session marked unread in the sidebar](docs/sidebar-unread.png) |

| Inspector overlay | Narrow inspector |
| --- | --- |
| ![Inspector floating over the session at 1000px](docs/inspector-overlay.png) | ![Inspector overlay at 700px](docs/narrow-inspector.png) |

| Session tabs |
| --- |
| ![Open session tabs above the Chat and Activity tabs](docs/session-tabs.png) |

| Shortcut settings |
| --- |
| ![Keyboard shortcut assignments with fixed attach and quit keys](docs/settings-shortcuts.png) |

| Plan and todos |
| --- |
| ![Todo progress above the composer](docs/todos.png) |

| Runtime diagnostics |
| --- |
| ![Runtime settings with update check and diagnostics](docs/runtime.png) | ![Failed runtime with redacted diagnostics](docs/diagnostics.png) |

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

| Extensions: Discover |
| --- |
| ![Plugin market indexes and search results in Extensions](docs/extensions-discover.png) |

| Market detail |
| --- |
| ![Market entry long description](docs/market-detail.png) |

| Extensions: Connectors | Extensions: Skills |
| --- | --- |
| ![Configured MCP connectors in Extensions](docs/extensions-connectors.png) | ![Host skill inventory in Extensions](docs/extensions-skills.png) |

| Edit connector |
| --- |
| ![Editing a connector](docs/connector-form-edit.png) |

| Failed plugin install |
| --- |
| ![Failed plugin install with retry](docs/install-plugin-failed.png) |

| Plugin install in progress |
| --- |
| ![Plugin install with spec inspection, progress, and cancel](docs/install-plugin-progress.png) |

| GitHub sign-in needed |
| --- |
| ![Pull requests with GitHub sign-in needed badge](docs/review-prs-signin.png) |

| Extensions: Installed (light) | Activity (light) | Activity drill-down (light) | Attach options (light) |
| --- | --- | --- | --- |
| ![Installed plugins in the Extensions view in light mode](docs/extensions-installed-light.png) | ![Turns, steps, and per-turn statistics in light mode](docs/activity-light.png) | ![One step and its session-log events in light mode](docs/activity-drilldown-light.png) | ![Attach options in light mode](docs/attach-chooser-light.png) |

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
  once the history scan finishes, that persisted session opens directly.
  `dsh://extensions/<tab>` opens that Extensions tab (installed, discover, connectors, skills,
  or profile); the legacy names `dsh://plugins`, `dsh://discover`, `dsh://skills`,
  `dsh://connectors`, and `dsh://profile` land on the matching tab. General registers Rune as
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
  session working directory before the first prompt. The workspace label in the session header
  and in the sidebar footer opens Workspaces.
- **Automation tasks.** The Host schedule store is listed with status, repeat kind, next run,
  and delivery target. Pause/Resume, Run now, and Delete use `schedule/edit` and
  `schedule/run` through the Host scheduler, with conflict codes surfaced. New tasks and
  their recommended templates start a session with a ready-to-send instruction for the
  schedule tools.
- **Extensions.** The Installed tab lists every entry in the composed `sdk` profile grouped by bundle with its
  effective state and installed package version, and each row's Configure action opens its
  generated settings form. When the manager reports bundles, Installed groups them under Bundles with
  version, description, selection state, and Select/Deselect through
  `plugins/set-bundle-enabled`; core base and SDK-app bundles are protected. Each bundle row opens a detail page: shipped bundles select and deselect through the plugin manager, catalog bundles open a prefilled install dialog behind **Install bundle**, and core bundles show a note instead of an action. The detail page lists the bundle's members from the composed profile; a bundle outside the composed profile shows an empty state until it is installed. Check updates queries each package's npm registry
  latest version and shows a Registry badge when it differs. When the runtime mounts the plugin manager, install and remove use
  `plugins/install` / `plugins/remove`, Enable/Disable uses `plugins/set-enabled`, and
  `plugins/list` adds the live fiber phase and read-only mark. Without the manager the
  installer falls back to the official `dsh plugin --profile sdk` command on a worker thread.
- **Extensions: Discover.** The Discover tab lists the plugin market's configured JSON or Git index sources through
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
- **Onboarding.** A first-run card covers the main shortcuts and Extensions (installed plugins,
  connectors, and skills), and stays dismissed in session state after **Got it**.
- **Session views.** Chat and Activity are tabs over the same session. Activity derives turns,
  steps, tool calls, durations, and token usage from the persisted event stream and aggregates
  wall time, tool time, cache reads, and output speed per turn. Selecting a step drills down to
  its tool calls and results plus the session-log events covering it, with a filter field; events
  no step covers are listed in an outside-steps section in the overview.
- **Inspector.** A right panel opens workspace files (gitignore-aware, with bounded previews,
  Open in the desktop application, and an Edit action that saves UTF-8 text atomically after a
  workspace path check; Save writes a copy through the native save dialog; dragging its edge
  resizes the dock; PDFs and Office/HTML documents show extracted-text previews and
  render at full fidelity in the browser through Render, and images show through Rune's
  image cache), and an
  Environment tab with git facts, a Goals section holding the active goal and plugin timeline
  reports, subagents that open their child session in a new window, team tasks, and background
  jobs. The session log lives in Activity (see Session views).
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
- **Attach.** The composer's plus button and `Ctrl+K` open an attach-only chooser: Attach
  image, Attach file, and Workspace reference. The model chip in the composer opens the model
  picker, and the permission chip opens Settings → Permissions. Typing `/` lists the session's
  live commands from `commands/list` and completes the selected name; `/goal`, `/plan`,
  `/compact`, and `/permission` run through that slash-command path when the runtime lists
  them. Image paths stage a PNG, JPEG, WebP, or GIF for the next prompt; typing `@`
  completes workspace-relative file paths. Attach file uploads a non-image file to the Host
  and stages its receipt for a durable file block. Several images and files can be staged
  together, each with its own remove control, and Browse… opens the native Zenity chooser.
  Dropping files on the composer stages them the same way, and dropping them on the
  workspace file tree copies them into the workspace.
- **System tray.** A tray icon exposes Show window, Hide to tray, New window, and Quit.
  Closing the main window hides it instead of exiting, and activating the icon restores it.
  Quitting while a turn is active asks for confirmation first.
- **Terminal.** The inspector's Term tab opens an interactive PTY in the session workspace,
  with the shell's screen rendered in Rune and keyboard input forwarded to the child.
  Multiple shell tabs can be opened, switched, and closed independently. Copy writes the
  visible screen to the clipboard and Paste forwards clipboard text into the active shell.
  Older/Newer/Live move through the retained scrollback. General sets the shell path and
  retained line count for new tabs.
- **Settings.** General, Models, Permissions, Config, Account, and Runtime pages cover
  appearance, paths, the active route (Models is master-detail: provider rows open a detail page with models, the tied
  API key, and edit/remove for patch-managed providers, and Add provider opens Integrations), the agent preset roster from `presets/list` with a Make default action and the subagent
  model route picker,
  policy state, generated configuration forms, account status and balances, browser sign-in,
  local sign-out, account notifications with actions and dismiss, declared API-key credentials
  with masked presence, and launch diagnostics. There are no separate Plugins or Profile
  settings pages: plugin management and profile editing live in Extensions. Desktop
  notifications for approvals and failed turns can be toggled. General shows the workspace
  path, repository, and Harness home, opens the workspace in the desktop file manager, and
  can install or repair a `dsh` launcher in `~/.local/bin` that runs the checkout's CLI
  through tsx.
- **Extensions: Skills.** The Skills tab in Extensions lists the Host skill registry with name,
  routing description, when-to-use, source, provider, and model/user invocation flags, with client-side search over those fields. Discovery follows
  the active workspace.
- **Connectors.** Configured MCP client entries appear in the Extensions Connectors tab with
  server name, transport, command or URL, and enabled state, read from the composed profile.
  The tab's Add connector action (also available on the Profile tab) adds MCP entries through
  the profile patch. A runtime that
  mounts the MCP manager adds the live connection state and a Restart action through
  `connectors/list` and `connectors/restart`. A connector waiting for OAuth offers
  Authorize, which starts `connectors/authorize` and shows the browser URL; the runtime mounts
  a loopback host web server for the callback. Cancel attempt and local Sign out use the
  matching SDK methods.
- **Profile configuration.** The Extensions Profile tab shows the patch and config paths,
  opens the raw `cordis.patch.yml` editor (Edit patch), adds MCP connectors (Add connector,
  also on the Connectors tab), and toggles plugins with id-targeted overrides in the patch.
  Saves keep a `.bak`, run `dsh --profile sdk --dump-config`, and restart the runtime only
  when validation passes.
- **Design system.** One inset content card on a page, a 256-point session rail, a 696-point
  transcript column, a 720-point composer dock, and the Session Spine: a hairline per turn
  with a status dot (accent while running, danger on failure).

## Panels

The rail switches between the session and the Host panels; the session keeps its runtime and
resumes normally when it comes back. Panels read on a worker thread; no panel touches a pipe or
a store from the view.

| Panel | Source | Actions |
| --- | --- | --- |
| Workspaces | `$DSH_HOME/storages/workspace.json` | Start a session in a workspace |
| Automation tasks | `$DSH_HOME/storages/schedule.json` | Refresh; Pause, Resume, Run now, and Delete through the Host scheduler; create a task with the agent |
| Extensions | `dsh --profile sdk --dump-config` and Host `plugins/*`, `connectors/*`, `market/*`, and skill APIs | Install or remove a package; browse discovery, connectors, skills, and the profile patch |
| Review | Write/edit result `meta.diffs` | Browse files and hunks; ask for a review |
| Providers | Profile adapter entries | Apply a route and reasoning effort |

Automation tasks are Host-owned: the panel reads the durable store and links creation to the
schedule tools instead of writing the store behind the Host's back; Pause, Resume, Run now,
and Delete go through `schedule/edit` and `schedule/run`. Plugin changes are applied
by `pnpm` in the profile and require the runtime restart the client performs.

## Web parity

This wave moves the session surface closer to the Web GUI while keeping the native client
model. It is not full parity yet; the table records what is native and what still needs work.
The living, complete checklist is [docs/parity.md](docs/parity.md).

Parity counts: 120 Yes / 11 Partial / 4 No across 135 rows.

| Surface | In DSH Rune now | Next |
| --- | --- | --- |
| Chat, Activity | Native tabs over the same events; Activity aggregates per-turn statistics and drills into a step's tool calls and covering session-log events | Markdown rendering of provisional text |
| Workspace files | Inspector tree, bounded previews, atomic text editing, `@` file references, tree-row file actions, and workspace upload with overwrite confirmation | — |
| Goals (under Environment) | Active goal and plugin timeline reports in the inspector Environment tab | Full timeline tree and controls |
| Session log (in Activity) | Covering events in the step drill-down plus an outside-steps section in the overview; bounded, newest-first, searchable | Export from the log view |
| Environment | Branch, worktree, diff counts, goals, subagents, tasks, jobs | Remote environments |
| Attach options and slash commands | Attach image, file, or workspace reference from the plus button or `Ctrl+K`; model and permission chips; `/goal`, `/plan`, `/compact`, and `/permission` through the slash menu | — |
| Terminal | Interactive PTY in the inspector with copy, paste, scrollback, and per-cell colors | — |
| Connectors and MCP | Configured inventory, add form, profile patch install, Host connector API, and OAuth authorization, plus the official connector catalog | — |
| Plugin configuration | Generated forms over `settings/describe` and `settings/mutate` (Configure on Installed rows), plus raw patch editing in Extensions Profile | Structured array/dict editors |
| GitHub code review | Local hunks and review pane | Change requests through a forge provider |
| Settings | General, Models, Permissions, Config, Account, Runtime (profile editing under Extensions Profile), plus the Runtime remote connection | — |

The Web GUI talks to the Host's Typert gateway and WebSocket API and mounts dozens of client
packages; the SDK profile exposes the agent loop, session logs, and a smaller image of the
Host. Full parity means either adopting that Host protocol or implementing each surface
natively. This wave closes the terminal copy, paste, and scrollback gaps and the settings
gaps, and adds validated profile editing, so plugin state and connector entries are changeable
without hand-editing YAML. Structured array and dict editors in plugin
forms remain the next work.

## Run it

Requirements:

- Rust 1.99 or newer (the crate uses edition 2024).
- A separate [DeepSeek Harness](https://github.com/deepseek-ai/deepseek-harness) checkout
  with `node_modules` installed (the SDK profile is launched from TypeScript source through
  `tsx`). This repository is only the Rust client; the runtime is never vendored here.
  Clone the Harness checkout wherever you like and point `DSH_RUNE_REPO` at it (next
  section).
- A Vulkan-capable GPU and a Wayland or X11 session. Rune renders with wgpu and needs no
  system webview.

```sh
DSH_RUNE_REPO=/path/to/deepseek-harness cargo run
```

The first build compiles Rune and its GPU stack. Rune is pinned to a `dev` revision; every
Rune dependency and every `[patch.crates-io]` entry must keep the same revision
(`9a5d05d872a9ee3e07b7fb8f8a37e54f40a2e6d4` today).

The app finds the runtime checkout in this order: `DSH_RUNE_REPO`, the parent of
`DSH_INSTALL_DIR`, an ancestor walk from the working directory, then the current directory.
A complete checkout has `package.json`, `apps/cli/src/bin.ts`,
`apps/cli/src/sdk-source.cordis.patch.yml`, and installed `node_modules`. Without one the
app still opens and shows the offline banner with a Reconnect button.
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
| `Ctrl+,` | Settings (General) |
| `Ctrl+1` | Session |
| `Ctrl+2` | Workspaces |
| `Ctrl+3` | Automation tasks |
| `Ctrl+4` | Extensions |
| `Ctrl+6` | Extensions (Discover) |
| `Ctrl+5` | Review changes |
| `Ctrl+I` | Toggle the inspector |
| `Ctrl+K` | Attach options |
| `Ctrl+Shift+C` | Chat tab |
| `Ctrl+Shift+A` | Account settings |
| `Ctrl+Shift+F` | Plugin configuration forms |
| `Ctrl+Shift+T` | Activity tab |
| `Ctrl+Shift+K` | Fork the current session |
| `Ctrl+Shift+L` | Extensions (Skills) |
| `Ctrl+Shift+U` | Extensions and plugin update check |
| `Ctrl+Q` | Quit; confirms while a turn runs |
| `Ctrl+Shift+S` | Activity tab |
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

Run `cargo run -- --list-scenes` for the current scene list. The scenes cover chat states,
panels, dialogs, settings, review, the terminal, attachments, and pull requests. The unified
surfaces have their own scenes: `extensions-installed`, `extensions-discover`,
`extensions-connectors`, `extensions-skills`, and `extensions-profile` for the Extensions
tabs, `activity` and `activity-drilldown` for the Activity tab and its step drill-down, and
`attach-chooser` for the attach dialog, `extensions-bundle-detail` and
`extensions-bundle-detail-not-installed` for bundle detail pages,
`extensions-installed-search` and `extensions-installed-search-none` for the
Extensions search field (the `zen` match and the no-match empty state),
`integrations-custom-form` and `integrations-opencode-zen-form` for the
add-provider forms at narrow width, and `composer-worst-case` plus
`composer-worst-case-inspector` for the composer at its widest chip load.

`cargo run` needs a GPU for snapshots. On a headless host use a Vulkan software driver, or
inspect the element tree with `--tree` where the renderer can fall back.

## How it is built

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | `AppSpec`, setup, poll |
| `src/entry.rs` and `src/entry/scenes.rs` | Headless entry, keys, deep links, fixture scenes |
| `src/app/` | App state, runtime lifecycle, bridge events, overlays, navigation helpers |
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
| `src/ui/` | Shell, sidebar, session tabs, Activity, inspector (Files, Environment with Goals, Terminal), Extensions (Installed, Discover, Connectors, Skills, Profile), composer, dialogs, settings, panels |

The bridge keeps all I/O on worker threads: a reader, a writer, a stderr ring, a timer, and a
reaper. The UI drains typed events in `poll` and never blocks on a pipe. Approvals and
questions are answered from the UI thread after the dialog decision, so the reader keeps
streaming while a turn waits.

The 800-line file cap is checked by `scripts/check_line_cap.py` (see Tests) and currently
passes with every file at or under the cap. Behaviour with
phases is an explicit enum plus one transition path; the runtime, turn, overlay, and
session-loading states follow that rule.
There is no file or network I/O in a view.

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

Two stdlib-only checkers live in `scripts/` and resolve paths from their own location, so
they run from the repository root or from `apps/rune`:

```sh
python3 apps/rune/scripts/check_parity.py
python3 apps/rune/scripts/check_line_cap.py
```

`check_parity.py` validates every row of `docs/parity.md` and fails when its Yes, Partial,
and No counts differ from the counts stated in this README. `check_line_cap.py` lists every
`src/**/*.rs` file over 800 lines and exits non-zero while any file exceeds the cap.

Unit tests cover launch resolution, frame framing and classification, the event reducer,
approval and question shapes, session-log decoding (including multi-frame zstd and corrupt
tails), workspace and schedule stores, profile dump parsing, package validation, and review
hunk rendering, trajectory aggregation, Activity statistics and drill-down coverage, and workspace scanning. The ignored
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

- Interface language is English plus Simplified Chinese across all UI surfaces and app
  labels: the full catalog (1,325 keys per locale, `scripts/check_i18n.py` allowlist
  empty) backs every surface, Settings > General > Language persists the choice locally
  and switches immediately, and the Simplified Chinese copy is agent-drafted pending
  owner review. Host-supplied text (session titles, model and provider names, file
  paths, runtime errors) stays untranslated data.
- Live assistant text streams while a step runs: provisional reasoning and text render as
  plain text (text at reduced opacity) before the Working row and are replaced by the committed
  message when the step lands. Tool-call arguments accumulate unrendered, and a session joined
  mid-turn shows no provisional text.
- Stopping a turn has no wire method. Stop restarts the runtime, resumes the session, and
  lets the repaired `interrupted` turn close.
- Schedule creation uses the Automation New task structured dialog (`schedule/create`,
  with the recommendation tiles prefilling a new session) or the schedule tools in a
  session. Pause, Resume, Run now, and Delete act through the Host scheduler
  (`schedule/edit` and `schedule/run`).
- Plugin install and remove use the Host plugin manager when the runtime mounts it and
  otherwise fall back to the `dsh plugin --profile sdk` command on a worker thread. Either
  path needs network access and a profile the user owns; the tests do not exercise the network. A failed install keeps the dialog (package, mode, and enabled-after-install choice) with the failure detail and Retry, and removing needs a confirmation click; install progress, cancellation, spec checking, pending-build approval, and recovery of unconfirmed installs are not shown because the SDK wire does not yet expose the plugin manager's Remote surface for them; that Host surface exists and the SDK exposure is deferred.
- Review covers hunks reported by filesystem write/edit tools. Read-only tools, renames, and
  Host-side changes outside those results do not appear.
- Provider routes come from the composed profile; edits to `cordis.patch.yml` need a profile
  refresh (the panels' Refresh button), not a client restart.
- Inspector previews are bounded: text previews cap at 64 KiB, while PDF and Office/HTML
  documents show extracted text in the inspector and render fully in the browser through
  Render (Office files convert to PDF on a worker first). Images show through the image
  cache. Edit saves UTF-8
  text atomically after a workspace path check, and Save a copy writes through the native
  save dialog. The tree respects `.gitignore` and skips noise directories.
- Remote hosts connect through the Host gateway: paste the printed `dsh web` URL in
  Settings > Runtime to pair once (or set `DSH_RUNE_REMOTE_URL` and
  `DSH_RUNE_REMOTE_TOKEN`), and sessions, prompts, approvals, and most admin panels run
  over the gateway. Preset defaults and composition, connector OAuth authorization,
  cwd-scoped skills (list and get), and changing a session's working directory run over
  the gateway in remote mode; the live speech and session-status follow streams are
  covered by snapshot-equivalent reads with recorded rationale, private-CA hosts are
  unsupported, and the terminal and workspace panels stay on the local machine. Pairing
  does not survive a host restart; paste a fresh URL and choose Re-pair.
- Remote environments, merge-request listing for GitLab repositories, mounting the
  experimental forge providers, and the full Web settings backend are not native yet;
  see the parity table. GitHub and GitLab readiness are probed with `gh auth status`
  and `glab auth status` for the repository remote host and shown as a typed badge on
  the Pull requests tab, with hostname-aware sign-in in a terminal.
- The terminal renders per-cell foreground and background colors from the VT parser
  (`Screen::runs` in `src/terminal.rs`), with bold, dim, and italic attributes. Copy, Paste, and Older/Newer/Live scrollback are
  available; connectors can be added, edited, removed, and enabled or disabled in the profile patch (each row also keeps Restart and Authorize), and OAuth authorization runs
  through the SDK runtime loopback server.
- Permission defaults list the presets served in the describe value (the shipped read-only, workspace-write, and danger-full-access when no table is served, plus the current default when a deployment names its own). A deployment-specific preset catalog beyond the served table is not separately listed; danger-full-access always needs a second confirmation click.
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
- Preset selection is explicit-only: the composer preset chip stages a preset for the next
  prompt on a blank session, sent as `agentPreset` and recorded in the session header or an
  `agent-preset/selected` event; resume mounts the recorded preset, and Settings > Models
  persists a new default. Unnamed new sessions keep the host-plane composition and do not
  mount the registry default. The shipped standard, PTC, minimal, and Cordis declarations
  ride as extra patches. Extensions > Profile edits a preset's whole `plugins` list as
  YAML, validates it before writing, saves it as a `preset-<id>` profile-patch override
  through dump validation with rollback, and restarts the runtime to surface the refreshed
  roster, including any new broken diagnostic.
- File drag and drop is supported: dropping on the composer stages images inline and
  other files for upload, and dropping on the inspector file tree copies files into the
  workspace root after an overwrite confirmation. Images also attach from a path: images inline
  into the next prompt and files upload to the Host for a durable file block. The embedded
  browser pane needs its Chromium engine sidecar configured; see
  [browser-engine.md](docs/browser-engine.md). The workspace editor, PTY, and file preview
  are text-first; PDFs and Office documents preview as extracted text in the inspector
  and render fully in the browser through Render.
- One runtime serves one window. New windows are separate Rune processes, each with its own
  runtime, so a second client on the same `$DSH_HOME` is subject to the session lock.
