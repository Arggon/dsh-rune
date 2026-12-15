# DSH Rune parity matrix

Living inventory of the DSH Web and Desktop surfaces. `Rune` records the current state:

- **Yes** — native surface with equivalent behavior.
- **Partial** — present but narrower than Web/Desktop.
- **No** — absent.

Everything marked No or Partial is in scope. The wave column names the implementation
group; a row closes only when its behavior, tests, scenes, and docs land together.
Evidence for changed rows is recorded in git history.

## Locked decisions (owner decisions, do not relitigate)

- Secondary model-selector entry points stay: Settings > Models ("Change model...") and the Providers panel apply-route flow remain available for changing the route outside a session.
- The composer chip is the only session-chrome model selector. This is accepted as the design; secondary selectors are not session chrome and their existence is not a parity defect.
- Ctrl+K stays mapped to the attach chooser. It is not remapped to the deleted Actions dialog.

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
| 36 | Desktop and system notifications | No | Yes | Yes | S8 |
| 37 | Sounds and attention settings | No | Yes | Yes | S8 |
| 38 | UI language switching | Yes | Yes | Yes | S7 |
| 39 | Theme: light, dark, system | Yes | Yes | Yes | — |
| 40 | Custom palette and density | Partial | Partial | Yes | Parity-achieved (owner decision 2026-12-12): custom palette editing and density do not exist as user settings on Web or Desktop either (plugin ThemeDefinition API + fonts only, both surfaces Partial); Rune accent presets + per-role font size/family match the shipped surface. Building palette/density would lead Web, not close a gap |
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
| 52 | Native directory picker | No | Yes | Yes | — |
| 53 | Open file or directory in app | Yes | Yes | Yes | — |
| 54 | Sidebar terminal | Yes | Yes | Yes | W4 |
| 55 | Multiple terminal tabs | Yes | Yes | Yes | — |
| 56 | Terminal colors, copy/paste, scrollback | Yes | Yes | Yes | — |
| 57 | Session terminal settings | Yes | Yes | Yes | W4 |
| 58 | Right-sidebar docking and resizing | Yes | Yes | Yes | — |
| 59 | Floating session panel | Yes | Yes | Yes | W5 |
| 60 | Split and dock layout customization | Yes | Yes | Yes | W5 |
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
| 82 | Plugin-built pages and custom UI | Yes | Yes | Yes | Browser-pane equivalence (approved 2026-12-12, same basis as row 47) |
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
| 100 | Hunk apply and revert | No | Yes | Yes | R1 |
| 101 | GitHub pull-request review | Yes | Yes | Yes | — |
| 102 | Forge authentication and connections | Yes | Yes | Yes | R2 |

## Desktop shell and platform

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 103 | Native window and quit lifecycle | n/a | Yes | Yes | D1 |
| 104 | Close-to-tray and tray menu | n/a | Yes | Yes | — |
| 105 | Quit interruption confirmation | n/a | Yes | Yes | D1 |
| 106 | About panel | n/a | Yes | Yes | — |
| 107 | Auto-update install and restart | n/a | Yes | Yes | D1 |
| 108 | CLI command install and repair | n/a | Yes | Yes | D2 |
| 109 | Deep links (`dsh://`) | n/a | Yes | Yes | — |
| 110 | Embedded Platform browser | n/a | Yes | Yes | D3 |
| 111 | Microphone access | n/a | Yes | Yes | D3 |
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
| 119 | Session lock and multi-client coordination | Yes | Yes | Yes | X2 (live-proven 2026-12-12) |
| 120 | Sidechat | Yes | Yes | Yes | S3 (tab-open variant) |
| 121 | Read-aloud replies | Yes | Yes | Yes | X1 (remote variant) |
| 122 | Reasoning (CoT) translation | Yes | Yes | Yes | Fragmented variant |
| 123 | Voice setup/preparation UX | Yes | Yes | Yes | Condensed dialog |
| 124 | DeepSeek chat import | Yes | Yes | Yes | Remote variant (live-proven 2026-12-12) |
| 125 | IM bots page | Yes | Yes | Yes | X1 |
| 126 | Worktree creation option | Yes | Yes | Yes | Local variant + host Remote |
| 127 | Forge local git writes | Yes | Yes | Yes | — (owner-approved Yes 2026-12-13) |
| 128 | Computer-use (CUA) consent | Partial | Partial | No | Owner-discarded 2026-12-13: computer-use consent not wanted (headless agent execution via omabox preferred); Rune does not mount it. Premise update at the 0.3.0-rc.2 re-pin (2026-12-14): CUA is now a **builtin** profile surface upstream (experimental -> builtin #10309, cua-mcp profile template #10320, app-cast in packages/computer-use/), so the earlier "not shipped in any profile" premise no longer holds upstream — the row stays No by owner decision, not by upstream absence |
| 129 | Secret masking in transcript | Yes | Yes | Yes | — |
| 130 | Message quotes in composer | Yes | Yes | Yes | Atomic pills |
| 131 | New-session execution environment picker | Yes | Yes | Yes | Browser slice + mounts |
| 132 | Claude Code mods band | Yes | Yes | Yes | Band slice |
| 133 | PWA installability | Yes | n/a | No | Owner-discarded 2026-12-13: PWA installability is web-only (manifest/service-worker/install prompt); no native equivalent is claimed |
| 134 | Home-whale/entry customization | Yes | Yes | Yes | Canvas port |
| 135 | Element picker to chat (Rune-native) | No | No | Partial | Owner decision 2026-12-15: Rune-native element-to-chat reference mode; no shipped Web or Desktop equivalent (Web experimental inspector picker selects log records and refuses text matching, a different semantic deliberately not ported). v1: header toggle + capture layer + text reference into draft composer with local sidecar metadata. Deferred: browser-page and canvas interiors; structured wire block type (remote mapper strips unknown types) |

## Row notes

- Row 40 is Yes (parity-achieved, owner decision 2026-12-12): custom palette
  editing and density settings beyond fonts do not exist as user settings on
  Web or Desktop (plugin ThemeDefinition API plus fonts only; both surfaces
  Partial). Rune's accent presets and per-role font size/family match the
  shipped surface, so the row closes at parity rather than by building a
  Rune-leading feature.
- Row 128: Owner-discarded 2026-12-13: computer-use consent not wanted (headless agent execution via omabox preferred); Rune does not mount it. Premise update at the 0.3.0-rc.2 re-pin (2026-12-14): CUA is now a **builtin** profile surface upstream (experimental -> builtin #10309, cua-mcp profile template #10320, app-cast in packages/computer-use/), so the earlier "not shipped in any profile" premise no longer holds upstream — the row stays No by owner decision, not by upstream absence
- Row 133: Owner-discarded 2026-12-13: PWA installability is web-only (manifest/service-worker/install prompt); no native equivalent is claimed
- Row 135: Owner decision 2026-12-15: Rune-native element-to-chat reference mode; no shipped Web or Desktop equivalent (Web experimental inspector picker selects log records and refuses text matching, a different semantic deliberately not ported). v1: header toggle + capture layer + text reference into draft composer with local sidecar metadata. Deferred: browser-page and canvas interiors; structured wire block type (remote mapper strips unknown types)
