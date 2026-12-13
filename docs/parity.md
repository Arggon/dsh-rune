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
| 82 | Plugin-built pages and custom UI | Yes | Yes | Yes | Browser-pane equivalence (approved 2026-12-12, same basis as row 47): installed personalized-page cards offer View page opening the serving Host Web UI in the embedded browser pane at the active remote origin (re-validated, never fabricated); local mode refuses typed for lack of a Web origin |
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
| 119 | Session lock and multi-client coordination | Yes | Yes | Yes | Live-proven 2026-12-12: writer-held across two hosts, both-orders approval contention (same waterfall id on both clients, first answer wins, loser ApprovalCancelled), and kill-mux reconnect with at-most-once replay semantics (host does not re-emit pending waterfalls to a fresh $events subscriber) |
| 120 | Sidechat | Yes | Yes | Yes | Tab-open variant with listing: session-menu Side conversation forks via sidechat/fork, the child opens as a normal session tab, renumbered via Bridge::rename_session; the inspector Side conversations section folds plugin:client-ui-sidechat/forked records from the source log (sourceId-filtered, creation order) with local registration after a successful fork |
| 121 | Read-aloud replies | Yes | Yes | Partial | Remote variant: Listen chip under each committed assistant reply plans via readAloud/plan, streams readAloud/synthesize frames over the mux, and plays paced PCM16 through rune-media AudioOutput (next segment at dispatchBelowMs); Stop cancels the stream. Settings > General voice picker: opening the tab fetches the first readAloud/follow status item (WatchFirst) so the picker lists provider voices and the current selection; selecting saves via readAloud/configure, Listen auditions via readAloud/sample through the same push output (toggling stops any reading first), with sign-in-required/unavailable notices from the cached status and typed credential/unavailable sample failures. Live-audio proof on a real host with a synthesis account/provider is still needed for Yes Owner-run debug 2026-12-13: generic Reading failed traced to launch patch shadowing — rune_patch_arg prefers the vendored apps/rune patch in the checkout over the shipped one, and the EXT vendored copy predated the TTS/read-aloud rows, so the sdk host never mounted readAloud in that run; synced the EXT vendored copy from the shipped patch and hardened notice classification (nested details.code tolerated, typed-toast test). Host protocol re-verified live (plan ok; synthesize sign-in-required without credential, audio frames with API key). Listen in the owner app still needs the synced patch in the checkout Rune launches from, plus a DeepSeek credential in that host DSH_HOME (.env API key or account sign-in), then the owner listen confirmation. |
| 122 | Reasoning (CoT) translation | Yes | Yes | Yes | Fragmented variant: Translate chip under expanded reasoning fragments paragraphs via cotTranslation/translate (blank-line separators, oversize cuts with whitespace backtrack at the Host maxTextChars UTF-16 limit, running tail left incomplete), translates complete fragments sequentially one request at a time, shows progressive translations below the always-visible original, caches per block plus by exact fragment text, and refetches limits on toggle; growing reasoning is re-adopted live (poll-time sweep re-fragments committed text at the current limit, fragment cache shared so only newly completed paragraphs dispatch, running tail stays incomplete until the turn settles, failed blocks stay failed until retry); $on invalidation wired (remote $events emits forward as Event::HostEmit and the six CoT events clear limits + refetch once when a block is shown/pending) — live-host round-trip proven 2026-12-13 (limits snapshot + bing translate en->es returned the translated string); streaming display landed 2026-12-13 (provisional blocks adopted live on the poll sweep, chip renders while running when expanded, completed fragments only dispatch, tail held original until settle); live-host translate round-trip proven Owner-approved Yes 2026-12-13 on strict live criteria (limits+translate round-trip and streaming adoption proven). |
| 123 | Voice setup/preparation UX | Yes | Yes | Yes | Condensed dialog: mic-area setup opens provider rows from speech/catalog (selection, preparation phase/steps), explicit Prepare/Cancel and provider select via speech/configure; microphone device picker (list_audio_input_devices, persisted client-side selection with unknown-id fallback to system default, Default badge) with live 8-segment RMS level preview while the dialog is open (rune-media preview stream, dB −60..0 scale mirroring Web InputLevel); composer capture honors the selected device via AudioInputConfig::device_id. during an active composer capture a scrolling 80-bar amplitude-history waveform renders in the mic area (Web Waveform.tsx mirror: RMS sampled every 50 ms on the poll tick, bar heights 1+min(1,level·5)·17 scaled to the composer chip, opacity ramp 0.25+index/120 left→right, silent bars draw the minimal baseline segment), replacing the earlier 8-segment capture meter; the voice-setup preview keeps its 8-segment dB meter. Remainder: none technical on the row-123 surface — what remains is live proof (real-device capture and a transcription round-trip), shared with the whole voice surface rather than specific to this row |
| 124 | DeepSeek chat import | Yes | Yes | Yes | Remote variant (live-proven 2026-12-12): attach chooser Import DeepSeek chats row (remote mode only; hidden locally where no HTTP upload route exists) — zenity pick → deepseekChatImport/limits maxUploadBytes pre-check refused before read → raw octet-stream POST to /api/deepseek-chat-import/archive?workspaceId= (workspace registered first via workspace/create when needed) with NDJSON progress (done/total) and one typed outcome line, session list refreshed after every attempt (browser mount.ts mirror). Live proof: mounted-host upload of a synthetic v3 export returned progress 0/1→1/1 and outcome ok with the imported session id |
| 125 | IM bots page | Yes | Yes | Yes | Bots tab over imConnector/watch + check; credential writes (create/update/setSecret/removeBot) and the provision QR/link stream (notice + created frames over Plan::Stream, cancel via the generic stream-cancel intercept) ported |
| 126 | Worktree creation option | Yes | Yes | Partial | Local variant: git worktree add/remove/restore in the .agents/worktrees pool with cwd switch via session/working-directory/set; removed checkouts are recorded locally (path, branch, HEAD, repo root) and restored at the recorded directory (branch kept, else recreated at recorded HEAD), calling-session cwd unchanged; host-record READS landed 2026-12-13: `plugin:worktree/created` and `plugin:worktree/entered` records fold from the session log with strict payload validation and owned-boundary recompute at the end-seed cut, plus restore candidates (created paths missing on disk); host-record WRITES wired 2026-12-13: the host worktree service now extends TypertRemoteService with unary worktrees/createRemote/enterRemote/restoreRemote/exitRemote (session-scoped, flat {sessionId, request}), landed in canonical deepseek-harness master (6353c3f) after EXT-first verification and live re-verification against the canonical host (create/exit/enter/restore ok, real plugin records in the session log); Rune dispatch is host-first with ONE silent local fallback only on typed unavailable, never on concrete WORKTREE_* refusals. Remove stays local (no host remove Remote; removal is archive reclamation). Enter/Exit UI actions landed 2026-12-13 (pool rows enter via pool_relative_name; active-session row exits; the shared helper also revives the previously dead pool Remove gate) |
| 127 | Forge local git writes | Yes | Yes | Yes | — Owner-approved Yes 2026-12-13 on strict live criteria (probe PR: add-pending/submit-pending/reply/resolve verified on GitHub). |
| 128 | Computer-use (CUA) consent | Partial | Partial | No | Owner-discarded 2026-12-13: computer-use consent not wanted (headless agent execution via omabox preferred); bundle is not shipped in any profile and Rune does not mount it |
| 129 | Secret masking in transcript | Yes | Yes | Yes | — |
| 130 | Message quotes in composer | Yes | Yes | Yes | Atomic pills: per-turn Quote inserts a blockquote span (UTF-16 coords, persisted DraftQuote sidecar per session) rendered as a removable pill above the composer field; whole-span removal shifts later spans and sync-time maintenance drops invalidated spans; sent text stays plain draft text (wire-identical). Selection-based quoting and summary previews remain unported |
| 131 | New-session execution environment picker | Yes | Yes | Yes | Browser slice + mounts: composer chip and new-session hero chip + popover over environmentOption/state+listDirectories+setSelection+clearSelection with breadcrumb/descend/up-on-error/truncated browser and typed-path sync, picks queued into pending_for_next and transferred to the created/pending-apply session, plus an inspector Environment panel row with committed selection and open/clear; live selection proof landed 2026-12-13 by owner instruction exercising it directly: loopback SSH environment (isolated sshd, temp keys/config, torn down after) listed/browsed via its daemon and setSelection/clearSelection round-tripped cleanly against a mounted host Owner-approved Yes 2026-12-13 (live SSH selection round-trip proven). |
| 132 | Claude Code mods band | Yes | Yes | Yes | Band slice: live watchBand stream above the composer (Box/Text/Button tree, generation-gated press); Text underline rendered as solid span decoration; unnamed props/styles and unknown palette names ignored Owner-approved Yes 2026-12-13 on strict live criteria (populated band tree + pressBand generation bump proven live). |
| 133 | PWA installability | Yes | n/a | No | Owner-discarded 2026-12-13: PWA installability is web-only (manifest/service-worker/install prompt); no native equivalent is claimed |
| 134 | Home-whale/entry customization | Yes | Yes | Yes | Pixel-whale canvas port: bundled breach atlas (137 frames 192x108, 12 cols) decoded once; transparent at rest behind the empty state, blank-click (or keyboard) plays the 5.7s/24fps ripple alternating dot and code fills clipped by atlas alpha, theme-ink repaint, reduced-motion/hidden/decode-failure stop cleanly; static brand whale unchanged. Web hero morph slot (SMIL swim paths) not ported — canvas layer is the row's surface |
## Row notes

- Row 120 is Partial (tab-open variant): the session menu gains a "Side conversation" item (`dialogs.session_menu.side_conversation`, en+zh) that forks the source session through the `sidechat/fork` wire (`Bridge::sidechat_fork` in `src/runtime/client/requests.rs`; endpoint/request/value pinned at `client-ui-sidechat/lib/typert.remote-client.d.ts:14,22`, host semantics in `fork.ts`: cut at the latest stored event, running turn included) and opens the returned child as a normal session tab through the existing pending-session path (`pending_session` + history scan / saved tabs, `src/app/sidechat.rs`). Gating mirrors the Web client refusals that Rune can check locally: the action is disabled (menu button `disabled`) and refuses with a typed notice unless the session exists (active, saved, or history-listed), the runtime phase is ready, and the session is not writer-held (`block_if_held`); there is no local `origin` model, so the Web subagent/side-source refusals stay Host-enforced (`gateway/bad-request`) and surface through the typed fork error. Fold outcomes mirror Web's `control.ts`: `session/fork-unavailable` maps to the no-started-turn notice, `session/workspace-attach-failed` still opens the published child, and every other failure notifies without touching the draft or session. Not ported (named remainders): the right-sidebar side-conversation section/tab (`section.tsx`/`views.tsx`), the fork-record listing (`plugin:client-ui-sidechat/forked` records and the `sideConversations` projection), and the numbered child-title rename. Remote-mode `sidechat/fork` mapping landed in the bridge core (`mapping.rs` `Plan::Unary` arm + golden test); local-mode passthrough depends on the local server registering the method. Tests: pure result parse, no-dispatch gating (no bridge, unknown/empty id, not-ready, held), dispatch+fold with a recording fake backend (single in-flight fork, child pending, draft untouched), and error folds (fork-unavailable, workspace-attach, foreign-id passthrough).

- Row 127 is Partial (local CLI writes slice): Rune runs local forge writes through the recorded subprocess path (no Remote bridge, no wire). Pure argv builders in `src/forge.rs` (`git add -- <path>`, `git restore --staged -- <path>`, `git restore -- <path>`, `gh pr create` / `glab mr create`, `gh pr comment <n> --body` / `glab mr note create <n> --message`) are unit-tested with pinned argv; `gh` shapes were verified against `gh pr create --help` / `gh pr comment --help` (gh 2.107), `glab` shapes are documentation-pinned (glab absent in the build environment, builder tests pin the shape). Create-output URL/number extraction (`parse_created_url`, `number_from_created_url`) is golden-tested. App wiring in `src/app/forge.rs` runs each write synchronously with stdin nulled (a CLI prompt fails fast instead of hanging), surfaces typed toast errors, never touches draft/session, and refreshes the PR list after a successful create. UI in `src/ui/review.rs`: Stage/Unstage per reviewed file in the diff-pane header, a two-step discard (first tap arms with `review.discard_confirm` + danger styling, second tap runs `git restore`), a two-step Create PR/MR button in the Pull-requests tab, and a plain comment composer per PR row (two-step Post). The changes-tab stage/unstage buttons run immediately (non-destructive); discard, create, and comment need the second tap. Confirmation uses the permission-dropdown two-step precedent (inline arm in `app.expanded`, label change + primary/danger styling, disarm on proceed/cancel) because the `confirm_dialog` modal path needs an `Overlay` variant in out-of-scope files; Remote review threads and submit-review landed over the generic Bridge as the `forgePanel/reviewThreads|reviewThreadWrite|reviewSubmit` review-page twins (all unary; pure parsers/builders in `src/forge/threads.rs`, mapping arms + Bridge shims, per-request thread cache + fold in `src/app/forge/threads.rs`, threads section with reply/resolve/submit in `src/ui/review/threads.rs`). The head-sha fence comes from the CLI listing (`headRefOid`/`sha`, `PullRequest.head_sha`), a successful host read, or the `forgePanel/follow` stream, never fabricated: the first remote thread request for the active session lazily opens the follow stream (flat `{sessionId}`; `Plan::Stream` reusing the stream_thread/readAloud-cancel plumbing, shim `forge_panel_follow`, pure `parse_panel_state` in `src/forge/threads.rs` reading `changeRequests[].snapshot.headSha`, fold in `src/app/forge/threads.rs` reseeding fences by exact-URL join to the CLI rows, cancel on session switch, one open per activation with no reopen on error), which registers the host `forge.watch` per bound change request so polls keep host snapshots warm; a cold or absent namespace still degrades to a typed unavailable note with the CLI comment composer as fallback. Row 127 remains Partial: the session-scoped twins and track binding landed (session-first dispatch of `forgePanel/track` + `changeRequestReview`/`changeRequestReviewWrite`, one silent review-page fallback on a typed unavailable answer, track once per (session,url) cleared on session switch), and the follow-stream warming slice opens `forgePanel/follow` so host snapshots stay warm; live-proven 2026-12-12 against a mounted host with a real PR (track ok, follow warmed, changeRequestReview returned viewer/threads/viewerCanReview for the PR head). Live write proof landed 2026-12-13 against a throwaway probe PR created for the purpose (#1, closed+branch deleted after): track ok, follow warmed, `changeRequestReview` fresh read ok, and `forgePanel/reviewSubmit` with `{kind:"review", event:"comment"}` returned `{ok:true,url:"...#pullrequestreview-6320226797"}` with the review visible on GitHub as COMMENTED by the owner. A hand-built `{kind:"comment"}` write was correctly refused `gateway/input-invalid` (no such union kind; the wire write kinds are reply/resolve/edit-comment/delete-comment/add-pending/submit-pending/discard-pending, and a plain review goes through `reviewSubmit`). Remaining: a live reply/resolve round-trip on an existing thread and the session-scoped submit twin if the wire grows one; a successful `glab mr create` refreshes the same PR list, since MR listing landed on the shared `load_pull_requests` path.

- Row 131 is Partial (wiring slice): the composer gains an execution-environment chip beside the permission chip, hidden entirely when the Host reports no hosts and no committed selection (Web parity), opening a popover modeled on `dialogs/permission.rs` with the host list (`displayName`), a typed absolute-cwd field, and the directory browser below, plus a "Use this machine (local)" clear entry when a selection exists. The browser renders the listing's crumbs (the `EnvironmentDirectory` ancestry from the root to the listed level, inclusive) as click-to-navigate breadcrumb buttons, descends on directory rows, shows the current-path label with a "Use this directory" action committing that path through the existing `setSelection` flow, and stays synced with the typed-path field (which keeps its Apply confirm). A truncated listing shows the host-worded hint (`dialogs.environment.truncated`, en+zh). Browsing resets on dialog open to the committed selection cwd for the shown host, else `startDirectory` (Web `EnvironmentOption.tsx` starts at `startDirectory`); every navigation refetches with no client cache, mirroring Web's refetch-on-navigate. Wire pinned from source: `environmentOption/state|listDirectories|setSelection|clearSelection` (generated tables `lib/typert.remote-client.d.ts:28-33`, types `src/types.ts:8-56`); flat wire args (no `request` wrapper), passthrough results. Remote mapping is four unary arms in `src/runtime/remote/mapping.rs` (builders in `mapping/plans.rs`); Bridge shims `environment_state/list_directories/set_selection/clear_selection` in `src/runtime/client/requests.rs` mirror `speech_*`/`cot_*`. App state in new `src/app/environment_selection.rs`: pure parsers for state/listing/selection, refresh-based state reads (session open + chip open, no polling), and a deferred apply queue. Spike decision: the host `session` Typert lookup configured in `session-controller/src/agent.ts` resumes a stored session (live or persisted observation) or fails `session/not-found` for unknown ids, and `toolEnvironments.set()` (`tool-environment/src/service.ts`) + `selection.ts` append `workspace-root/change` on that resolved Session — so `setSelection` cannot materialize a locally minted Rune session id before the first prompt creates the host record. Apply-point: queue `{handle,cwd}` while state is unresolved and dispatch `setSelection` right after the first successful prompt response, fire-and-forget (typed dropdown error on failure, send never blocked); once state is `Ready` the selection dispatches immediately. Up-on-error: a `not-a-directory` list failure keeps its host `parent` (`string|null`, null at the environment root) from the error details; the popover then offers an Up button navigating to that parent, disabled when the parent is null. Not claimed: the new-session hero mount and the session-panel environment row (`client/mount.ts` registers `conversation.hero.options` and `conversation.session.panel.environment.row`; Rune mounts only the composer chip), live host proof against a registered second environment (documented as an ignored fixture test in `environment_selection.rs`), and local-mode availability (depends on the local server registering `environmentOption/*`). Tests: parse fixtures, hide-when-empty gating, pending-apply fold with a recording fake backend, mapping goldens, and browser navigation (crumb/descend targets, up incl. root-null, truncated propagation, use-this-directory args, open-reset).

- Row 132 is Partial (live band slice): the composer dock gains a mods band above the card rendering the Host's current `SurfaceSnapshot` tree (`claudeCodeMods/watchBand` stream; `pressBand` unary with the snapshot generation). Transport is the existing `Plan::Stream` (readAloud precedent): stream items fold as successive `Event::Response`s under the watch id and cancellation rides the generic `readAloud/cancel` intercept — no backend fork. Wire pinned from `claude-code-mods/lib/typert.remote-client.d.ts` (`agentId` is the `SessionId`) and `src/types.ts:115-135`; app state in `src/app/claude_code_mods.rs` (pure parse: null tree hidden, nested Box/Text/Button, unknown node types degrade to children, unknown props ignored; stale generations drop and stale presses are refused client-side); rendering in `src/ui/composer/band.rs` mirrors Web `Band.tsx` (Box row/column + padding/gap x4 + border color, Text palette/bold/dim/italic/underline (underline as solid `TextDecoration` span decoration over the run's full byte range, inherited through nested Text/Box/Button like CSS `text-decoration`), Button label + `[hotkey]` hint, pressable only with an `actionId`). The watch opens on runtime-ready/resume and cancels on session switch/new session; a namespace error (the host ships `claudeCodeMods` only via a source-overlay patch, in no shipped profile) hides the band with no retry. Live-proven 2026-12-13 against a mounted host with the source overlay: `watchBand` streamed `{generation:1, tree:null}`, then after a completed turn generation 2 carried the Token Weather band tree (Box row with forecast Text spans: icon/word, percent of context, tokens/window, sparkline). Live-proven 2026-12-13: blast-radius drew Proceed/Cancel on a held risky command and `pressBand {a0}` advanced the snapshot (generation bump, tree cleared); unknown palette names remain ignored (underline is single/solid like Web via Rune `TextDecoration::underline` + `El::text_decoration` in rev 91e2fb8, verified against `El::double_underline` which paints double strokes) against a profile mounting the mods namespace.

- Row 129 is Yes: sent user messages draw recognized credentials masked in the timeline user bubble, including its file-reference text segments and the queued-message bubble, through the hand-rolled scanner in `src/secret_mask.rs` (no regex dependency) ported from Web's `ui-secret-mask`: the 25 prefixed formats and JWT shape in `credential-formats.ts` (model-service `sk-` with a digit in the first 256 run characters, Google AIza exactly 35, GitHub/GitLab/npm/Hugging Face tokens, AWS/Alibaba/Tencent key IDs with their word-boundary and length bounds, Slack, Stripe, webhook secret), private-key blocks (BEGIN/END lines and line breaks kept, body masked, one-line blocks masked whole), and address passwords (scheme ≤16 chars, user name ≤256, password masked fully). Prefixed credentials keep their first 8 characters and draw one `*` per remaining character; passwords draw one `*` per character; overlapping candidates join the earliest candidate under its mask. Masking is display-only (the stored message and any copy keep the original), matching Web; the model fold layer is untouched, so the host and model still see the original text. Not masked, matching Web's UserText-only surface: assistant prose and reasoning, tool cards (a credential in tool output still draws as written — `src/ui/tool_card.rs` is the would-be point), session titles, previews, and the unsent composer. Web's per-value reveal eye control is ported: each credential run in user/queued bubbles carries an eye toggle (localized secret.reveal/hide labels, checked state) holding the raw value per (session, turn, segment); edited text re-masks because the held raw no longer matches, and every mount starts masked. Mask runs keep their characters in the drawn text for copy/AT parity; copy actions still read the stored original. Free-form passwords and `name=value` assignments stay plain, as in Web. Tests: 12 golden tests in `secret_mask.rs` port the `secret-rule.client.spec.ts` and e2e cases (formats, negatives, address/password semantics, key blocks incl. CRLF/truncated/one-line/>4000-char bodies, overlap joins, identity on credential-free text).
- Row 83 is Yes: Extensions > Connectors lists the official connector catalog (connectors/catalog over the embedded official-bundles catalog: localized title and description per entry) below configured servers; Install runs plugins/install and installed entries show Installed, after which the normal connector rows and Authorize path apply. The catalog is generated at build time, so its freshness follows the serving build (recorded drift risk in the SDK method doc).
- Row 81 is Yes: plugin-recommendation cards render from action-cards/describe catalog text (cached per card; available/installable/refused), installable connectors offer Connect through plugins/install, installed connectors link to Extensions, and failed builds list their pending install scripts with Approve. Personalized-page cards (row 82) send create/cancel/undo/restore with the {slot, customLocation} payload through action-cards/act. Row 82 is Yes under the browser-pane equivalence definition approved 2026-12-12 (same basis as row 47): when a personalized-page card reaches installed/kept phase, Rune offers a View page action (`action_card.view_page`, en+zh) that opens the serving Host's Web UI in the embedded browser pane at the active remote origin — re-validated via `validate_origin`, cross-checked against the active remote profile so a stale attached origin never opens — because the create result carries application status only and there is no per-page path; in local mode, which has no Web origin, the action refuses with the typed `notify.page_view_unavailable_local` notice instead of fabricating a localhost URL. Native slot rendering in Rune is unported by definition and remains the named remainder.
- Row 98 is Yes: the Host `schedule/changed` event forwards as the empty `schedule.changed` SDK notification (protocol, server, TypeScript and Python clients), Rune refetches the automation catalog on it (re-requesting when a catalog request is already in flight), and schedule-sourced user-message deliveries refresh the catalog and post a desktop notification only while the window is unfocused. Recorded choice: delivery notifications follow the informational pattern (unfocused only), like turn completion.
- Row 100 is Yes under the recorded Rune-native guarded definition: revert replaces the recorded post-image with the recorded pre-image where the current file contains that text exactly once, and apply is the inverse; zero or multiple occurrences, empty or no-change sides, and binary or oversized files refuse in the confirmation dialog without writing. Batch revert runs newest-first and batch apply oldest-first. Writes go through the atomic workspace write after a confirmation dialog; the applied/reverted mark is client-local pane state, because apply/revert is a filesystem effect (like a terminal edit) and records no session event; the recorded review collection is stale after an operation. Web's hunk controls were not found in current Web code, so this definition is the Rune contract rather than a Web port.
- Row 65 is Yes under the scoped definition that separately tracked rows keep their own rows: language switching is row 38, shortcuts are row 64, and permission defaults are row 72, so they are not re-claimed here. The closable General content is complete: the Developer tools toggle (`ui-settings.enabled`), Action cards toggle (`action-cards.enabled`), Transcript view, Performance & usage, and Link opening (all `ui-chat`), and Enter while busy (`ui-conversation.busyEnter`) are hand-written General rows with revision-fenced mutate and fold-back over namespaces the SDK profile now registers; per-role font size landed earlier. Rune-local effects: busy-Enter steers the queued prompt when set to steer, chat links open in the embedded browser or externally per Link opening, Transcript view hides reasoning under compact and expands it under verbose, Performance compact drops cache-read detail, Developer tools off hides the Environment inspector tab, and Action cards off suppresses card actions. A namespace the runtime does not serve shows as Not served.
- Row 96 is Yes: Automation's New task opens a structured create dialog (timing discriminated controls for at/after/every/daily/weekly/cron/rrule, zone and weekday fields for clock kinds, target current-session/new-once/fresh) submitting schedule/create, and the empty catalog shows the Web task manager's eight recommendation tiles with the same new-session prefill prompts. Creation options such as an agent preset for new sessions use the Host defaults (the dialog carries no preset field).
- Row 86 is Yes under the recorded definition (management has no Web/UI referent because no host enable/disable exists, so the closable content is inventory plus detail plus search): the Skills tab inventories Host skills with client-side search, and each row opens a detail view rendering the skill body from skills/get (when-to-use and source shown; the resource base stays host-side by SDK design).
- Row 102 is Yes under this definition: subprocess forge readiness parity. Rune probes the forge CLI for the repository remote's host on a worker thread — `gh auth status --hostname <host>` for GitHub hosts and `glab auth status --hostname <host>` for hosts naming gitlab (gitlab.com or a self-hosted gitlab host) — with failures typed Ready/Unauthenticated/Unavailable, shows the typed badge on the Pull requests tab, and signs in with `gh auth login --hostname <host> --web` or `glab auth login --hostname <host>` in a terminal. Recorded decision, unchanged: Rune uses the CLI-subprocess path rather than mounting the experimental forge providers in the sdk profile, so full forge-provider bundle connections are explicitly out of this row's definition. The pull-request list runs the forge's own CLI on both kinds: `gh pr list --json …` for GitHub and `glab mr list --output json --per-page 30` for GitLab (kind from the readiness probe, same worker thread, same `PullRequest` rows via `parse_glab_mr_list` mapping `iid`→number, `web_url`→url, `source_branch`→head_ref, `author.username`→author, `draft`/`work_in_progress`→draft). The `glab` argv/JSON shape is pinned from the GitLab CLI docs/API schema and golden-tested, not live-verified (glab absent in the build environment). Forge-bundle connections remain the named remainder if a stricter reading is required later.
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
- Row 10 stays Partial (path b: owner prerequisites named; Liveshare hidden behind
  a flag, owner decision 2026-12-13). Verified on the current Web build: no
  Liveshare button is reachable — the bundle is opt-in, shipped profiles mount no
  liveshare layer, and its client face mounts the Share action only when the
  owner host actually serves `liveshareShares/*`. Rune now mirrors that exactly:
  `sdk-rune.cordis.patch.yml` keeps the `liveshare-share-host` row present but
  `disabled: !!js process.env.DSH_RUNE_LIVESHARE !== '1'` (same pattern as the Zen
  proxy row), so the plugin does not run and nothing surfaces until the owner
  opts in. Live probe (temp home, ephemeral port, minimal web-profile overlay):
  `liveshareShares/relay` answers `{}`, `testRelay` reports no saved address, and
  `identity` hard-refuses `liveshareShares/relay-url-required` — there is no
  deployment default Relay anywhere in the tree, and no public Relay URL exists in
  the shipped docs/code. Creating a share additionally requires a verified owner
  credential for the saved Relay, which only the Web dialog's browser sign-in flow
  obtains (window navigation plus polling over same-origin routes Rune does not
  drive). Exact prerequisites to close: set `DSH_RUNE_LIVESHARE=1` (plus the
  `LIVESHARE_*` identity envs / `$DSH_HOME/.env`) when launching, save a Relay
  address, and complete the owner sign-in once per Relay; then the Rune slice is
  the SDK shares wire plus remote mapping plus a Share dialog (link text with copy
  and the credential warning; no fabricated link in the meantime).
- Row 40 is Yes (parity-achieved, owner decision 2026-12-12): custom palette
  editing and density settings beyond fonts do not exist as user settings on
  Web or Desktop (plugin ThemeDefinition API plus fonts only; both surfaces
  Partial). Rune's accent presets and per-role font size/family match the
  shipped surface, so the row closes at parity rather than by building a
  Rune-leading feature.
- Row 112 is Yes: the Electron DevTools equivalent is the headless tooling set (--trace/--tree/--scene/--snap) plus Settings > Runtime diagnostics (phase, Rune version, SDK profile path, harness home, browser-engine status, redacted stderr with Copy stderr and Copy report); a fatal runtime failure writes one bounded redacted report file under rune/diagnostics on the transition, and the Activity session-log viewer serves as the session-log scene.
- Row 111 stays Partial: the composer mic control maps permission (typed denied copy, no audio captured), captures through the framework AudioInputStream to a 16 kHz mono PCM WAV (golden-tested encodeWave port), and now transcribes through the SDK `speech/transcribe` wire (protocol, server, TypeScript and Python clients; catalog, configure, prepare, and cancel-preparation ride the same slice), inserting the transcript into the composer draft only. The sdk-rune patch mounts the speech provider registry, the credential-free local SenseVoice recognizer (model downloads on first prepare), the DeepSeek cloud recognizer, and the speech Remote controller; the wire is proven end to end in tests with stub providers at the controller boundary and typed errors (intake limits 4 MiB / 120 s, provider failures) pass through without touching the draft. The row stays Partial because no live provider path is exercised yet: SenseVoice's first-use model download and a DeepSeek credential (owner DeepSeek account sign-in or API key in the Rune profile home) are the two live options, and neither was run here. Rune's client now also carries the full speech wire (`speech/catalog`, `speech/configure`, `speech/prepare`, `speech/cancel-preparation` shims with a golden-tested catalog parser): opening the mic fetches the catalog once, and when the resolved provider still reports `unprepared` the client dispatches `speech/prepare` for it before any capture round, folds the prepare ack into one catalog refetch (the wire emits no preparation progress event; the catalog is the state source), and cancels the preparation when capture stops mid-flight — failures surface on the existing typed mic paths and never touch the draft; an already-prepared provider takes the unchanged capture-then-transcribe path. Live proof completed by the owner 2026-12-13 on the real app: mic button requested permission, captured speech, transcribed it (slow on first use: cloud round-trip plus cold provider model) and inserted the transcript into the composer draft. SenseVoice local transcription was additionally proven at worker level against the bundled model earlier in this session (assets download verified on disk; the host spawn-layer failure for local inference inside the EXT checkout is recorded separately and does not block this row, whose live path ran through the prepared provider). Row 111 -> Yes. Platform honesty: Linux grants capture on open (PipeWire/PulseAudio, no fake prompt); macOS permission comes from the framework Recorder TCC state; the pinned Recorder file backend has no Linux or Windows port.
- Row 123 is Yes (condensed dialog): the mic-area setup opens provider rows from `speech/catalog` (selection, preparation phase/steps) with explicit Prepare/Cancel and provider select via `speech/configure`; the microphone device picker (`list_audio_input_devices`, persisted selection with unknown-id fallback, Default badge) shows a live 8-segment RMS preview while open, and the composer capture honors the selected device. Live proof completed by the owner 2026-12-13 on the real app (mic capture to draft transcription works end to end; first-use latency noted). The pre-existing note claiming only a prepare-trigger slice was stale and is superseded by the table.
- Row 107 Yes (live-published 2026-12-13): the owner wall is cleared for the client path. The first GitHub Release `v0.1.0` was published from commit `63e10b3a831d173d1ba0cd90753f2a5da9b30b41` with assets `dsh-rune` (101864600 bytes, sha256 `e8f070f359ea5958bfb4624c68840b120db3f428f256b3d16361d38d27d750f7`) and `stable.json` uploaded binary-then-feed-last; the public feed at `https://github.com/Arggon/dsh-rune/releases/download/v0.1.0/stable.json` was re-downloaded and matches the staged feed byte-for-byte, and the public binary re-download matches the feed size and SHA-256 exactly. Configure `DSH_RUNE_UPDATE_URL=https://github.com/Arggon/dsh-rune/releases/download/v0.1.0` (the client appends `/stable.json`); unconfigured installs stay silent with a fail-loud not-configured row, as before. The update client itself is complete (static JSON feed per channel, scheduled poll with backoff and jitter, verified download, atomic replace, restart with the active session); a pre-publish live-download bug (HTTP body read as UTF-8 text, corrupting real binaries) was found and fixed with a non-UTF8 binary test. Signing: none required beyond the verified SHA-256, per the recorded owner decision. Multi-window stale-process limitation: each Rune process replaces only its own executable file; other running windows keep their in-memory image until restarted (row 114 covers the window model). Remaining operator step for future releases: build, upload binary first and `stable.json` last, and verify check/install/restart on a clean machine before bumping the feed version.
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
  capture-then-transcribe over the unary wire, reads the catalog once per mic-open (plus one refetch per prepare/configure/cancel ack) to run its prepare trigger, and never follows a preparation stream, so no shipped feature waits on `speech/follow`; reading
  dots sync refresh-based over the mapped `session-status/list` snapshot (the
  recorded row 8 divergence). Private-CA hosts remain unsupported (webpki roots
  only) and pairing dies on host restart (manual re-pair), as before.
- Row 60 is Yes (dockkit shell wiring complete): the `ui-dockkit` engine
  (types/tree/operations/planner/geometry/constraints/sequence/spring/initial)
  drives the Rune inspector surface. `SessionState` persists
  `dock_by_session: BTreeMap<String, LayoutState>` (serde-defaulted, additive)
  plus `sidebar_width: Option<f32>` (default = theme `SIDEBAR_W` 256, clamped
  200-420 on use). Restore validates references mirroring
  `ui-sidebar-right/persistence.ts:validateReferences` (root reachable, split
  sizes sum to 1 with child-count sizes, every pane tab exists exactly once,
  active-tab consistency, floats are rect-carrying single-tab float panes,
  `activePaneId` is a pane, nothing unvisited); invalid entries are dropped
  per session, never panicking the load. Sessions without an entry seed from
  the current inspector tabs (one docked pane, Files/Environment/Terminal
  tabs, `kind="inspector"`, `contentId="inspector:<kind>"`, active = the
  session's current `inspector_tab`), preserving the single-inspector look.
  Rendering walks the layout from `rootId`: `SplitAxis` row/column with
  fractional grow weights, panes with a minimal tab strip over the existing
  inspector bodies, dividers that drag through `plan_resize_split` +
  `clamp_sizes` (span fed by `on_layout`, min fraction 0.12; live preview,
  one recorded `Resize` at release), floats that drag by their tab strip
  (`MoveFloat` via `moved_rect`/`legal_float_rect`) and resize by their
  bottom-right corner (`ResizeFloat` via `resized_rect`, engine minimum
  220x140), with the same preview-then-record release discipline and an
  unfloat button (`plan_unfloat_pane` to the active dock pane). Undo/redo
  history is per-session runtime state in `SessionState::dock_history`
  (`#[serde(skip)]`, never serialized — Web persists only the layout and
  restores with `EMPTY_HISTORY` in `persistence.ts`); every dock mutation
  (split, float, unfloat, tab focus/close, divider/float drags) records one
  intent through `sequence::record`, drags recording one net op at release
  against the drag-start base, focus runs collapsing into one step. Undo
  (Ctrl+Z, `dock-undo`) and redo (Ctrl+Shift+Z, `dock-redo`) are catalog
  commands in `keymap.rs` (primary modifier; text fields keep their own
  Ctrl+Z because the runtime routes a focused field's keys first), with
  undo/redo buttons in the dock chrome when the stack is non-empty; empty
  stacks leave the keys unhandled. Wired ops: split-right (new pane seeded
  with Files, split capped at 4 dock panes), tab focus (syncs
  `app.inspector_tab`), tab close+settle+neighbour focus as one recorded
  intent, float, unfloat, float move/resize, divider resize, undo/redo.
  The docked outer drag still resizes the whole inspector when the layout
  is a single pane; with multiple panes the inner dividers own resizing
  and the outer handle hides. Sidebar width drags on its right edge
  (docked only) and persists `sidebar_width`. Scene `dock-split` added.
  Preset check: no `BoardLayout`/preset concept exists in Web
  `ui-sidebar-right` or `ui-dockkit` beyond `LayoutState` itself (grep
  zero hits), so there is no preset UI to mirror; Rune validates the full
  engine tree rather than Web's two-child row-root restriction.
  Counts move 114 Yes / 17 Partial / 4 No -> 115 Yes / 16 Partial / 4 No.
- Row 38 is Yes: the catalog 1,562 per locale with identical en/zh key sets
  (asserted by the catalog parity test), `scripts/check_i18n.py` passes with an empty
  allowlist, and Settings > General > Language persists the choice and switches
  immediately (scenes `settings-zh` and `chat-zh`). The Simplified Chinese strings are
  agent-drafted; owner review of the zh copy remains a recorded follow-up in the README
  Limits. Host-supplied text (session titles, model and provider names, file paths,
  runtime error strings) stays untranslated data, as do the eight automation
  recommendation prefill prompts and the ask-for-a-review draft, which are instruction
  templates inserted as editable drafts while their displayed labels are localized.
  Baseline breadth note: Web carries 8 locales {de, en, es, fr, ja, pt, ru, zh}
  (`packages/client/locale/src/locales/`); Rune ships en + zh only, so this row is
  Yes for the shipped en/zh surface, not for Web's full locale set.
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
- Row 122 remainder (live re-adoption): `update_cot_block` in `src/app/cot_translation.rs` mirrors Web `ReasoningTranslation.update` (`translation.ts:44-114`, `TranslationBody.tsx:44`): growth/settle re-fragments at the current limits, keeps the fragment-text cache (only newly completed fragments dispatch), keeps `failed` until retry, and re-keys an in-flight request onto the adopted block. Adoption fires on chip press paths and on the poll sweep (`sync_cot_live_blocks`, after `drain_read_aloud`) for committed items; provisional (uncommitted) streaming reasoning renders chip-less, so mid-stream adoption applies to committed blocks, and `$on` invalidation is now wired for the remote backend: `$events` emit frames forward as `Event::HostEmit` (previously dropped at `backend.rs`), the six CoT events (settings/document-updated, llm/adapters-updated, deepseek-account/session-expired, deepseek-account/model-sign-in-required, credentials/record-updated, credentials/reference-updated) clear CoT limits and refetch once when a block is expanded or pending (an in-flight limits request is left to land fresh); settings/document-updated also re-requests settings under the Ready-arm gating, the other five plus llm/models-updated and permission-presets/catalog-changed re-request settings surfaces and host state when visible, plugin-manager/changed, plugin-market/changed and cordis/dynamic-package/retract refresh host state, and schedule/changed refetches the automation catalog. Remaining no-op by design: approval/request and user-questions/request (already waterfall frames), the plugin-manager/install-* family (typed PluginInstallState on stdio; host-state refresh on remote), agent-preset/selected, commands/change, goal/activation-changed, web/providers-changed, api-session/* and cordis/inspect-query*/request-run* (no single existing refresh callable; Web handlers re-read bespoke stores Rune folds from responses/polls), and unknown names. The stdio backend is unchanged (no generic notify path; its typed notifications already cover schedule/jobs/plugin-install). Tests: growth-only-new-fragment, settle-completes-tail, failed-until-retry, unchanged no-op, in-flight migration, toggle adoption, poll sweep adoption+settle.
- Row 131 mounts (hero + panel): the new-session hero (empty state) gains the same environment chip, gated like the composer chip (visible while hosts are unknown or a pick is pending, hidden once known-empty), opening the same popover anchored at the hero; picks queue into `pending_for_next` and transfer to the created session's pending-apply slot (or drain at its first prompt fold; opening an existing session drops the pick). The inspector Environment tab gains a panel row after the workspace card showing the committed selection (`<host> · <cwd>` or the local-machine copy) with open/clear actions. Deviations vs Web slots: hero is visible during the initial Unknown window (the fetch entry point), and the panel row is a compact card rather than the inline order-10 row. No new locale keys (existing `dialogs.environment.*` copy reused).
