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

![A finished turn in DSH Rune, dark theme](docs/chat-dark.png)

Full screenshot set: `docs/*.png` on disk — every local image reference in this file is existence-checked by `python3 scripts/check_parity.py`; scene names come from `cargo run -- --list-scenes`.

## What works

See the living checklist in [docs/parity.md](docs/parity.md) (parity counts: 132 Yes / 2 Partial / 2 No across 136 rows; `python3 scripts/check_parity.py` recomputes them) and the screenshots above. Panels (Workspaces, Automation tasks, Extensions, Review, Providers) read their Host stores/APIs on a worker thread; automation actions go through `schedule/edit`/`schedule/run` and plugin changes through the Host plugin manager, never by writing Host stores behind its back.

Automation and plugin changes are Host-owned: the panel reads the durable store and links creation to the schedule tools instead of writing the store directly.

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

The first build compiles Rune and its GPU stack. Every Rune dependency and every `[patch.crates-io]` entry pins one `dev` revision — `python3 scripts/check_parity.py` fails if they diverge (the browser-pane sidecar is the sole exception).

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

Keymap lives in `src/keymap.rs`; the locked-map test (`locked_shortcut_map_is_unchanged`) fails on drift. Customizable commands are Settings > Shortcuts; attach/quit fixed keys stay as coded.

## Headless scenes

Debug builds include Rune's agent tooling. Every scene is a real app state, so a snapshot covers layout, typography, focus, and accessibility without a display server.

```sh
cargo run -- --list-scenes
cargo run -- --scene review --snap out.png --size 1280x820 --scale 2 --theme dark --settle
cargo run -- --scene approval --snap approval.png --size 1280x820
cargo run -- --scene working --tree tree.json
```

Run `cargo run -- --list-scenes` for the current scene list (the code is the list; do not hand-maintain names here). `cargo run` needs a GPU for snapshots; on a headless host use a Vulkan software driver, or inspect the element tree with `--tree` where the renderer can fall back.

## How it is built

Layout is the `src/` tree. Invariants: the bridge keeps all I/O on worker threads and the UI drains typed events in `poll` (never blocks on a pipe; approvals answer from the UI thread so the reader keeps streaming); behaviour with phases is an explicit enum plus one transition path; there is no file or network I/O in a view. The 800-line cap is `scripts/check_line_cap.py` (see Tests).

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

Four stdlib-only checkers live in `scripts/` and resolve paths from their own location, so they run from the repository root as `python3 scripts/check_<name>.py` (`--help` each): `check_parity` (ledger shape, README counts, single Rune rev, stale repo-monorepo paths, local image refs), `check_line_cap` (800-line cap), `check_i18n` (unlocalized UI literals), `check_a11y` (focusable/label on pressable chains).

Coverage inventory is the test names themselves (`cargo test -- --list`); the ignored `runtime::client` smoke boots a real runtime when a complete checkout is present.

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
  labels: catalog key parity (en = zh) is enforced by `cargo test` and unlocalized
  literals by `scripts/check_i18n.py` (allowlist empty). Settings > General > Language
  persists the choice locally and switches immediately; the Simplified Chinese copy is
  agent-drafted pending owner review. Host-supplied text (session titles, model and
  provider names, file paths, runtime errors) stays untranslated data.
- `$DSH_HOME` is shared mutable state: the app enforces exactly one live instance, and profile boot rewrites race on a shared home — never run a second instance or scripted boot against a home a live instance owns; use an isolated temp `DSH_HOME` for headless runs (measured incident: parallel headless polls overwrote `session-state.json`).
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
