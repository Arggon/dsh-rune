# DSH Rune parity matrix

Living inventory of the DSH Web and Desktop surfaces. `Rune` records the current state:

- **Yes** — native surface with equivalent behavior.
- **Partial** — present but narrower than Web/Desktop.
- **No** — absent.

Everything marked No or Partial is in scope. The wave column names the implementation
group; a row closes only when its behavior, tests, scenes, and docs land together.

## Sessions and conversation

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 1 | Create and resume sessions | Yes | Yes | Yes | — |
| 2 | Persisted session replay from disk | Yes | Yes | Yes | — |
| 3 | Multiple session tabs | Yes | Yes | Yes | — |
| 4 | Session search and filtering | Yes | Yes | Yes | — |
| 5 | Session rename | Yes | Yes | Yes | — |
| 5a | Session fork | Yes | Yes | Yes | — |
| 6 | Session archive | Yes | Yes | Partial | S1 |
| 7 | Session pinning and grouping | Yes | Yes | Partial | S1 |
| 8 | Unread and activity state dots | Yes | Yes | Partial | S1 |
| 9 | Session export or archive download | Yes | Yes | Yes | — |
| 10 | Share or public deployment link | Yes | Yes | No | S9 |
| 11 | Live prompt streaming | Yes | Yes | Partial | S2 |
| 12 | Markdown, tables, and syntax highlighting | Yes | Yes | Partial | S2 |
| 13 | Code block copy and message copy | Yes | Yes | Partial | S2 |
| 14 | Reasoning disclosure | Yes | Yes | Yes | — |
| 15 | Tool call tree and result inspection | Yes | Yes | Partial | S2 |
| 16 | Approvals | Yes | Yes | Yes | — |
| 17 | Structured user questions | Yes | Yes | Yes | — |
| 18 | Plan mode cards and approval | Yes | Yes | Partial | S3 |
| 19 | Goal bar and goal controls | Yes | Yes | Partial | S3 |
| 20 | Todo list and progress | Yes | Yes | Yes | — |
| 21 | Background jobs panel | Yes | Yes | Partial | S3 |
| 22 | Subagent catalog and continuation | Yes | Yes | Partial | S3 |
| 23 | Agent-team task board | Yes | Yes | Partial | S3 |
| 24 | Workflow-run transcript nodes | Yes | Yes | No | S3 |
| 25 | Deliverables and changed-file cards | Yes | Yes | Partial | S4 |
| 26 | File references and `@` mentions | Yes | Yes | Partial | S4 |
| 27 | Attachments, images, and file upload | Yes | Yes | Partial | S4 |
| 28 | Slash commands and command palette | Yes | Yes | Partial | S4 |
| 29 | Message edit and regenerate | Yes | Yes | Partial | S2 |
| 30 | Like/dislike and feedback dialog | Yes | Yes | Yes | — |
| 31 | Queued prompt editing | Yes | Yes | Yes | — |
| 32 | Context compaction controls | Yes | Yes | Partial | S3 |
| 33 | Token, time, and cache statistics | Yes | Yes | Yes | — |
| 34 | Session log viewer | Yes | Yes | Partial | S1 |
| 35 | Draft persistence across navigation | Yes | Yes | Partial | S1 |
| 36 | Desktop and system notifications | Yes | Yes | Partial | S8 |
| 37 | Sounds and attention settings | Yes | Yes | Partial | S8 |
| 38 | UI language switching | Yes | Yes | No | S7 |
| 39 | Theme: light, dark, system | Yes | Yes | Yes | — |
| 40 | Custom palette and density | Partial | Partial | No | S7 |
| 41 | Responsive and narrow layouts | Yes | Yes | Partial | S7 |

## Navigation and workspace

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 42 | Workspace picker and counts | Yes | Yes | Yes | — |
| 43 | Add, rename, and remove workspaces | Yes | Yes | No | W1 |
| 44 | Workspace default marker | Yes | Yes | Yes | — |
| 45 | Workspace file tree | Yes | Yes | Yes | — |
| 46 | File previews | Yes | Yes | Yes | — |
| 47 | Office, PDF, HTML, and image previews | Yes | Yes | No | W2 |
| 48 | File editing and saving | Yes | Yes | Yes | — |
| 49 | File upload and download | Yes | Yes | Partial | W2 |
| 50 | File drag and drop | Yes | Yes | No | W2 |
| 51 | File actions and save original | Yes | Yes | No | W2 |
| 52 | Native directory picker | Yes | Yes | Partial | W3 |
| 53 | Open file or directory in app | Yes | Yes | Partial | W3 |
| 54 | Sidebar terminal | Yes | Yes | Partial | W4 |
| 55 | Multiple terminal tabs | Yes | Yes | Yes | — |
| 56 | Terminal colors, copy/paste, scrollback | Yes | Yes | Yes | — |
| 57 | Session terminal settings | Yes | Yes | Partial | W4 |
| 58 | Right-sidebar docking and resizing | Yes | Yes | Partial | W5 |
| 59 | Floating session panel | Yes | Yes | No | W5 |
| 60 | Split and dock layout customization | Yes | Yes | No | W5 |
| 61 | Embedded document preview sidebar | Yes | Yes | No | W2 |
| 62 | Browser tabs | Yes | Yes | No | W6 |
| 63 | Left-session tree grouping | Yes | Yes | Partial | S1 |
| 64 | Keyboard shortcut customization | Yes | Yes | No | W7 |

## Settings and configuration

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 65 | General settings | Yes | Yes | Partial | C1 |
| 66 | Plugin settings forms | Yes | Yes | Yes | — |
| 67 | Provider and model configuration | Yes | Yes | Partial | C3 |
| 68 | API keys and credentials | Yes | Yes | Yes | — |
| 69 | DeepSeek account sign-in and sign-out | Yes | Yes | Yes | — |
| 70 | Plan, usage, and billing links | Yes | Yes | Yes | — |
| 71 | Account notifications | Yes | Yes | Partial | C3 |
| 72 | Permission defaults | Yes | Yes | Yes | — |
| 73 | Agent-loop settings | Yes | Yes | Yes | — |
| 74 | Shell settings | Yes | Yes | Partial | C2 |
| 75 | Subagent settings | Yes | Yes | Yes | — |
| 76 | Web search and fetch settings | Yes | Yes | Yes | — |
| 77 | Session-log upload setting | Yes | Yes | Yes | — |
| 78 | Plugin manager: install, retry, compose | Yes | Yes | Partial | P1 |
| 79 | Plugin versions and update checks | Yes | Yes | Partial | P1 |
| 80 | Plugin market discovery | Yes | Yes | Partial | P2 |
| 81 | Plugin recommendations | Yes | Yes | Partial | P2 |
| 82 | Plugin-built pages and custom UI | Yes | Yes | No | P3 |
| 83 | Connector catalog and official connectors | Yes | Yes | No | P4 |
| 84 | Custom connector add/edit/remove | Yes | Yes | Partial | P4 |
| 85 | Connector accounts | Yes | Yes | No | P4 |
| 86 | Skill inventory and management | Yes | Yes | Partial | P5 |
| 87 | Onboarding and welcome notices | Yes | Yes | Yes | — |
| 88 | In-product update check | No | Yes | Partial | D1 |
| 89 | Product telemetry preference | No | Yes | No | C1 |

## Agents, automation, and review

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 90 | Model route picker | Yes | Yes | Yes | — |
| 91 | Agent preset roster | Yes | Yes | Yes | — |
| 92 | Agent preset selection and default | Yes | Yes | No | A1 |
| 93 | Agent preset composition editor | Yes | Yes | No | A1 |
| 94 | Subagent model controls | Yes | Yes | No | A2 |
| 95 | Schedule inventory | Yes | Yes | Yes | — |
| 96 | Schedule create with templates | Yes | Yes | Partial | A3 |
| 97 | Schedule edit, pause, and delete | Yes | Yes | Yes | A3 |
| 98 | Reminders and notifications | Yes | Yes | No | A3 |
| 99 | Local change review | Yes | Yes | Yes | — |
| 100 | Hunk apply and revert | Yes | Yes | Partial | R1 |
| 101 | GitHub pull-request review | Yes | Yes | Yes | — |
| 102 | Forge authentication and connections | Yes | Yes | Partial | R2 |

## Desktop shell and platform

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 103 | Native window and quit lifecycle | n/a | Yes | Partial | D1 |
| 104 | Close-to-tray and tray menu | n/a | Yes | No | D1 |
| 105 | Quit interruption confirmation | n/a | Yes | Partial | D1 |
| 106 | About panel | n/a | Yes | Yes | — |
| 107 | Auto-update install and restart | n/a | Yes | No | D1 |
| 108 | CLI command install and repair | n/a | Yes | Partial | D2 |
| 109 | Deep links (`dsh://`) | n/a | Yes | Yes | — |
| 110 | Embedded Platform browser | n/a | Yes | No | D3 |
| 111 | Microphone access | n/a | Yes | No | D3 |
| 112 | DevTools and diagnostics | n/a | Yes | Partial | D2 |
| 113 | System tray and OS notifications | n/a | Yes | No | D1 |
| 114 | Multi-window support | n/a | Partial | Partial | D3 |

## Cross-cutting

| # | Feature | Web | Desktop | Rune | Wave |
| --- | --- | --- | --- | --- | --- |
| 115 | Product analytics | Yes | Yes | No | X1 |
| 116 | Remote connection and access | Yes | Yes | No | X1 |
| 117 | Accessibility and focus semantics | Yes | Yes | Partial | X2 |
| 118 | Full keyboard navigation | Yes | Yes | Partial | X2 |
| 119 | Session lock and multi-client coordination | Yes | Yes | Partial | X2 |
