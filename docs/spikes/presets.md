# Agent presets spike

Decision record for parity rows 92 (Agent preset selection and default, No, wave A1), 93 (Agent preset composition editor, No, wave A1), and 94 (Subagent model controls, No, wave A2) in [parity.md](../parity.md). Row 91 (Agent preset roster) is already Yes in Rune and is not reopened here. This phase is spike, decision, and prototype only. No preset feature lands here.

Locked owner decisions bound the answer and are not revisited here. Secondary model selectors in Settings > Models and the Providers panel stay. The composer chip is the only session-chrome model selector, so a future preset picker for the active session belongs in the composer, not in the sidebar, tab bar, or a second header seat. Ctrl+K stays the attach chooser and gains no preset step.

## Question

Can Rune offer per-session agent preset selection, a persisted default preset, a composition editor, and per-subagent model controls with parity to Web and Desktop, when today the preset registry in the Rune runtime is inventory-only and the SDK server composes every session from its configured route without joining a preset?

The three rows need separate answers. Selection and default (#92) is a protocol and session-composition question. The composition editor (#93) is a declaration storage, validation, and information-architecture question. Subagent model controls (#94) are mostly already built in the delegation tool and its host setting, and the question is which parts the SDK profile fails to mount.

## Evidence

Measured parity state, read-only, at the start of this job.

```text
$ python3 apps/rune/scripts/check_parity.py
71 Yes / 34 Partial / 15 No across 120 rows
README counts: 71 Yes / 34 Partial / 15 No
parity check passed
EXIT:0
```

Rows 92, 93, and 94 read `Web Yes | Desktop Yes | Rune No` in `apps/rune/docs/parity.md`. The check validates only ledger shape and README counts. It does not measure preset behavior, and no parity status changes in this job.

### Today in the Rune runtime: registry enabled for inventory, sessions never join

`apps/rune/src/runtime/launch.rs` passes four extra patch files to the SDK runtime: `packages/bundle/web-app/presets/standard.patch.yml`, `ptc.patch.yml`, `minimal.patch.yml`, and `cordis.patch.yml`. Each patch inserts one `@deepseek-ai/dsh-agent-preset` declaration row (`preset-standard`, `preset-ptc`, `preset-minimal`, `preset-cordis`) whose `config.id` is the preset identity and whose `config.plugins` is the child plugin list.`apps/rune/sdk-rune.cordis.patch.yml` enables the registry row with `default: standard`. The base bundle ships the same row disabled (`packages/bundle/base/cordis.patch.yml`), and the plain SDK bundle (`packages/bundle/sdk-app/cordis.patch.yml`) neither enables the registry nor inserts any declaration, so a non-Rune SDK client gets no preset roster at all.

Rune renders that roster read-only. `apps/rune/src/runtime/client/lifecycle.rs` sends `presets/list`, `apps/rune/src/host_state.rs` parses `SdkPreset` rows, and `apps/rune/src/ui/settings/models.rs` lists name, id, Default marker, and broken diagnostic on the Settings > Models page. Nothing in Rune sends a selection. `apps/rune/README.md` states the current limit directly: the preset roster is informational, the SDK server still composes each session from its configured route rather than a selected preset, and standard is the registry default.

### The SDK server composition path ignores the roster

`packages/sdk/server/src/server.ts` implements `presets/list` by calling `registry.remoteExportList()` and projecting each row onto wire fields. That is the only preset method the protocol declares. `packages/sdk/protocol/src/types.ts` declares `SdkAgentPreset` and `AgentPresetsListResult`, registers the single method `'presets/list'` in `HarnessSdkRequestMap`, and gives `InitializeParams`, `SessionPromptParams`, and `SessionResumeParams` no preset field.

`createSession` in the same server creates or resumes the Agent with only the initialized route (`provider`, `model`, optional `reasoningEffort`, optional `maxTokens`) in `agentOptions`, and its own comment states the gap: no preset composition happens here, the model-facing rows stay in the host plane, and a deployment that configures a roster has to join one here first. The create branch records no `agentPreset` in the session header meta. The resume branch re-selects the initialized route over the restored selection and reads no recorded preset. A preset declaration can therefore be mounted, broken, or removed in the Rune runtime without changing any SDK session.

### The registry already owns selection, default, and persistence semantics

`packages/preset/agent-preset-registry/src/index.ts` is a complete in-process mechanism that the SDK protocol simply does not reach. `register` eagerly mounts each declaration in a registry-owned scope and audits imports, missing services, and leaked services; a failed definition stays in the roster with a `broken` diagnostic and cannot be bound. `resolve(id?)` returns the named preset or the current default and throws typed `RemoteError` codes `agent-preset/no-default`, `agent-preset/not-found`, and `agent-preset/invalid`. `mount(ctx, id?)` binds an unpublished Agent to the current revision of a preset. `select(agent, preset)` is exposed as the Typert Remote `select`: it serializes competing selections per agent, refuses once a turn has started with `agent-preset/locked`, recomposes a blank Agent, appends the durable `agent-preset/selected` session event, and emits `agent-preset/selected` for consumers. `readDocument` (Remote `read`) renders one declaration's child list back as entry-list YAML in the Loader dialect, `!!js` conditions included, and the registry README is explicit that nothing accepts YAML back.

Two persistence facts matter for restart behavior. The session header records `agentPreset` at creation, deep-frozen, and the `agentPreset` session projection (`packages/preset/agent-preset-registry/src/session.ts`) initializes from the header and advances on every `agent-preset/selected` event, so reconstruction reads the projection, never the header alone. The default is `selectedDefault`, a volatile settings field on the registry entry: `defaultId` returns `config.selectedDefault.get() ?? config.default`, so a user-chosen default overrides the deployment `default: standard` until cleared, and writes go through the settings service with revision fencing rather than through the profile patch file as a schema change.

### Web is the working reference for all three rows

Web selection works in two steps because a preset is only changeable before the first turn. The hero chip (`packages/client/ui-agent-preset/src/client/AgentPresetSeat.tsx` and `seat-store.ts`) stages a choice for the next session, applies it immediately when a blank session is current by calling `agentPresets.select(sessionId, staged)`, and forgets the stage once applied. A started session refuses the swap, the chip shows the refusal, and broken presets are filtered out of the picker before they can fail a session start.

The settings section (`AgentPresetSection.tsx`, `section-store.ts`, `settings-store.ts`) lists built-in and custom cards, marks the current default, writes a new default with `settings.update('agent-preset-registry', { selectedDefault: id }, expectedRevision)`, and then tries to sync the still-blank current session to the new default. The same section offers a read-only YAML viewer over `agentPresets.read`. It edits no declaration in place: authoring a new preset or overriding a shipped one is a bundle patch installed into the profile, normally authored in Creator mode (`cordis` preset) conversation, and the patch files under `packages/bundle/web-app/presets/` carry the header note that editor saves override the row's `config.plugins` by id from the profile patch.

Session creation on the Web host goes through `packages/api/session-controller/src/agent.ts`, which is the template the SDK path lacks. `composeAgent` resolves the requested id or the default, mounts it in the Agent setup callback, and reports the resolved identity. `createAgent` records that identity in the header meta. Resume resolves the preset recorded in the session observation's projections and mounts that exact preset, rejecting a recorded preset that is no longer declared. Reuse of a live or stored blank session re-applies a named preset through `select` or a setup-time `agent-preset/selected` append, and a started session is never reused under a different preset.

### Subagent model controls exist below the SDK profile, unmounted

`packages/subagent/tool-subagent` already implements the full control chain. On the delegation tool instance, `modelSelection: true` exposes optional child `provider`, `model`, and `reasoning_effort` arguments, `modelDiscovery: true` registers `list_subagent_models`, `agentOptions` sets configured child route defaults, and `agentPreset` plus `allowedAgentPresets` select the child composition. The host setting `subagent-model-selection-settings` (`packages/subagent/tool-subagent/src/model-selection-settings.ts`) owns three volatile fields: `enabled`, `allowedModels` (exact provider/model routes), and `defaultModel` (the route used when a call names none). Every delegation and discovery call reads that setting live, validates it with `assertAllowedModelRoutes` (non-empty ids, no repeats), permits the parent route when the setting is disabled or absent, and preflights the effective route against the live LLM adapter before creating a child. The child records its choice in its own `model/selection`, and later user changes go through the subagent control Remote, not through the preset.

The SDK profile mounts none of that. The base bundle's host-plane `tool-subagent` row sets only `provider: spawn` and `toolName: subagent`, so model fields stay hidden and route selection rejects. The shipped preset rows in `standard.patch.yml`, `ptc.patch.yml`, and `cordis.patch.yml` do set `modelSelection: true` and `modelDiscovery: true`, but those rows never activate while SDK agents never mount a preset. The settings service row `subagent-model-selection-settings` is mounted only by `packages/bundle/web-app/cordis.patch.yml`, not by `sdk-app`, `base`, or the Rune patch. Rune's generic Settings > Config page already renders volatile settings namespaces from `settings/describe`, including JSON-valued fields, so a mounted namespace would appear there without new UI, but nothing mounts it today.

### Measured evidence from existing tests

Existing targeted tests pass read-only and pin the mechanism pieces the design would reuse. Exact commands and results:

```text
$ ./node_modules/.bin/vitest run packages/preset/agent-preset-registry/tests/registry.spec.ts
Test Files  1 passed (1)
Tests  37 passed (37)

$ ./node_modules/.bin/vitest run packages/sdk/server/tests/host-management.spec.ts -t 'agent preset'
Test Files  1 passed (1)
Tests  2 passed | 33 skipped (35)

$ ./node_modules/.bin/vitest run packages/api/session-controller/tests/session-presets.host.spec.ts
Test Files  1 passed (1)
Tests  36 passed (36)

$ ./node_modules/.bin/vitest run packages/subagent/tool-subagent/tests/model-selection-settings.spec.ts
Test Files  1 passed (1)
Tests  13 passed (13)
```

The registry spec covers blank-session selection logging, rejection after `turn/start`, serialized competing selections, no-op selection of the already-running revision, saved-default resolution over the deployment default, and retired-field tolerance. The session-controller spec covers header recording of the requested and default preset, unknown-preset rejection before touching a blank session, live-blank reuse under a named preset, and stored-blank resume under the recorded preset. The SDK host-management spec covers only the `presets/list` projection against a stub registry; no test mounts a preset through the SDK server today.

## Options considered

### #92 selection and default

Option A is initialize-level selection: add `agentPreset` to `InitializeParams` so every session in the process uses one preset. This is rejected because initialize already carries the process-wide model route, the Web chip stages a choice per next session rather than per process, and a second client reusing a runtime would inherit another client's pick.

Option B is creation-time naming plus live-blank select: an optional `agentPreset` on `SessionPromptParams` and `SessionResumeParams`, applied when the server creates or resumes the Agent for that call, plus a `presets/select` method for a live blank Agent the client already owns. Unnamed creation keeps today's host composition in the first slice. This mirrors session-controller `composeAgent`, `createAgent`, and `reuseLive`.

Option C is full default mounting: resolve the registry default for every unnamed SDK session and mount it, making the SDK profile preset-composed like Web. This is deferred, not rejected forever, because the SDK host plane mounts model-facing rows that Web disables in favor of the preset (system prompt persona, schedule and present tools, file references, office and MCP rows in `packages/bundle/sdk-app/cordis.patch.yml`). Whether a mounted `standard` shadows, duplicates, or drops those rows is a composition question that needs a real-profile smoke before any unnamed session changes behavior.

For the default write, reusing `settings/update` on namespace `agent-preset-registry` with `selectedDefault` needs no new server code and inherits revision fencing, but the settings schema accepts any string, so an unknown id persists silently and fails every later unnamed session at resolve time. A thin `presets/set-default` method that resolves the id against the roster first, then writes through the settings service, fails loud at the boundary where the invalid value enters.

### #93 composition editor

Option A is a read-only viewer only: render `presets/read` YAML and packaged inventory rows, edit nothing, and author presets through a Creator-mode conversation as Web does. Rune has no Creator-mode entry today, and the `cordis` preset it ships cannot run until #92 mounts presets, so viewer-only does not reach parity for a desktop client whose users edit profiles through the Extensions page.

Option B is raw override editing in Extensions > Profile: show the declaration, edit the `plugins` list as YAML, save it as a profile-patch override row keyed `preset-<id>`, validate with the existing profile machinery, restart the runtime, and surface the refreshed roster's broken diagnostic. This matches where declarations already live and where Rune already validates profile edits.

Option C is a structured row editor: rows with enable toggles, add and remove, reorder, nested groups, and per-plugin config forms generated from schemas. This is the end state worth having, but it needs inventory rows on the wire and a config-form story for child plugins, so it sequences after Option B rather than replacing it.

### #94 subagent model controls

Option A is preset-only control: per-place overrides live solely inside each preset's `tool-subagent` row `agentOptions`. This cannot express the Web behavior where one host setting authorizes routes for every session and applies to the next delegation immediately, independent of the selected preset.

Option B is host-setting-only control: mount `subagent-model-selection-settings` in the SDK bundle and enable `modelSelection` and `modelDiscovery` on the host-plane `tool-subagent` row that SDK agents actually run today. Preset rows keep their own instance config as an override layer. This reaches parity behavior without depending on #92 mounting, and it reuses validation that already ships.

## Design

### #92 selection and default API

The protocol gains three additions, all additive and optional on the wire. `SessionPromptParams` gains `agentPreset?: string`. `SessionResumeParams` gains `agentPreset?: string`. The request map gains `'presets/select'` with params `{ sessionId: string, agentPreset: string }` and result `{ agentPreset: string }`, and `'presets/set-default'` with params `{ agentPreset: string, expectedRevision?: number }` and result `{ agentPreset: string }`. The TypeScript client (`packages/sdk/client/src/client.ts` next to its existing `presets/list` call) and the Python client gain pass-through methods in the same change, because both SDKs project this protocol.

Semantics at creation follow session-controller. When a prompt or resume call names a preset, the server resolves it through the registry before creating the Agent: unknown or broken ids fail the call and create nothing. The setup callback mounts the resolved preset, and the create branch records `agentPreset` in the header meta exactly as `createAgent` does. When neither params nor registry name a preset, the first slice keeps today's host composition and records nothing, so unnamed sessions are byte-identical to today. When a named preset meets an already-live Agent, the call compares against the recorded projection: equal is a no-op, blank and different goes through registry `select`, started and different fails with the registry locked error surfaced as the call error. When no registry is mounted and a caller names a preset, the server fails loud instead of silently composing the host plane, matching session-controller's preset-conflict refusal.

Semantics at resume use the recorded preset. An unnamed resume of a session whose projection records a preset mounts that preset, so a session started under `minimal` resumes under `minimal` even if the default changed meanwhile. A named resume overrides only a blank recorded session, through the setup-time selection append session-controller uses for stored blanks. A recorded preset that no longer resolves fails the resume; the server does not silently fall back to the default or the host plane, because the history's tools and prompts were produced under the recorded composition.

Persistence has three homes, one per fact. The per-session choice persists in the session log itself: header `agentPreset` for the creation preset, `agent-preset/selected` events for blank-window changes, folded by the existing projection. The model-visible rule holds because the preset decides tool schemas and prompt sections, so the choice must be reconstructable from the log. The default persists in the settings user layer as volatile `selectedDefault` on the `agent-preset-registry` entry, written through the settings service with revision fencing. Deployment `config.default` in the bundle patch stays the fallback under it. Server memory holds neither fact authoritatively: the agent map holds live Agents, and a restart rebuilds composition from header plus projection at resume time.

Restart behavior follows from those homes. A restart loses nothing about selection: stored sessions resume under their recorded preset once the registry mounts the same declarations. A restart does lose live revision retention, as the registry already documents, so a resumed session binds the current definition of its recorded id, and a removed definition rejects the resume by name. A changed default after restart applies only to sessions created or resumed blank after the change; started sessions keep their recorded preset. The Rune runtime restart that a profile or route change already performs is therefore safe for preset sessions, provided the resume path mounts the recorded preset before the first resumed turn.

Multi-client coherence is bounded by the existing runtime shape. One SDK server process serves one stdio peer and holds one initialized route, and Rune runs one runtime per window with the session writer lock arbitrating across processes, so two Rune windows never select on the same live Agent. Within the one peer, competing selects on one blank Agent serialize through the registry's per-agent switch chain, and the last committed selection wins in the log. Default writes from two editors race on the settings revision: the stale writer is refused and must re-read, which is the same fencing `settings/update` already applies. A `presets/select` naming a session this server does not own fails instead of materializing an Agent, because creating one just to switch it would bypass the blank-session ownership the client already holds.

The Rune surface for #92 stays inside the locked decisions. The composer chip (created for the model route picker) gains a preset stage for blank sessions: the chip shows the effective preset for the next prompt, picking one stages the id locally and sends it on the next `session/prompt`, and a live blank Agent can be switched with `presets/select` while the session is still blank. Once a turn has run, the chip renders the recorded preset as a label, not a selector, matching the Web hero chip's refusal behavior. Settings > Models keeps the roster and gains a Make default action per healthy row, backed by `presets/set-default`; broken rows render their diagnostic and no action. The secondary route selectors in Settings > Models and the Providers panel are untouched.

### #93 composition editor data needs

The declaration schema is `PresetDefinition` in `packages/preset/agent-preset-registry/src/definition.ts`: `id` is required, `name`, `description`, and `order` are optional display fields, and `plugins` is a required list of Cordis entry rows, each naming a plugin module with optional entry id, `disabled`, nested `group` rows, and child `config`. The declaration plugin (`packages/preset/agent-preset/src/index.ts`) validates only that shape through schemastery, with `plugins` as an array of any, because Cordis owns each child plugin's own config schema. Structural validation is `entryListProblem`: the list must be a top-level list of maps with a string `name`, recursing into groups. Activation validation is the mount audit: import failures, missing services, and leaked services set the roster `broken` diagnostic and block binding. Per-row config validation happens when each child plugin mounts under its own schema.

The editor needs four reads and one write from the server. It needs the roster it already has from `presets/list`. It needs one declaration rendered as YAML, which the registry's `readDocument` already produces in the Loader dialect with `!!js` expressions preserved as text; the SDK slice exposes it as `presets/read` with params `{ agentPreset: string }` and result `{ agentPreset, content, name?, description? }`, mirroring the existing Remote payload. It needs composition rows for a structured view, which `compositionInventory()` already computes as entry id, module name, effective enablement including ancestor groups and `!!js` conditions, and fiber state for mounted revisions; the slice exposes them as `presets/composition` or extends `presets/list` with an opt-in, with a new method preferred so today's list callers keep their exact payload. It needs display metadata and the broken diagnostic per preset, already in the roster row.

The write path is the profile patch, not a new server method. A save writes an override row keyed by the declaration row id (`preset-standard` and siblings) whose `config` carries the preset `id` and the complete replacement `plugins` list, into `$DSH_HOME/profiles/sdk/cordis.patch.yml` through Rune's existing profile module (`apps/rune/src/profile_config.rs` and its `apply` submodule). That module already enforces the validation path an editor needs: size and UTF-8 bounds on read, atomic same-directory replace with a `.bak` copy, then composition through `dsh --profile sdk --dump-config` under the same `DSH_HOME`, with rollback before the error reaches the UI when the dump rejects the patch or when the dump reports the profile patch was skipped. Dump validation proves the patch dialect composes; it does not mount preset children, so the save flow must restart the runtime and re-read `presets/list`, treating a new `broken` diagnostic as a failed save the user can roll back from the kept backup. Creating a preset writes an inserted declaration row with a new `preset-<id>` row id; overriding a shipped preset replaces its whole child list with no merge of future shipped changes, which the registry README already documents as the override semantics and which the editor must state in the save confirmation.

Placement recommendation: the editor belongs in Extensions > Profile, and selection plus default stay in Settings > Models. The declaration lives in profile patch layers, its validation and rollback machinery already lives behind the Profile tab's raw editor and connector forms, and Phase 1 already made unified Extensions the home for composition management (Installed, Discover, Connectors, Skills, Profile), so an editor there extends that IA instead of moving it. Settings > Models today renders the roster beside routes because the default is model-adjacent session configuration; that page keeps selection display, the Default marker, and Make default. Each Models roster row gains a View or Edit action that navigates to Extensions > Profile with the preset preselected, which is a link, not a second editor. Putting the YAML or row editor in Models would split one fact, the declaration, across two homes and duplicate the Profile tab's validate-and-restart flow.

The editor surface must render, per preset: identity and display fields (`id`, name, description, order), the Default marker, the broken diagnostic when activation failed, the child rows in composition order with groups shown as groups, each row's module specifier, effective enablement, and any `!!js` disabled expression shown as uninterpreted text, and the raw `plugins` YAML for the first slice. Editing in the first slice is the raw list only, with add, remove, and reorder as text operations the user performs in YAML, because structured row surgery without per-plugin config forms would silently drop child config it cannot render. The structured row editor sequences after inventory rows and generated child config forms exist on the wire.

### #94 subagent model controls in the composition model

Per-subagent model overrides live in three layers, and only the first is composition. The first layer is the delegation tool instance inside a preset's `plugins` list: `tool-subagent` config `agentOptions` sets the configured child route defaults for every child that instance spawns, and `agentPreset` with `allowedAgentPresets` selects the child composition. Editing those values is editing one child row's config in the #93 editor, validated by that plugin's schema at mount and by adapter preflight at delegation time. The second layer is the host setting `subagent-model-selection-settings`, mounted in the host plane like the Web bundle mounts it, whose volatile `enabled`, `allowedModels`, and `defaultModel` fields authorize explicit routes and name the default child route for every session. Edits apply to the next delegation in every running session because each call reads the setting live. The third layer is the model-facing call itself: `provider` and `model` supplied together, `reasoning_effort` only with both, validated against the host allowlist or, when the setting is disabled or absent, against the parent Agent's current route, then preflighted against the live adapter before the child is created and recorded in the child's `model/selection`.

The SDK slice for #94 is therefore bundle and profile work, not new delegation machinery. Mount `subagent-model-selection-settings` in `packages/bundle/sdk-app/cordis.patch.yml` (and the Rune patch inherits it through the sdk profile), and set `modelSelection: true` and `modelDiscovery: true` on the host-plane `tool-subagent` row that SDK agents run today, mirroring what the shipped preset rows already set. Preset-mounted agents then get the same instance config from either layer without double registration, because instance config overlays in precedence order rather than stacking tools. Validation stays where it already lives: route list shape and duplicates at settings read, exact-route authorization at delegation, adapter acceptance at preflight, and child choice recording at creation. An enabled setting with an empty or malformed route list rejects delegations that read it, which the editor must surface instead of persisting silently; the settings write path validates the schema shape, and the first delegation after an invalid save fails loud with the settings error code.

The Rune surface for #94 reuses the Models page, where provider and model catalogs already render for the locked secondary selectors. The first slice is the generic Settings > Config namespace form, which appears automatically once the service mounts and can edit `enabled` as a toggle and `allowedModels` plus `defaultModel` as JSON text. The dedicated slice replaces JSON text with a route picker that intersects the advertised catalog with saved choices, keeps saved-but-unavailable routes removable, and requires at least one allowed route before enabling, matching the Web subagent settings page behavior. No composer or session-chrome control is added, because the choosing actor is the model at delegation time, not the user per session.

## Prototype evidence

A throwaway proof ran outside the tree, in `/tmp/opencode/preset-proof.mts`, and is not retained in the repository. It imports the registry test harness by absolute path, declares two fixture presets contributing one tool each, and exercises the exact mechanisms the #92 slice would call: mount at creation, blank-session select, projection and log recording, lock after a turn starts, composition inventory, document read, and saved-default switching through a live settings entry.

```text
$ node --import tsx/esm /tmp/opencode/preset-proof.mts
before tools= [ 'standard' ] composed= standard
select minimal -> minimal
after tools= [ 'minimal' ]                 (trimmed: fixture tool names)
projection= minimal
events= [ { agentPreset: 'minimal' } ]
locked after turn/start: This session has already started
inventory= [                              (both presets, one row each)
  { id: 'standard', isDefault: true, rows: [...] },
  { id: 'minimal', isDefault: false, rows: [...] } ]
readDocument minimal content includes contribute: true
live defaultId before= standard
live defaultId after settings update= minimal
new agent tools (default minimal)= [ 'minimal' ]
PROOF OK
```

The proof output above is condensed in the inventory rows only; command, exit, and every assertion line are as printed, and the script exited 0. It proves the registry half of the smallest slice: a blank Agent created under the default can be selected to another preset before its first turn, the selection lands in the projection and the log, the tool surface switches with the composition, a started session refuses, and a settings-written default governs the next created Agent with no restart inside the process.

It does not prove the SDK-server half, and no in-tree prototype was retained in this job by instruction. The unproven part is composition overlap: whether mounting the shipped `standard` preset inside the real SDK profile shadows or duplicates the host-plane tools and persona the sdk bundle mounts. That question is cheap to settle in the implementation wave with a real-profile smoke (create one named-preset session under `dsh --profile sdk`, list its tools and prompt sections, compare against an unnamed session), and it gates Option C, not Option B. The smallest viable slice is therefore viable as specified: opt-in named creation, recorded-preset resume, live-blank select, and thin set-default, with unnamed sessions unchanged until the smoke justifies default mounting.

## Recommendation

Row #92 (selection and default): adopt-with-changes. Add optional `agentPreset` to prompt and resume params, `presets/select` for live blank Agents, and a thin validating `presets/set-default`, persisting per-session choice in header plus selection events and the default in volatile settings. Do not add an initialize-level preset, and do not mount the default for unnamed sessions in the first slice; recorded presets always mount on resume. This reaches Web parity for selection and default without changing the composition of any existing SDK session.

Row #93 (composition editor): adopt-with-changes. Expose `presets/read` and `presets/composition` from the registry methods that already exist, and put the editor in Extensions > Profile as a raw `plugins` override editor saved through the profile patch with dump validation, runtime restart, and roster re-check. Settings > Models keeps roster, Default marker, and Make default, with a navigation link to the editor. Structured row editing with generated child config forms sequences behind a second slice.

Row #94 (subagent model controls): adopt-with-changes. Mount `subagent-model-selection-settings` in the SDK bundle and enable `modelSelection` plus `modelDiscovery` on the host-plane `tool-subagent` row, leaving per-preset instance overrides (`agentOptions`, `agentPreset`, `allowedAgentPresets`) in the composition layer for the #93 editor. Validation already lives in the tool and needs no new machinery. Ship the generic Config namespace form first and a catalog-intersecting route picker on the Models page second.

## Implementation breakdown

Unit 1, SDK bundle composition for presets. Enable `agent-preset-registry` in `packages/bundle/sdk-app/cordis.patch.yml` with `default: standard`, and carry the four shipped declarations as bundle patch files under `packages/bundle/sdk-app/presets/` listed in that package's `dsh.bundle.patch`, mirroring `web-app`. In the same unit, stop passing the duplicate declaration patches from Rune launch (`PRESET_PATCHES` in `apps/rune/src/runtime/launch.rs`) and drop the registry enable from `apps/rune/sdk-rune.cordis.patch.yml`, so one bundle owns the roster for every SDK client. Also mount `subagent-model-selection-settings` and enable model selection on the host `tool-subagent` row here, since both are sdk-bundle rows. Verify with `apps/cli/tests/profiles/headless/tests/preset-composition.spec.ts` style layer composition assertions and a `--dump-config` smoke for profile sdk.

Unit 2, protocol. Add `agentPreset` to `SessionPromptParams` and `SessionResumeParams`, add `presets/select`, `presets/set-default`, `presets/read`, and `presets/composition` request and result types to `packages/sdk/protocol/src/types.ts`, export the new types from its index, and add client pass-throughs in `packages/sdk/client` and `python/sdk/src/deepseek_harness`. Verify with protocol transport tests and client fake-runtime cases.

Unit 3, server composition. In `packages/sdk/server/src/server.ts`, add a compose step to `createSession` mirroring session-controller: resolve a named or recorded preset before `agents.create` or `agents.resume`, mount it in setup, record `agentPreset` in create meta, read the recorded preset from a session observation projection on resume, apply named-preset selection to live blank Agents through registry `select`, and implement the four new methods with the same initialized and registry-present guards `listAgentPresets` uses. Unknown, broken, locked, and no-registry cases fail the call without creating or mutating a session. Verify with new tests in `packages/sdk/server/tests/` in the style of `host-management.spec.ts` and `server.spec.ts`: named creation records the header preset and mounts its tools, unnamed creation is unchanged, unknown preset creates nothing, blank select logs one selection event, started select rejects, resume mounts the recorded preset after a default change, set-default rejects an unknown id without writing, and set-default writes the volatile field with revision fencing.

Unit 4, composition smoke gate. Run one real-profile check before any default mounting is considered: start `dsh --profile sdk` with the Unit 1 bundle, create a named-`standard` session and an unnamed session, and diff their tool lists and prompt sections. Only if the named session shows no duplicated tools, no double persona, and no missing host rows (schedule, present, file references, office, MCP) may a later unit consider mounting the default for unnamed sessions. This unit is a measurement, not a feature.

Unit 5, Rune #92 surface. Add the composer preset stage for blank sessions and the Make default action on Settings > Models roster rows, wired to `presets/select`, the prompt-carried `agentPreset`, and `presets/set-default`. A started session's chip becomes a label. Verify with Rune bridge tests for the new request shapes, harness scenes for Models and the blank composer, and cargo tests in the touched modules.

Unit 6, Rune #93 surface. Add `presets/read` and `presets/composition` calls to the Rune bridge, render declaration and rows on Extensions > Profile with a preset picker, and save raw `plugins` edits as a profile-patch override through `profile_config::apply`, restarting the runtime and re-listing the roster to surface broken diagnostics. Link each Settings > Models roster row to this editor. Verify with profile apply tests (invalid YAML rolls back, skipped-patch dumps reject) and a fixture scene.

Unit 7, Rune #94 surface. Confirm the mounted `subagent-model-selection-settings` namespace renders on Settings > Config, then add the Models page route picker: catalog-intersected allowed routes, saved-unavailable routes removable, at-least-one enforcement before enabling, revision-fenced saves. Verify delegation behavior end to end through the existing tool-subagent specs plus one SDK-server test with the setting enabled.

Each unit that changes user-visible behavior updates `apps/rune/docs/parity.md` rows, README counters via `check_parity.py`, and the Rune README preset paragraph in the same change. A row closes only when its behavior, tests, scenes, and docs land together, per the parity ledger rule.

## Risks and open questions

The largest risk is composition overlap in Unit 4: the shipped presets were authored against the Web bundle, where base model-facing rows are disabled, while the SDK bundle keeps them in the host plane. Until the smoke diff exists, every named-preset claim in this record is at the registry and session-controller level, measured, and at the real SDK profile level, inferred. If overlap is real, the fix is bundle work in `sdk-app` (disable or restate the duplicated host rows for preset-composed deployments), not protocol work, and it may split `standard` mounting from `ptc` and `cordis`, whose tool surfaces differ more.

Resume-time recorded-preset reads need one verified path in the SDK server: session-controller reads projections from a session observation, and the SDK server today reads only the persistence header for its subagent-origin check. The header alone misses blank-window selections recorded after creation. Whether `sessionQuery.observeSession` is mounted in every sdk profile the server runs under must be confirmed in Unit 3, with header reading as a rejected fallback, not a silent one.

Default-mounting for unnamed sessions stays open deliberately. Web parity implies it eventually, but flipping it before the Unit 4 diff would change every existing SDK client's sessions in one release. A safer trigger is an explicit bundle-level opt-in (the web bundle already provides one) rather than a server default.

The structured composition editor depends on child-plugin config forms for rows inside a preset, which the generic settings forms do not yet project for nested composition rows. The raw-YAML first slice must therefore refuse to drop row config it cannot render by editing the whole list as text, and the save confirmation must state the whole-list replacement semantics for shipped presets.

Subagent route-picker parity needs a model catalog on the wire that intersects saved routes with currently advertised ones, including the saved-but-unavailable state Web renders. The SDK protocol exposes routes through settings and credentials surfaces today; whether a dedicated catalog projection belongs in `presets/composition`-style additions or in the existing models surface is an open Unit 7 question, not a blocker for the generic-form slice.

Finally, `presets/select` and set-default are user-preference writes on a shared runtime. Revision fencing covers the default. Selection has no equivalent fence beyond blankness and serialization, so two clients sharing one server peer could still alternate a blank session's preset; the log records each commit in order, which makes the race auditable after the fact rather than impossible.

## Phase A gate: mounted standard against the SDK host plane (measured)

Gate question: does mounting the default preset for unnamed SDK sessions compose safely on the real sdk profile, or does the shipped standard preset restate rows the SDK bundle already mounts in the host plane? Measured with a throwaway composed-row script at `/tmp/opencode/preset-gate.mts` (not retained in the tree), run as `node --import tsx/esm /tmp/opencode/preset-gate.mts` from the worktree root. The script composes the real profile layers with `composeEntries` from `@deepseek-ai/dsh-app-boot`: `packages/bundle/base/cordis.patch.yml`, `packages/bundle/sdk-app/cordis.patch.yml`, and `apps/rune/sdk-rune.cordis.patch.yml` form the host plane; `packages/bundle/web-app/presets/standard.patch.yml` supplies the mounted standard declaration. Exit 0.

Measured result. The host plane carries 128 enabled rows. The standard preset declares 29 enabled leaf rows. 28 of those 29 row ids are already enabled in the host plane with the same module specifier (`tool-bash`, `tool-fs`, `tool-subagent`, `present`, `time-context`, and 23 more; the two platform-gated shell rows count as enabled in this static read because their `!!js` platform conditions are unevaluated). The one preset-only row is `persona`, and the host plane carries its equivalent as the `system-prompt` row with the same prefix text (`You are a coding agent powered by the {{model}} model.`). The composed `agent-preset-registry` row is enabled with `default: standard` through the Rune patch.

Gate outcome: mounting the default for unnamed sessions is unsafe in the first slice, so selection stays explicit-only. A default mount would register the same 28 modules a second time inside the preset scope, beside the host-plane rows the SDK profile deliberately restates (the keyless comparison in `apps/cli/tests/profiles/sdk/agent-config-parity.expected.e2e.ts` already pairs each SDK row with the standard preset row of the same id, and `parity-exceptions.ts` records the preset registry row itself as the one structural difference). Whether preset scope shadowing hides the host copies is unmeasured at runtime, and the gate does not assume it. Unnamed creation therefore keeps today's host composition and records no preset. A named preset mounts through the registry and records `agentPreset` in the header; a recorded preset mounts on resume. Default mounting for unnamed sessions needs a runtime smoke through the observer fixture in `apps/cli/tests/profiles/sdk/fixtures/tool-parity.mjs` showing no duplicated tools, sections, or persona before any bundle change enables it.

Parity counts at the gate, measured by `python3 apps/rune/scripts/check_parity.py`: 72 Yes / 33 Partial / 15 No across 120 rows, README counts in agreement, parity check passed. Rows 92, 93, and 94 stay No until their behavior, tests, scenes, and docs land.
