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
| A3b | Plan chip wraps the send button to a second row at 1280px (`plan-card` scene) | Minor/cosmetic | Fixed `400026c284` | Tier tests `secondary_chips_degrade_icon_only_below_full` + `plan_label_truncates_instead_of_hiding_at_narrow_tiers`; plan-card 1280 + plancard900 + worst900 scenes read; tracked `composer-worst-case-900.png` (regenerated `8adeead168`) shows send on the first row, plan truncated "Pla…" |
| A5b | Deliverables counts appear only where turn tool arguments carry diffs | Minor | Accepted-by-owner | Owner accepted (decision 6 in the addendum), no code change; parity row 25 deviation stands; presented-only files have no counts |
| A5c | Offline composer input stays enabled while send is disabled | Minor | Fixed `400026c284` | Tests `composer_input_disabled_only_when_runtime_offline` + `draft_survives_offline_until_reconnect` (`ui::composer::tests` 5 passed); `offline-draft` + `offline` scenes read (`/tmp/opencode/t1-out/`); live SKIPPED-LIVE in T5 by design |
| A6e | References bubble second `@ref` wraps indented | Cosmetic | Accepted cosmetic artifact | Chips flush in x (rects 896.27 both); the segment column in `user_bubble` (`timeline.rs:263ff`) stacks by design, and a flex-wrap prototype was rejected as measured (1155px text in a 570px bubble); revisit only with a shrinking inline-span primitive |
| A6f | Chat header shows 0 steps / 0 tools beside visible cards | Cosmetic | Fixed `8adeead168` | Chat header 3 steps · 3 tools; working 1 · 1; activity byte-identical |
| A6g | `stop()` and bridge fork/submit/steer live paths are untested | Coverage | STILL FILED (proven live failure, no fix) | Live FAIL in T5: prompt for 200 numbered lines sent 15:56:00-03:00, Stop 15:56:14, toast "Restarting the runtime to stop the turn…", output froze at "58: 58 is", status Working past +130s and at 16:00, composer never re-enabled; `prompt.rs:539` `stop()`, `:549` notify, `en.json:834`; shots `/tmp/opencode/t5-live/09..13`. Guards tested in `c294d40ac7`; bridge fork/submit/steer paths were not exercised live in T5 |
| B3 | Fixture previews lack matching tree rows (`inspector-image`, document-preview) | Cosmetic | Fixed `8adeead168` | Docs rows added in `panel_files`; `document-preview.png` read in T6 with the `report.pdf` row present |
| B4 | Path/cwd label truncates before the actions | Cosmetic | Accepted-by-design | Label grows then truncates before actions (`inspector/files.rs:203ff`) and actions always stay visible (measured in `inspector-image` and document-preview headers); no code change |
| C4r | Remaining unkeyed-shift warnings: typing transitions and panel-header 4-to-3 | Cosmetic | Fixed `2e0bb84975` | Warning counts before/after: typing 1→0, toastenter 2→0, paneltabs 1→0, extsearch/modelsearch 0→0; renders byte-identical; keys in `composer.rs` + `panel.rs` |
| C6 | Bundle "Install bundle" label covers the Available-toggle and the Catalog dialog | Minor (inferred) | Fixed `96e4e93abc` | Distinct labels: `extensions-installed-tall.png` (Enable/Disable/Install bundle in one frame), `bundle-available-detail` (Enable bundle), `bundle-catalog-detail` (Install bundle), `install-bundle-dialog` (Install a bundle/Install bundle), `install-plugin-dialog` regression. Enable/Disable applied to all Toggle actions incl. Installed (retired Select/Deselect), consistent with plugin toggles |
| D-F4 | Settings tab bar scrolls away inside the scrollable body | Cosmetic | Fixed `c0f31ec82d` | `settings-900-scrolled.png` (tabs+footer pinned mid-scroll), `settings-900-top`, `settings-1280` regression, `connector-900`; rects at 900x600: dialog [70,16,760,568], body viewport [70,114,760,386], footer [70,500,760,84] |
| D-F7 | Models scene shows a fallback-only picker fixture | Cosmetic | Fixed `8adeead168` | Models scene sets `panel_profile()` |
| E-F1 | Settings dialog half-clips a row at 900x600 | Minor | Fixed `c0f31ec82d` | Fixed with D-F4: tabs+footer pinned, body scrolls between them (`settings-900-scrolled.png` and the D-F4 rects); no row half-clips against the footer |
| DeepLink | Deep-link visual landing unexercised headless | Coverage | STILL FILED (missing harness) | Gate `main.rs:53` (`is_headless_run` `entry.rs:113`) blocks `launch_link`/`open_deep_link` under `--scene`, demonstrated in `headless/deep-link-gated.png`; routing unit test `app/mod.rs:277` only. Missing harness: a fixture scene calling `app.open_deep_link(...)` plus a landing snapshot |
| EditorSave | File-editor save/validation on real files unexercised | Coverage | Closed (proven headlessly in T5) | Temp-workspace scripted edit+save read back exactly "fn main() {\n run();\n}\n// t5-edit-marker" (`/tmp/opencode/t5-live/headless/file-editor-after-script4.png`); Cmd+S primary-modifier form, plain Ctrl+S inert per `keymap.rs` |
| PDF | Real `pdftotext`/LibreOffice conversion branches unexercised visually | Coverage | Split: visual preview Closed; conversion STILL FILED (missing harness) | Visual preview closed: `document-preview.png` read, B3 fixture holds. Conversion still filed: missing harness is a Rust test/scene calling `read_preview(root,"docs/report.pdf",cap)` + Office dispatch on real bytes in a temp workspace (`scenes.rs:65` injects text; zero tests reference `pdf_preview`/`office_preview`; external `pdftotext`/LibreOffice verified on temp fixtures only) |
| Term | Terminal clipboard/PTY paste-copy live effects unexercised | Minor | STILL FILED (proven live failure, no fix) | Live FAIL in T5: `echo qa-copy-marker` visible (shot 16), Copy button (`inspector/terminal.rs:218-223` `tx.copy`) clicked twice and zoom-verified, no copied toast, Ctrl+V pasted pre-existing unrelated clipboard both times, drafts cleared unsent (shots 17-22; clipboard content redacted, not reproduced here) |
| LiveBlocked | Live turns blocked in both attempts | Blocker for live evidence | Closed by the T5 live pass (remaining failures filed separately) | Earlier fresh GUI validation on 2026-12-10 proved the Go route end to end (blank-key submit merge-added `muse-ember-1.1-free` as a per-model `openai-completions` route, the picker listed it under OpenCode Go, selection initialized Ready, and a tiny prompt settled with the exact reply `proxy-ok`). T5 then ran the live pass 15:48-16:02 -03:00 (see addendum): OpenCode Go → Muse Ember 1.1 Free picker + Ready + streamed turn PASS (shots 04-06/09-13); stop-path and terminal-copy failures are filed as A6g and Term above. Live-workspace/registry/environment surfaces beyond that route were not exercised live in T5 and carry no upgraded claim |
| ZhNote | zh `danger_confirm_note` embeds preset id `danger-full-access` | Audit note | Audit note | Identifier by design; chip, footer and rows localized in `e44aca2102` |

Counts after the filed-items fix pass: 35 Fixed (including 1 Fixed (part)),
1 Accepted-by-owner, 1 Accepted-by-design, 1 Accepted cosmetic artifact,
2 Closed, 4 STILL FILED (one of them split with a closed preview half),
1 Audit note; 45 rows total.

### Formerly filed items: disposition summary

A3b is Fixed `400026c284`: send keeps first-row priority and the plan label
truncates instead of hiding at narrow tiers. A5b is Accepted-by-owner with
no code change: presented-only deliverables carry no counts, and the parity
row 25 deviation stands. A5c is Fixed `400026c284`: composer input disables
offline while drafts survive until reconnect. A6e is an Accepted cosmetic
artifact (see the table row for the measured rects and the rejected
flex-wrap prototype). A6f is Fixed `8adeead168` in the chat fixture.

A6g is STILL FILED as a proven live failure: the T5 stop path froze the
turn (table row and addendum give the repro). B3 and D-F7 are Fixed
`8adeead168`. B4 is Accepted-by-design with no code change. C4r is Fixed
`2e0bb84975`, C6 is Fixed `96e4e93abc`, and D-F4/E-F1 are Fixed `c0f31ec82d`
with tabs and footer pinned and the body scrolling between them. The
coverage rows are dispositioned in the table: EditorSave Closed headlessly
in T5, PDF split (preview Closed, conversion STILL FILED), Term STILL FILED
as a proven live failure, DeepLink STILL FILED for a missing harness, and
LiveBlocked Closed by the T5 live pass.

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

## Filed-items fix pass addendum

This addendum was appended by the T6 records slice on 2026-12-10. Fix
commits are `400026c284` (T1 composer offline + send-first-row),
`c0f31ec82d` (T2 settings/connector tabs pinned), `96e4e93abc` (T3 bundle
labels differentiated), `2e0bb84975` (T4 keyed siblings), and `8adeead168`
(T4 fixtures + 10 regenerated PNGs), in range `f4766ed787..8adeead168`,
plus this T6 records commit (docs + tracked PNG re-snap only, no code
change). The T5 live pass made no commits; HEAD stayed at `8adeead168`
with a clean tree when T6 started (measured). Earlier sections preserve
the original pass record; this addendum and the updated defect table
supersede them where they describe live attempts that could not run or
items that had no disposition. No code decision is re-litigated here;
the outcomes below are measured results from T1-T5.

### Owner decisions recorded

- Live instances: owner authorized closing/relaunching stale worktree
  instances; re-verified before the T5 launch (one stale PID 2117072 with
  deleted-exe proof terminated by T5).
- A5c: DISABLE input offline — implemented in T1 (`400026c284`).
- A3b: SEND PRIORITY, never wraps — implemented in T1 (`400026c284`).
- C6: DIFFERENTIATE Install bundle vs Enable/Disable bundle — implemented
  in T3 (`96e4e93abc`).
- D-F4/E-F1: PIN tabs+footer, body scrolls — implemented in T2
  (`c0f31ec82d`, plus the connector sibling).
- A5b: ACCEPTED by owner, no code change, parity row 25 deviation stands.

### Live pass evidence (T5)

The live pass ran 15:48-16:02 -03:00 on 2026-12-10 with binary sha256
prefix `ca8c6ebf4cbdfd47`, workspace 99, PID 2166696. Stale PID 2117072
was terminated pre-launch with deleted-exe proof (owner decision 1).
Evidence shots are under `/tmp/opencode/t5-live/`.

Route PASS: OpenCode Go → Muse Ember 1.1 Free picker + Ready + streamed
turn (shots 04-06/09-13). The plan-chip live check was SKIPPED-LIVE (the
turn stayed Working after the stop failure below); the live 900px row was
observed in shots 26-27, and the T1 headless worst-case-900 evidence
stands. No live claim is upgraded for live-workspace tree/preview
landing, the real registry, or environment-from-a-real-turn beyond the
route and streamed-turn evidence actually exercised in T5.

Stop FAIL (A6g): a prompt for 200 numbered lines was sent at
15:56:00-03:00, Stop was pressed at 15:56:14, the toast read "Restarting
the runtime to stop the turn…", output froze at "58: 58 is", status stayed
Working past +130s and at 16:00, and the composer never re-enabled (shots
09-13; `prompt.rs:539` `stop()`, `:549` notify, `en.json:834`).

Terminal copy FAIL (Term): `echo qa-copy-marker` was visible (shot 16),
the Copy button (`inspector/terminal.rs:218-223` `tx.copy`) was clicked
twice and zoom-verified, no copied toast appeared, Ctrl+V pasted the
pre-existing unrelated clipboard both times, and drafts were cleared
unsent (shots 17-22; clipboard content redacted and not reproduced here).

File-editor save closed headlessly in T5: a temp-workspace scripted
edit+save read back exactly `fn main() {\n run();\n}\n// t5-edit-marker`
(`/tmp/opencode/t5-live/headless/file-editor-after-script4.png`; Cmd+S
primary-modifier form, plain Ctrl+S inert per `keymap.rs`). PDF visual
preview closed (`document-preview.png` read, B3 fixture holds); PDF/Office
conversion is STILL FILED for a missing harness (see the PDF table row).
Deep-link landing is STILL FILED for a missing harness (see the DeepLink
table row).

Cleanup: Ctrl+Q quit was verified gone (`pidof` empty, node child gone,
ports 18991-18998 free). Scratch-session cleanup was PARTIAL: rename was
blocked by `block_if_held` (`lifecycle.rs:518`), archive was unreachable
while held, and the session remains unarchived. The profile file-name
diff was +3/-0, listed by name only: `session.lock`,
`session.v4.jsonl.zstd`, and the session_projcache JSON file under the new
session id directory. No contents are recorded here.

### Still filed and named follow-ups

- A6g stop path: STILL FILED, proven live failure, no fix (not clear-cut).
- Term terminal copy: STILL FILED, proven live failure, no fix.
- PDF/Office conversion: STILL FILED, missing harness is a Rust
  test/scene calling `read_preview(root,"docs/report.pdf",cap)` plus Office
  dispatch on real bytes in a temp workspace.
- DeepLink landing: STILL FILED, missing harness is a fixture scene
  calling `app.open_deep_link(...)` plus a landing snapshot.
- D-F4/E-F1 sibling follow-ups (named follow-ups, not filed defects of
  Settings): model_picker search chrome, integrations catalog_body,
  manage_models back row, kit body_scrollable fade (generic).
- A6e revisit condition: only with a shrinking inline-span primitive.

### Tracked PNG re-snap (T6)

Seventeen tracked PNGs were regenerated at 1280x820 `--scale 2 --theme
dark --settle` (2560x1640, matching the tracked dimensions) with temp
`DSH_HOME=/tmp/opencode/t6-home`: `chat-dark.png` (scene `chat`),
`chat-zh.png`, `goal-bar.png`, `plan-preview.png`, `document-preview.png`,
`references.png`, `compaction.png`, `deliverables.png`, `working.png`,
`streaming.png`, `providers.png`, `session-tabs.png`, `queued.png`,
`markdown.png`, `environment.png`, `terminal.png`, `empty.png`. Each file
was rendered twice and the pair was byte-identical before one copy was
placed in `apps/rune/docs/`; each regenerated PNG was read back and
confirmed coherent for its scene. No file was skipped, and
`activity.png` was already byte-identical and was not touched.

### Final gates (measured)

- `cargo test` in `apps/rune` (temp `DSH_HOME`): 643 passed / 0 failed /
  6 ignored, exit 0.
- `cargo clippy --all-targets -- -D warnings`: exit 0.
- `check_parity.py`: exit 0, 113 Yes / 6 Partial / 1 No across 120 rows,
  matching the README counts.
- `check_line_cap.py`: exit 0, max `app/workspace.rs` 800 lines across
  189 files.
- `check_i18n.py`: exit 0, 0 files, 0 literals.
- `check_a11y.py`: exit 0, 0 violations, 0 tab warnings.
- No TypeScript was touched, so no vitest was run.
- `cargo fmt` was not run (repo-wide dirty pre-existing, per T2/T3).
- `git diff --check` clean at commit time. Nothing was pushed and no PR
  was opened; the branch is ahead locally only.

Parity handling: measured parity counts are unchanged and parity statuses
in `docs/parity.md` were not edited. The row 25 acceptance note is the A5b
table row above (owner-accepted, deviation stands, parity row 25 stays
Yes). The row 90 evidence note was not touched: T1-T4 changed composer,
settings, extensions, and fixture surfaces, not the model-picker surface
row 90 describes, and the T5 picker PASS is recorded as live evidence
above without a parity status change.

## 2026-12-10 live audit (headless-first, one GUI pass)

Method: five areas ran headless in parallel against the real binary
(`--scene/--snap/--tree`, isolated `DSH_HOME` copies), then one serialized
live GUI pass on a single workspace. Fixture scenes are layout evidence
only; model/session claims below come only from the live pass.

Fixed and committed:

- SDK `session/cancel` wire (`236152ecc5`): validates the id, requires a
  live SDK-owned agent without creating one, cancels with `keepInbox`.
  Rune Stop (`c6cb173792`) uses it instead of restarting the runtime;
  a failed cancel falls back to restart, and a 10-second watchdog settles
  locally if no terminal event lands. Remote mapping mirrors the gateway.
- ACP/stdin collision (`1580448201`): a profile selecting both `sdk-app`
  and `acp-app` made every launch fail `initialize -32602` because ACP
  owns stdio. The Rune overlay now disables the `acp` rows (no-op when
  the bundle is absent). Verified by scripted initialize on a home with
  the bundle selected and on the real home.
- Diagnostics redaction, humanized browser-engine states (no raw Debug),
  connector actions on a wrapping sub-row (900px overlap gone), danger
  styling for delete confirmations, async-preview loading state, PDF
  form-feed cleanup, accessible labels for terminal/remote inputs, font
  steppers, toggles, shortcuts, and permission selected state
  (`17bd6638cb`).
- Terminal toolbar hit areas enlarged to 24px (`fa571164eb`): live Copy
  worked only on precise clicks; two ordinary clicks missed.

Live GUI pass (measured, ws97, isolated home):

- Ready launch with the ACP bundle selected (fix above); real past
  sessions load from the rail (`proxy-ok` history verified).
- Sidebar session search works when clicked inside its rect (earlier
  "inert" reports were aim misses, reproduced as such).
- Terminal Copy writes the screen to the system clipboard (verified via
  `wl-paste`) with the `Copied terminal screen` toast.
- OpenCode Go built-in route returns `404 status code (no body)` for
  Muse and DeepSeek V4.1 Flash in this profile composition, and the
  `opencode-go-direct` provider reports no registered adapter. No live
  model turn could complete, so Stop has no live turn to stop; the
  cancel wire is covered by SDK and Rune unit tests (7 + mapping test).
  This is a provider-routing regression against the earlier same-day
  direct-route pass and remains open.
- Document Render handoff: converting `report.docx` produces the PDF
  and opens the Browser at its `file://` URL with `engine ready`, but
  the page stays black with the tab titled `about:blank`, and Reload
  resets the address to `about:blank`. HTTP pages load; `file://` PDF
  rendering in the embedded engine remains broken.

Gates: `cargo test` 643 passed; SDK focused vitest 117 passed; Python
client tests 37 passed; `tsc -b` clean for protocol/server/client.
