# Exploratory QA: OpenCode Go route to Muse Ember 1.1 Free

Date: 2026-12-10 (local, UTC-3). Worktree
`/home/arggondev/Projects/deepseek-harness/.agents/worktrees/dsh-69397111-928c`,
branch `dsh-69397111-928c`. Built HEAD:
`e3534ffd0223cfc423d8486d11713bc5252518aa` ("docs(rune): record zen-proxy
live gate findings").

Build: `cargo build` in `apps/rune` succeeded (incremental, 0.37 s, no
warnings shown). Launch: one background instance via `hypruse launch` with
`DSH_RUNE_REPO` and `DSH_RUNE_WORKSPACE` set to the worktree; window
`0x5586b1e41230`, class `ai.dsh.rune`, title "DSH Rune", workspace 99.
No `dsh-rune` process was running before launch, and ports 18991-18998 were
free. The app exposes no accessibility tree, so pointer clicks were used
after focusing the agent-workspace window; the user's workspace (2) was
restored at cleanup (see Deviations).

## Route taken

The exact model `muse-ember-1.1-free` was tested through the GUI, but not
through the built-in OpenCode Go provider entry: that entry fails runtime
initialize (Defect D1). The successful turns ran through a GUI-created
custom provider pointing at the OpenCode Go inference endpoint. Both paths
are recorded below so the distinction is not blurred.

### Path (a): model picker first

Opening the composer model chip ("DeepSeek Flash") showed a "Model" picker
with "Current · deepseek-official · DeepSeek Flash". Under "Recent",
"Muse Ember 1.1 Free" appeared only as "OpenCode Zen (proxy) ·
muse-ember-1.1-free". The "OpenCode Go · opencode-go" section listed only
"DeepSeek V4.1 Flash" (`deepseek-v4.1-flash`) and "Hy4 Flash" (`hy4-flash`).
The Zen entry was not selected (Zen route paused by directive).
Screenshot: `/tmp/opencode/exploratory-go-muse/01-picker-open.png`.

### Path (b): Settings → Models → OpenCode Go → add model id

Settings (gear) → "Models" tab → "OpenCode Go" row (opencode-go, 2 model(s)).
The provider detail showed: API key `OPENCODE_API_KEY` ("Unknown", Set
button); Models: `deepseek-v4.1-flash`, `hy4-flash`; Edit provider fields:
Provider ID `opencode-go`, Display name "OpenCode Go", Base URL
`https://opencode.ai/zen/go/v1`, Credential reference `OPENCODE_API_KEY`,
Model IDs `deepseek-v4.1-flash, hy4-flash`.

The Model IDs field was appended to `, muse-ember-1.1-free` (existing ids
preserved) and saved with "Save changes". The detail then listed 3 models,
including "Muse Ember 1.1 Free". Screenshots:
`/tmp/opencode/exploratory-go-muse/05-go-provider-detail.png`,
`/tmp/opencode/exploratory-go-muse/06-go-saved.png`.

Selecting "Muse Ember 1.1 Free" under "OpenCode Go" in the picker set the
chip but put the runtime Offline with the banner "Runtime offline ·
initialize failed: -32603: llm-pi-ai: provider \"opencode-go\" model
\"muse-ember-1.1-free\" …". The Settings → Runtime tab gave the full text:
"needs an api; the installed catalog does not describe it, so set the
route's api to the wire protocol its endpoint speaks". Reconnect did not
recover. Clicking the model's row in the provider detail and the picker's
"Manage models" (sliders) view offered no per-model api editor (visibility
toggles only). Screenshots:
`/tmp/opencode/exploratory-go-muse/09-picker-go-muse-selected.png`,
`/tmp/opencode/exploratory-go-muse/25-picker-search-muse.png` (mixed-state
detail is Defect D2; this screenshot is picker search),
`/tmp/opencode/exploratory-go-muse/12-settings-runtime.png`.

### Path (c): picker "+" → Integrations → Custom provider

Picker "+" opened "Integrations" ("Add a model provider"). The "Custom
provider" row ("Hand-declare a gateway: protocol, endpoint, and models.")
opened a form. Submitted values:

- Protocol: `openai-completions` (preselected)
- Provider ID: `opencode-go-direct`
- Display name: "OpenCode Go (direct)"
- Base URL: `https://opencode.ai/inference/go/openai/v1`
- Credential reference: `OPENCODE_GO_API_KEY` (name only; API key field
  left blank per the form's "Leave blank to set it later")
- Model IDs: `muse-ember-1.1-free`

After "Add provider", the picker search for `muse-ember` showed a section
"OpenCode Go (direct) · opencode-go-direct" with the model row. Selecting
it brought the Runtime tab to Phase "ready", Provider
`opencode-go-direct`, Model `muse-ember-1.1-free`. Screenshots:
`/tmp/opencode/exploratory-go-muse/23-custom-all-filled.png`,
`/tmp/opencode/exploratory-go-muse/25-picker-search-muse.png`,
`/tmp/opencode/exploratory-go-muse/27-runtime-direct.png`.

Both GUI additions persist in the user harness patch under `~/.dsh` (not in
the git worktree): the built-in Go entry now has 3 model ids, and the new
custom provider exists. No provider or pre-existing model was removed.

## Scripted turns (only model sends)

Turn (a) prompt: "Reply with exactly the word proxy-ok and nothing else."
The streaming screenshot shows the Working state and the user bubble (the
provisional partial-text moment was not captured; no partial text was
visible yet at ~2 s). The settled screenshot shows the reply exactly
"proxy-ok" once, status Ready, and no error banner. Screenshots:
`/tmp/opencode/exploratory-go-muse/31-turn-a-streaming.png`,
`/tmp/opencode/exploratory-go-muse/32-turn-a-settled.png`.

Turn (b) prompt: "List the top-level directory names in this workspace. Do
not modify anything." No permission prompt appeared. The model ran one
read-only bash tool call (`ls -1d */ 2>/dev/null | sed 's:/$::' | sort`,
33 ms, Done) and answered with the workspace top-level directories: apps,
benchmarks, docs, native, node_modules, packages, patches, python, scripts,
snapshots, vendor, website. Screenshots:
`/tmp/opencode/exploratory-go-muse/34-turn-b-working.png`,
`/tmp/opencode/exploratory-go-muse/35-turn-b-settled.png`.

## Visual and functional sweep

| Step | Result | Screenshot |
| --- | --- | --- |
| 1. Rename session to "extest go muse", reopen, confirm | PASS | `/tmp/opencode/exploratory-go-muse/44-renamed-closed.png` |
| 2. Activity tab + drill-down into turn (b) step | PASS (note D5) | `/tmp/opencode/exploratory-go-muse/45-sweep2-activity.png`, `/tmp/opencode/exploratory-go-muse/46-sweep2-step-details.png` |
| 3. Inspector Files tab, preview source file, narrow inspector | PASS (note D4) | `/tmp/opencode/exploratory-go-muse/50-sweep3-preview-open.png`, `/tmp/opencode/exploratory-go-muse/52-sweep3-inspector-narrowed.png` |
| 4. Environment tab renders | PASS | `/tmp/opencode/exploratory-go-muse/54-sweep4-env.png` |
| 5. Terminal echo | PASS | `/tmp/opencode/exploratory-go-muse/57-sweep5-term-output.png` |
| 6. Extensions: search "zen", plugin detail + Back, bundle detail + Back | PASS | `/tmp/opencode/exploratory-go-muse/59-sweep6-search-zen.png`, `/tmp/opencode/exploratory-go-muse/61-sweep6-zen-configure.png`, `/tmp/opencode/exploratory-go-muse/65-sweep6-bundle-detail.png` |
| 7. Settings theme Light then Dark; Go provider detail + Back; Account, Runtime, Shortcuts | PASS (note D2) | `/tmp/opencode/exploratory-go-muse/69-sweep7-theme-light.png`, `/tmp/opencode/exploratory-go-muse/70-sweep7-theme-dark.png`, `/tmp/opencode/exploratory-go-muse/74b-sweep7-account.png`, `/tmp/opencode/exploratory-go-muse/75c-sweep7-runtime.png`, `/tmp/opencode/exploratory-go-muse/76c-sweep7-shortcuts.png` |
| 8. Permission dropdown open, Esc, unchanged | PASS | `/tmp/opencode/exploratory-go-muse/78b-sweep8-permission-open.png`, `/tmp/opencode/exploratory-go-muse/79-sweep8-permission-esc.png` |
| 9. Resize to 900x600 with model picker open | FAIL (D3) | `/tmp/opencode/exploratory-go-muse/80-sweep9-resized.png`, `/tmp/opencode/exploratory-go-muse/81-sweep9-picker-small.png`, `/tmp/opencode/exploratory-go-muse/84-sweep9-picker-keyboard.png` |

Step notes: (1) the session menu is a right-click dialog with "Rename
session"; after confirming, the title changed in header, tab, and sidebar,
but the dialog was still present in the captured frame until Esc (D6).
(2) Activity shows per-turn steps and a session log; the tool row in the
drill-down shows command and duration, and clicking it did not expand the
tool output (D5). (3) "Open" on a file row also launched $EDITOR (nvim) in a
second tiled window; that window was closed and the app window restored.
The preview itself rendered. (6) the zen row was not toggled; its Configure
detail states no configurable volatile fields. (8) the menu showed Current
session and Default-for-new-sessions groups with Workspace Write checked;
Esc closed it without changes.

## Log sweep

Exploratory start: `2026-12-10T10:17:49-03:00` (13:17:49Z).
`/tmp/opencode/dsh-rune.log` does not exist (the launched process's
stdout/stderr go to `/dev/null`); the sweep used the app's bounded fatal
reports in `~/.dsh/rune/diagnostics/`. Two reports were written after the
start, both for the Defect D1 initialize failure (13:21:06Z and 13:24:55Z,
identical text, no credential values). Counts across the two new reports:
panic 0, fatal 2 (the report header line in each), error 2 (the
runtimeError line in each). No other diagnostics appeared during the sweep.
Layout (debug) warnings: none observed in screenshots.

## Defects

### D1. Adding a model id to the built-in OpenCode Go entry yields an unusable route

- Repro: Settings → Models → OpenCode Go → append `muse-ember-1.1-free` to
  Model IDs → Save changes → select the model in the picker.
- Expected: the model becomes selectable and the runtime initializes.
- Actual: runtime goes Offline; Runtime tab reports provider
  `"opencode-go"` model `"muse-ember-1.1-free"` "needs an api; the
  installed catalog does not describe it". No GUI surface found in
  exploratory QA sets a per-model api for an existing provider entry
  (provider detail model rows are display-only; Manage models toggles
  visibility). Workaround used: a Custom provider declaring
  `openai-completions` (Path (c) above).
- Screenshot:
  `/tmp/opencode/exploratory-go-muse/12-settings-runtime.png`
- Severity: high (the documented add-a-model flow produces a broken route;
  failure is loud, not silent)
- Status: filed only. Fixing it means designing per-model api editing for
  patch-managed provider entries, which is not a clear-cut low-risk change.

### D2. Provider detail mixes two providers (header/models vs. edit form)

- Repro: add a custom provider, route to it, then open Settings → Models.
- Expected: the detail's header, model list, and Edit provider fields all
  describe the same provider.
- Actual: header "OpenCode Go · opencode-go", API key `OPENCODE_API_KEY`,
  and a 3-model list, above Edit provider fields for `opencode-go-direct`
  ("OpenCode Go (direct)", inference URL, `OPENCODE_GO_API_KEY`, one model
  id). Reproduced on reopening the dialog. "Save changes" in this state was
  not clicked.
- Screenshot:
  `/tmp/opencode/exploratory-go-muse/71b-sweep7-models.png`
- Severity: medium (wrong-provider edit form; saving could corrupt the
  wrong entry)
- Status: filed only. Root cause is in detail-view state binding and needs
  investigation beyond a verified one-line change.

### D3. Small window (900x600): sidebar/composer overlap, dialog and picker overflow

- Repro: float the window, resize to 900x600, open Settings or the model
  picker.
- Expected: content is constrained to the window (scroll or resize).
- Actual: with the sidebar open the composer chips render underneath the
  sidebar (model chip clipped to "Free", session header path clipped);
  the Settings dialog is taller than the window (Stderr text overlapped by
  the Reconnect button, footer clipped); the model picker extends below
  the window (bottom section header at the edge, its model row and the
  Close overlap off-screen). Collapsing the sidebar makes the composer fit,
  but the picker still overflows vertically.
- Screenshots:
  `/tmp/opencode/exploratory-go-muse/80-sweep9-resized.png`,
  `/tmp/opencode/exploratory-go-muse/81-sweep9-picker-small.png`,
  `/tmp/opencode/exploratory-go-muse/84-sweep9-picker-keyboard.png`
- Severity: medium at small sizes; none observed at full size
- Status: filed only. Height-constraining dialogs/picker is UI-kit work,
  not a verified low-risk edit.

### D4. Narrow inspector preview clips long tokens at the right edge

- Repro: Inspector → Files → preview `AGENTS.md`, drag the inspector to
  about 180 px wide.
- Expected: long paths wrap fully inside the panel.
- Actual: long tokens (for example a long `.agents/notes/…` path) are cut
  at the panel edge mid-token. Text remains mostly readable; no overlap of
  controls observed.
- Screenshot:
  `/tmp/opencode/exploratory-go-muse/52-sweep3-inspector-narrowed.png`
- Severity: low
- Status: filed only.

### D5. Activity drill-down tool row does not expand to show tool output

- Repro: Activity → Turn 2 → Details → click the bash tool-call row.
- Expected: tool detail (output) or an explicit affordance.
- Actual: nothing expands; command, duration, and the session log
  (including `tool/result`) are visible, and the output is readable in the
  Chat transcript. The log's `tool/call` line is truncated.
- Screenshot:
  `/tmp/opencode/exploratory-go-muse/46-sweep2-step-details.png`
- Severity: low (information is available in Chat)
- Status: filed only.

### D6. Rename dialog remained open after a successful rename (captured frame)

- Repro: right-click session → Rename session → type title → Rename.
- Expected: dialog closes on success.
- Actual: the new title was applied (header, tab, sidebar) while the dialog
  was still rendered in the next captured screenshot; Esc closed it. The
  completion path in code does clear the overlay on success, so this may
  be a one-frame capture artifact rather than a persistent state.
- Screenshots:
  `/tmp/opencode/exploratory-go-muse/43-renamed.png`,
  `/tmp/opencode/exploratory-go-muse/44-renamed-closed.png`
- Severity: low
- Status: filed only (evidence is ambiguous; no fix attempted).

## Cleanup

The scratch session was archived ("Archive session" in its menu once a new
empty session made it inactive; the active session cannot be archived). The
exploratory instance was quit with Ctrl+Q; afterwards `pidof dsh-rune`
found nothing, no listener remained on ports 18991-18998, no
zen-proxy/zen-exp/zen-ref processes existed, and workspace 2 (the user's
OpenCode window) was refocused. Nothing was relaunched.

## Deviations and notes

- Pointer clicks cannot target a hidden agent-workspace window, and the app
  exposes no accessibility tree, so the agent workspace was focused during
  GUI work and restored afterwards. Keyboard input used `--window`
  throughout.
- The successful route (Path (c)) is a new custom provider
  (`opencode-go-direct`), not the built-in `opencode-go` entry. Turn
  results therefore prove the endpoint/model/credential through the app's
  custom-provider plumbing, and separately prove the built-in entry path
  is broken (D1). No fallback model was substituted.
- Inspector "Open" launched nvim as a second tiled window; it was closed
  immediately via the compositor and the app window restored.
- A fresh empty session created for archiving was left untitled and empty
  in the app when it quit; its composer showed the turn (a) text as a
  carried-over draft, which may itself be worth a look.
- Appearance was changed Auto → Light → Dark per instructions (the initial
  state was Auto; the final stored choice is Dark).
