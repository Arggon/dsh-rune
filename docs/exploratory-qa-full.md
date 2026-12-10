# Full exploratory QA pass

Date: 2026-12-10 (local, UTC-3). Worktree
`/home/arggondev/Projects/deepseek-harness/.agents/worktrees/dsh-69397111-928c`,
branch `dsh-69397111-928c`. Baseline HEAD `8d7a2a87bc` ("docs(rune): record
inspector image preview evidence for rows 46 and 51"); final code HEAD
`e17e03c2093b8e01c4e3c8f7ac69fc686ab383c7`. Commit range `8d7a2a87bc..e17e03c209`,
starting with `deb077d676` (22 commits inclusive, listed at the end). Baseline parity
113 Yes / 6 Partial / 1 No across 120 rows, and baseline `cargo test` 574
passed / 0 failed / 6 ignored, measured at `8d7a2a87bc`. This records commit
is docs-only and adds no code change.

Final gates were re-measured on final code HEAD before this document was
written (temp home `DSH_HOME=/tmp/opencode/dsh-qa-full/records/home`; real
`~/.dsh` never touched by this slice): `cargo test` 619 passed / 0 failed /
6 ignored; `cargo clippy --all-targets -- -D warnings` exit 0;
`check_parity.py` passes (113 Yes / 6 Partial / 1 No across 120 rows);
`check_line_cap.py` passes (max `app/workspace.rs` 800 lines across 185
files); `check_i18n.py` passes (0 files, 0 literals); `check_a11y.py`
passes (0 violations, 0 tab warnings). The drop from 620 passed at
`3061a2ac1b` to 619 is the one identity test deleted by the comment slice
(`e17e03c209`), measured here rather than assumed.

## Owner amendment and live mechanism

The owner amended the pass so live-dependent surfaces need a real model:
`muse-ember-1.1-free` through the `opencode-go-direct` route is mandatory for
them. Two mechanisms were considered. Mechanism (a), one serialized hypruse
GUI pass, was chosen: only the GUI shows visual streaming settle and a real
Activity turn, and the app resolves the credential by reference name (the
GUI precedent is `exploratory-qa-go-muse.md`). Mechanism (b), scripted stdio,
was rejected while pre-existing instances run: the app enforces
exactly-one-live-instance, and profile boot rewrites race on a shared
`DSH_HOME`, so a scripted second instance cannot boot safely beside them.

## Agent matrix

| Area | Method | Surfaces/steps | Outcome | Live evidence |
| --- | --- | --- | --- | --- |
| A Sessions/conversation | Headless scene PNGs read; targeted tests | 47 PNGs read; targeted tests 15+4 | PASS for most surfaces; findings A1-A6 below | Fixture-only for stop, streaming settle, approval/question submit, Activity real turn, raw log after live: BLOCKED (see Live pass attempts) |
| B Inspector/workspace | Headless scene PNGs read; targeted tests | 28 PNGs read; targeted tests listed in the B report | PASS for most surfaces; findings B1-B4 below | Fixture-only pending live (live-workspace tree/preview landing, environment from a real turn, real registry): BLOCKED, same reason; corrupt/PDF fixture-authoritative |
| C Extensions/plugins | Headless scene PNGs read; targeted tests | 31 PNGs read; 26 targeted tests, 1 pass each | PASS for most surfaces; findings C1-C6 below | Static fixture-verified; live composed-profile states fixture-only: BLOCKED |
| D Models/providers/settings | Headless scene PNGs read; targeted tests | 40 PNGs read; targeted lists in the D report | PASS for most surfaces; findings D-F1-D-F7 below | `opencode-go-direct` detail, current-route and runtime fixture-only: BLOCKED |
| E Shell/responsive/keyboard/i18n | Headless scene PNGs read; checkers; targeted tests; `--tree` focus enumeration | 39 PNGs read; a11y/i18n/parity checkers exit 0 at exploration; targeted tests; `--tree` focus enumeration | PASS for most surfaces; findings E-F1-E-F4 below | Static/render fixture-verified and labelled as such; deep-link visual unexercised (headless gate in `main.rs`, routing unit test only) |
| F Runtime smoke | Decision only, no run | Runtime smoke candidate evaluated against tempfile-home criteria | SKIP (see below); superseded by the amendment live pass | No live evidence claimed; smoke was not run |
| G Automation | Automation creation record | Zen-proxy quota probe spec read back from `zen-proxy.md` | CREATED (see below) | Not a live turn; hourly probe only |

## Live pass attempts

Two attempts were made under mechanism (a); both were BLOCKED at the
precondition before any launch. `pidof` was non-empty both times with the
same PIDs: 170526 (started 11:30) and 258179 (12:52), the latter in window
workspace 3; ports 18991-18998 were free both times. Result both times: zero
launches, zero turns, zero scratch sessions, and zero screenshots in the
pass. Attempt 1 saved baseline profile hashes only (11 files, hashes only,
no contents) under `/tmp/opencode/dsh-qa-full/LIVE/`; attempt 2 took no
baseline and ran no build, because the instance check came first. Retry
instruction: the owner must quit those pre-existing instances; then re-run
mechanism (a) with the amendment prompts (the exact-text `QA-LIVE-OK-1` turn,
a read-only tool turn, and Activity drill-down plus raw log; inspector,
provider, runtime and extensions read-only; archive the scratch session; and
hash-diff the profiles before and after).

Area F decision, recorded faithfully: the runtime smoke was SKIPPED because
its temp-home path is hardcoded, `HOME`/`~/.agents` isolation is unproven,
there is no credential-injection hook, and the smoke has no prompt; criteria
2, 3, 4 and 6 failed. The amendment live pass supersedes it. Nothing in this
document claims the smoke ran.

Area G record: automation `aut_260ac8347001xuH2doTGF2o4sC`, next due
`2026-12-10T13:57:28.235-03:00`, expires 2026-12-24, status active. The spec
is persisted in `apps/rune/docs/zen-proxy.md` ("Quota probe automation
spec", commit `deb077d676`) with the verbatim resume prompt. The probe is an
hourly shaped Bun-fetch POST to the Zen chat completions endpoint for
`muse-ember-1.1-free` with `Authorization: Bearer public` (the literal public
credential), silent unless HTTP 200, then it marks done and sends the resume
prompt. Zen-proxy shaping work stays paused; this slice does not touch it.

## Per-area outcomes

Areas A-E ran headless: scene PNGs were read visually, targeted tests were
run per area, and fixes landed per slice with regression evidence in the
defect table. Area A (47 PNGs, targeted tests 15+4) passed for most
surfaces; its findings were the draft-sync scene overwrite (A1), the
headless session-state save (A2), plan-card raw JSON (A3), the
empty-looking toast (A4), the workflow header (A5a), and cosmetic items
(A6a-A6d). Stop, streaming settle, approval/question submit, a real Activity
turn and the raw log after a live turn were not exercised live (BLOCKED
above), so they remain fixture-only. Area B (28 PNGs) passed for most
surfaces; findings were workspace removal without confirmation (B1) and
generic toast-only preview failures (B2), fixed, plus fixture-only items
B3-B4. Live-workspace tree/preview landing, environment from a real turn and
the real registry were not exercised (BLOCKED); corrupt and PDF preview
behaviour is fixture-authoritative. Area C (31 PNGs, 26 targeted tests, one
pass each) passed for most surfaces; findings C1a, C1b, C2, C4t (part) and
C5 were fixed, with the remainder C4r filed and C6 filed no-fix (see below).
Live composed-profile states are fixture-only (BLOCKED).

Area D (40 PNGs) passed for most surfaces; findings D-F1, D-F2, D-F3, D-F5
and D-F6 were fixed, D-F4 and D-F7 filed. The `opencode-go-direct` detail,
current-route and runtime states are fixture-only (BLOCKED). Area E (39
PNGs, checkers a11y/i18n/parity exit 0 at exploration, targeted tests and a
`--tree` focus enumeration) passed for most surfaces; findings E-F2, E-F3
and E-F4 were fixed and E-F1 filed. Static and render evidence is
fixture-verified and labelled as such; the deep-link visual landing was not
exercised because the headless gate in `main.rs` blocks it there and only
the routing unit test covers it.

## Defect table

| ID | Title | Severity | Status | Evidence (test/scene/file) |
| --- | --- | --- | --- | --- |
| A1 | Draft-setting scenes overwritten by `sync_draft` | Major (QA-infra) | Fixed `64f686c700` | Tests `preset_draft`/`empty_preset`; `commands`, `reference-completion` and `references` scenes read back |
| A2 | Headless `--snap` writes real session-state | Minor | Fixed `64f686c700` | Save guard; zero files written in a fresh temp home, measured |
| A3 | Plan-card tool row shows raw JSON summary | Minor | Fixed `6c433a49cd` | Test `tool_summary_plan_uses_heading`; `plan-card.png` |
| A4 | Empty-looking toast pill: text grow/`min_w` collapses to padding width | Minor | Fixed `4f7aaad2d6` (+`ed2562b5ad` clippy collapse) | File-drop tree rects before/after measured by the owning slice; scene read |
| A5a | Workflow header says Completed when a member failed | Minor | Fixed `ec11d5b720` | Header-status tests; `workflow-run.png` shows Failed |
| A6a | Plan-preview shows raw markdown | Cosmetic | Fixed `6c433a49cd` | `plan-preview.png` rendered |
| A6b | Activity log-filter text sits at the border | Cosmetic | Fixed `4f7aaad2d6` | Pixel inset measured; drilldown crops |
| A6c | Expanded tool output is unlabeled | Cosmetic | Fixed `6f074c1968` | `activity-tool-expanded.png` Output label |
| A6d | Queued/edit/regenerate handlers untested | Minor (coverage) | Fixed `c294d40ac7` | 12 tests listed in the owning report; production-zero diff; `stop()`/bridge remainder filed as A6g |
| B1 | Workspace Remove acts immediately with no confirmation | Major | Fixed `bc659343d9` | `delete_workspace` tests (3 plus command); `delete-workspace-confirm.png` |
| B2 | Preview failures are toast-only behind a generic pane | Minor | Fixed `049af8c82b` | Poll tests, 13 preview-filter tests; `inspector-preview-error.png` |
| C1a | Extensions search placeholder is not tab-scoped | Cosmetic | Fixed `838eec03a3` | `placeholder_for` test; 4 tab scenes read in the py tree |
| C1b | Connectors subtitle totals ignore the active filter | Cosmetic | Fixed `838eec03a3` | Shared `visible_connectors` predicate; scripted 0-of-3 scene |
| C2 | Settings validation error is detached from its field | Minor | Fixed `06566f9320` | Focus on `settings-field-shell:timeoutMs` verified in scene tree and PNG; bare-`Tx` `focused()` limitation noted in the owning report |
| C4t | Tab-transition unkeyed-shift warnings | Cosmetic | Fixed (part) `838eec03a3` | A/B stderr: extensions-body warning gone on tab transitions; renders byte-identical; remainder filed as C4r |
| C5 | Skills clear-search control shows a refresh icon | Cosmetic | Fixed `838eec03a3` | S2 scene shows the CLOSE icon |
| D-F1 | Integrations Connected list is unfiltered by search | Minor | Fixed `464ffae93c` | 3 predicate tests; scripted `zzzznope` scene |
| D-F2 | Provider remove-confirm has no cancel or explanation | Minor | Fixed `c7e115f707` | Scripted arm/cancel scenes read |
| D-F3 | Provider save error appears at page top, off-screen | Minor | Fixed `06566f9320` | Error above the Save row; scripted scene tree rects |
| D-F5 | Favorites/recents are not search-ranked in the picker | Cosmetic | Fixed `4068968f9e` | 3 ranking tests; `model-picker` scene |
| D-F6 | Validator message fragments start lowercase | Cosmetic | Fixed `06566f9320` | Sentence-cased provider/entries validators; `profile_config` tests 49 |
| E-F2 | Extensions subtitle runs under header buttons at 900px | Cosmetic | Fixed `7164f68467` | 900px light/dark scenes show ellipsis; 1280px control |
| E-F3 | zh enum and preset values stay in English | Minor | Fixed `e44aca2102` | i18n helper tests; `settings-zh`, `chat-zh` and `settings` scenes |
| E-F4 | No Escape closes the sidebar drawer | Minor (inferred) | Fixed `4e0dad0f54` | 5 keyboard tests incl. Runtime focus and the composer-Esc guard; any-width close rationale in the owning report |
| V1 | Clippy `collapsible_if` on the toast guard | Gate | Fixed `ed2562b5ad` | Clippy exit 0; file-drop regression |
| V2 | Comment-sicko MUST KILL items plus deletions | Review | Fixed `e17e03c209` | Draft-sync extraction, `MarketSearchSnapshot` struct, save guard inline, placeholder `Option`; targeted tests plus full clippy by the owning slice |
| A3b | Plan chip wraps the send button to a second row at 1280px (`plan-card` scene) | Minor/cosmetic | Filed | Flex-wrap by design; recommendation: hide the preset chip when a plan is present (product call) |
| A5b | Deliverables counts appear only where turn tool arguments carry diffs | Minor | Filed | By design per parity row 25 recorded deviation; presented-only files have no counts |
| A5c | Offline composer input stays enabled while send is disabled | Minor | Filed | Draft typing is allowed offline; recommendation: product decision whether input disables offline |
| A6e | References bubble second `@ref` wraps indented | Cosmetic | Filed | Fixture text artifact in the scene |
| A6f | Chat header shows 0 steps / 0 tools beside visible cards | Cosmetic | Filed | Fixture trajectory artifact |
| A6g | `stop()` and bridge fork/submit/steer live paths are untested | Coverage | Filed | Guards tested in `c294d40ac7`; live paths BLOCKED (see Live pass attempts) |
| B3 | Fixture previews lack matching tree rows (`inspector-image`, document-preview) | Cosmetic | Filed | Fixture-only; `panel_files` lacks the preview relatives; recommendation: align fixture relatives and entries if the churn is accepted |
| B4 | Path/cwd label truncates before the actions | Cosmetic | Filed | By-design accepted; action buttons always visible |
| C4r | Remaining unkeyed-shift warnings: typing transitions and panel-header 4-to-3 | Cosmetic | Filed | Debug-only, no visual defect; recommendation: key those containers upstream-style |
| C6 | Bundle "Install bundle" label covers the Available-toggle and the Catalog dialog | Minor (inferred) | Filed | Filed no-fix: both genuinely install (local copy vs dialog) and the Installed-toggle already reads Select/Deselect; recommendation: distinct keys in a future copy pass |
| D-F4 | Settings tab bar scrolls away inside the scrollable body | Cosmetic | Filed | By-design kit body-scroll; footer pinned; recommendation: pinned-header kit support |
| D-F7 | Models scene shows a fallback-only picker fixture | Cosmetic | Filed | Fixture inconsistency against the providers scene |
| E-F1 | Settings dialog half-clips a row at 900x600 | Minor | Filed | Inherent scroll-viewport clip at the footer; the row is reachable by scroll and the footer is pinned (verified); recommendation: kit scroll edge fade |
| DeepLink | Deep-link visual landing unexercised headless | Unproven | Unproven | `main.rs` deep-link gated on `!is_headless_run`; routing unit test passes |
| EditorSave | File-editor save/validation on real files unexercised | Unproven | Unproven | Forbidden to save a real `main.rs` in a scene; `write_file` escape/temp unit tests pass |
| PDF | Real `pdftotext`/LibreOffice conversion branches unexercised visually | Unproven | Unproven | Tools present; `render_kind` unit-tested; no temp-workspace scene |
| Term | Terminal clipboard/PTY paste-copy live effects unexercised | Unproven | Unproven | Buttons render; handlers code-traced only |
| LiveBlocked | Live turns blocked in both attempts | Blocker for live evidence | Unproven | Zero live turns in this pass; the Go template merge-add and live listing are unit-proved (parity row 67 evidence in `parity-audit-w0.md`), and fresh GUI validation on 2026-12-10 proved the Go route end to end (blank-key submit merge-added `muse-ember-1.1-free` as a per-model `openai-completions` route, the picker listed it under OpenCode Go, selection initialized Ready, and a tiny prompt settled with the exact reply `proxy-ok`); remaining live paths stay unproven, retry instructions in Live pass attempts |
| ZhNote | zh `danger_confirm_note` embeds preset id `danger-full-access` | Audit note | Audit note | Identifier by design; chip, footer and rows localized in `e44aca2102` |

Counts: 26 Fixed (including 1 Fixed (part)), 13 Filed, 5 Unproven, 1 Audit
note; 45 rows total.

### Filed items: reproduction and recommendation

A3b reproduces in the `plan-card` scene at 1280px, where the composer wraps
the send button under the plan chip. The wrap is flex-wrap by design; the
recommendation is a product call to hide the preset chip while a plan is
present. A5b reproduces on presented-only deliverable files, which carry no
diff counts because only turn tool arguments with diffs produce counts; this
matches the parity row 25 recorded deviation, so no fix is proposed beyond
the record. A5c reproduces offline by typing in the composer while send is
disabled; drafting offline is intentional today, and whether the input
itself should disable offline is a product decision. A6e and A6f reproduce
only in fixture scenes (wrapped second reference; header counters at zero
beside visible cards) and need fixture trajectory/text fixes if churn is
accepted, not product fixes.

A6g reproduces as a coverage gap: the guards are tested (`c294d40ac7`) but
the live `stop()` and bridge fork/submit/steer paths were BLOCKED live, so
they stay filed until the retry pass runs them. B3 reproduces in the
`inspector-image` and document-preview scenes, whose preview relatives are
absent from `panel_files`; align the fixture if the churn is accepted. B4 is
accepted by design (the label truncates first; actions stay visible), so no
fix is proposed. C4r reproduces as stderr warnings on typing transitions and
the panel-header 4-to-3 change with byte-identical renders; keying those
containers upstream-style is the recommendation. C6 is filed no-fix: both
the Available-toggle and the Catalog dialog genuinely install (a local copy
versus opening the dialog), and the Installed-toggle already reads
Select/Deselect; distinct keys belong to a future copy pass. D-F4
reproduces by scrolling the settings body, where the tab bar scrolls away
while the footer stays pinned (by-design kit body-scroll; pinned-header kit
support is the recommendation). D-F7 is a fixture inconsistency between the
models scene and the providers scene. E-F1 reproduces at 900x600, where the
scroll viewport half-clips a row against the pinned footer; the row stays
reachable by scrolling, and a kit scroll edge fade is the recommendation.

## DSH_HOME incident

During the parallel window, measured file evidence showed `session-state.json`
with mtime 2026-12-10 13:00:24 and size 1032. Area A preserved a wiped copy
before restore; the `.bak-20261210T104417Z` copy was restored at 12:59:25.
Residual risk: edits between the 07:34 backup and the 12:59 restore are
unrecoverable from those copies. Attribution is inferred (between parallel
headless polls/tests, discovered after the fact) because the file carries no
writer identity. Root cause is FIXED in `64f686c700`: the headless save guard
plus draft adoption stop headless runs writing session-state and overwriting
draft-setting scenes. Precise untouched claim: no agent in this pass edited
`~/.dsh/profiles/**`; the credential store was never opened, copied or
printed by agents (attempt-1 baseline recorded hashes only). Two behaviours
are theirs, not edits: `session-state.json` is also written independently by
the pre-existing live instances, indistinguishable in the same window, and
running instances rewrite profiles at boot (Area F observed a `cordis.yml`
mtime of 12:52:04 at instance boot).

## Regression pass

Each fix slice re-ran its owning agent's failing steps; the per-slice
evidence is the Evidence column of the defect table. The intermediate
verification at `3061a2ac1b` measured 620 passed / 0 failed / 6 ignored with
all checkers passing and clippy FAIL, which `ed2562b5ad` then fixed. The
comment review reported 22 blocks to delete (45 lines by the sicko counting
method) plus 4 MUST KILL items; the applying slice applied its itemized list
(18 blocks as grouped by that slice, with 0 not found) plus the 4 structural
MUST KILL encodings, and deleted 1 identity test, which is why this document
measures 619 passed rather than 620. Final gates re-measured for this
records slice are at the top of this document.

## Docs re-snap

Commit `3061a2ac1b` re-snapped the scene previews for the exploratory fixes:
17 PNGs overwritten and 2 new (`inspector-preview-error`,
`delete-workspace-confirm`). Identical re-renders were skipped, including
`extensions-skills` and `extensions-installed`. Four files flagged by the
owning agent (activity, activity-light, provider-detail, inspector) had
changed due to earlier-fix staleness and were refreshed to current-HEAD
renders from those earlier fixes. The scene-to-file references mapping stayed
unambiguous (each rendered scene maps to exactly one committed PNG path).

## Fix commits

All 22 commits from `deb077d676` through `e17e03c209`, chronological:

- `deb077d676` docs(rune): persist zen-proxy quota probe automation spec
- `7164f68467` fix(rune): truncate panel header subtitle before actions
- `ec11d5b720` fix(rune): show failed workflow header when a member failed
- `464ffae93c` fix(rune): filter connected providers in integrations search
- `4068968f9e` fix(rune): rank favorite and recent models under picker search
- `64f686c700` fix(rune): adopt preset drafts and skip state saves in headless runs
- `cfb0add0c0` feat(rune): add locale keys for scoped search, enum values, and error states
- `6c433a49cd` fix(rune): summarize plan tool calls and render plan preview markdown
- `4e0dad0f54` fix(rune): close the sidebar on Escape
- `4f7aaad2d6` fix(rune): fix empty-looking composer toast and pad activity log filter
- `c7e115f707` fix(rune): add cancel and explanation to provider removal confirmation
- `bc659343d9` fix(rune): confirm workspace removal before deleting its registry entry
- `838eec03a3` fix(rune): scope extensions search placeholder, counts, and icons
- `e44aca2102` fix(rune): localize enum and permission preset value labels
- `049af8c82b` fix(rune): show persistent preview errors in the inspector pane
- `06566f9320` fix(rune): focus invalid settings fields and sentence-case validator messages
- `6f074c1968` fix(rune): label expanded activity tool output
- `c294d40ac7` test(rune): cover queued prompt editing and fork edit/regenerate guards
- `28bcfdb96c` fix(rune): re-request latest discover query when a response lands stale
- `3061a2ac1b` docs(rune): re-snap scene previews for exploratory QA fixes
- `ed2562b5ad` fix(rune): collapse composer toast guard for clippy
- `e17e03c209` refactor(rune): encode comment-sicko must-kill constraints structurally
- this commit: docs(rune): record full exploratory QA pass and parity evidence
