# Zen proxy (llm-zen-proxy)

## Reference behavior summary

The DSH plugin is a clean-room TypeScript reimplementation informed by the
wire behavior of `12errh/zen-proxy` (MIT, Copyright 2026 12errh; reference
commit `e7d5f145`). No reference code is vendored.

The reference proxy fronts one OpenCode Zen upstream base,
`U = https://opencode.ai/inference/openai/v1`, and accepts OpenAI Chat
Completions, OpenAI Responses, and Anthropic Messages requests locally,
translating between those dialects. Every upstream call goes to one of two
paths under `U`:

- `POST {U}/chat/completions` for models routed to the Chat dialect;
- `POST {U}/responses` for models routed to the Responses dialect.

The model catalog comes from `GET https://opencode.ai/inference/v1/models`
(the `/inference/v1/models` source, a sibling of the `openai/v1` base).

Routing follows a pattern list, not the model vendor. A model id matching a
`responsesModels` pattern (a trailing `*` matches a prefix; anything else
matches exactly) goes to `/responses`; every other model goes to
`/chat/completions`. The reference defaults route `gpt-5*`, `gpt-6*`,
`grok-*`, and `muse-spark-*` to Responses and everything else — including
`claude-*`, `deepseek-*`, `big-pickle`, and `muse-ember-1.1-free` — to
Chat Completions. This is reference `modelFormat` in `zen-proxy.mjs` lines
668–675 against the `responsesModels` defaults at line 335.

## DSH adaptation decisions

- **Experimental placement**: the plugin lives at
  `packages/experimental/llm-zen-proxy` (`@deepseek-ai/dsh-llm-zen-proxy`),
  with no product-support commitment and no default-product dependents.
- **Own `node:http` server**: the plugin binds its own listener instead of
  going through a shared HTTP surface. It binds loopback by default
  (`127.0.0.1:8787`; port `0` picks an ephemeral port) and closes the
  listener and its connections on disposal. There is no downstream
  authentication, so the listener must not be exposed beyond the local
  machine.
- **Credential by reference**: `credentialRef` defaults to
  `OPENCODE_API_KEY` and names a credential reference, never the secret.
  The value is resolved per request through `ctx.credentials` when that
  service is mounted, else from the process environment (and launch `.env`
  layers). The configuration never holds the secret; the resolved value is
  sent only as the upstream `authorization` header and is stripped from
  every error message before it reaches a client.
- **Deviations from the reference**:
  - no dashboard or admin surface (`/api/*` controls, model-sync probing,
    and the hot-reloaded configuration file are omitted);
  - no gate preamble or tool-manifest injection for anonymous requests
    (the BYOK path does not need that shaping);
  - no retry/fallback chain-walk — each request gets a single upstream
    attempt and upstream errors surface as-is;
  - the reference `jev-*` exclusion from chat serving is not reproduced;
    `jev-*` models route like any other non-matching model and the
    upstream answers.

## Model detection in Rune

The add-provider form detects the models an endpoint advertises so the
user picks from a checklist instead of hand-typing ids. Detection is a
Rune-side core (`apps/rune/src/model_detection.rs`) plus form state in
`app/provider_forms.rs`; the view renders typed state only and never
performs network I/O.

- **Protocols and listing URLs.** The form protocol (template or
  chosen, with Anthropic and Google catalog ids mapped to their wire
  protocols) selects the parser: `openai-completions` and
  `openai-responses` read the OpenAI `data[].id` listing,
  `anthropic-messages` reads the same shape with an `x-api-key`
  header and the `anthropic-version` header, and
  `google-generative-ai` reads `models[].name` with the `models/`
  prefix stripped and an `x-goog-api-key` header. The listing URL is
  the base URL plus `/models` (the Anthropic shape appends
  `/v1/models` when the base does not end in `/v1`). The credential
  is the key typed into the form when present, else the environment
  value named by the form credential reference; it travels only in
  the request header and never enters app state, logs, or errors.
- **URL rule.** Plain `http` is accepted only for loopback hosts
  (`127.0.0.1`, `localhost`, `::1`); every other endpoint must be
  `https`, so a typed key never crosses the wire in the clear.
- **Bounds.** One request runs on a worker thread with a 10 second
  overall budget and a 2 MiB response cap. Failures are typed
  (insecure or invalid URL, unsupported protocol, timeout, network,
  HTTP status, oversize, unparsable) and each renders its own
  localized message; HTTP failures carry only the status number.
- **Zen proxy auto-run.** Opening the `opencode-zen-proxy` template
  starts one detection against its prefilled loopback base
  (`http://127.0.0.1:8787/v1`, no downstream key needed). A failed
  auto-run reads as "Zen proxy plugin is not enabled or running";
  re-clicking Detect afterwards reports the generic typed error. The
  10 second budget bounds the wait, and the manual Model IDs field
  stays usable throughout.
- **Checklist and submission.** A successful detection preselects
  every advertised id. The checklist is filterable by text and offers
  Select all / Select none over the visible rows plus a selected
  count. On submit, a non-empty selection is written as the route
  model list (in listing order, through the same profile-patch path
  as hand-typed ids); an empty selection falls back to the manual
  field, so clearing the checklist never strands the user. Re-running
  Detect replaces the list and selection.
- **Enable affordance.** The shipped SDK patch mounts
  `llm-zen-proxy` disabled. The Zen (proxy) template form carries an
  "Enable the Zen proxy plugin" checkbox, checked by default; on
  submit the provider route is written to the profile patch and the
  plugin is enabled in the per-profile Rune overlay
  (`rune.cordis.patch.yml`), the layer launch passes above the Rune
  patch that mounts the plugin. Each write is dump-validated with
  backup and rollback, and the runtime restarts once after both land.
  Unchecking leaves the plugin entry untouched. The direct
  `opencode-zen` template has no checkbox. The plugin row is
  findable through the Extensions search field (typing `zen`
  isolates the disabled `llm-zen-proxy` row with its toggle),
  because the inventory dump now includes the launch overlays
  that mount it.
- **Port-change staleness.** The template bakes `127.0.0.1:8787` into
  the route base URL. Changing the plugin port in Extensions
  configuration afterwards does not rewrite the route; edit the
  provider so its base URL names the new port (the auto-run then
  probes the edited endpoint).

## Limitations

- **Port-change staleness**: a client template that embeds the proxy
  `baseURL` (host and port) goes stale when the proxy port changes; the
  template must be re-pointed at the new address.
- **Unrouted families**: models outside the `responsesModels` patterns
  always take the Chat Completions path. If a family needs the Responses
  wire format, add its pattern to `responsesModels` explicitly — there is
  no automatic family detection.
- **`muse-ember-1.1-free` routing discrepancy**: the reference defaults
  route this model to Chat Completions, while the pi-ai catalog routes
  `muse-ember-1.0` to Responses. The live verification below records which
  routing the Zen upstream actually accepts for `muse-ember-1.1-free`.
- **Streaming tool calls are minimal** and **`count_tokens` is an
  estimate** (`ceil(chars / 4)`); see the package README for the full list.

## Live verification

Date: 2026-12-10. Headless only; GUI untouched.

Model tested (exact string requested):
`muse-ember-1.1-free`. Catalog id returned by `GET /v1/models`: the same
`muse-ember-1.1-free` (present in a 116-model catalog; `muse*` ids were
`muse-spark-1.2`, `muse-spark-1.3`, `muse-wonder-1.0`, `muse-ember-1.0`,
and `muse-ember-1.1-free`).

Credential source (name only): `OPENCODE_API_KEY` was unset in the process
environment; the primary probe read the DSH credentials store ref
`OPENCODE_API_KEY` in-process. A secondary probe read the DSH credentials
store ref `OPENCODE_GO_API_KEY` in-process. No credential value, prefix, or
length was printed. The `auth.json` fallbacks were absent and the OpenCode
SQLite store was not needed.

Primary probe (DSH store ref `OPENCODE_API_KEY`, built package factory,
`127.0.0.1` ephemeral ports, upstream
`https://opencode.ai/inference/openai/v1`):

- `GET /health`: 200 in 12 ms.
- `GET /v1/models`: 200 in 328 ms; 116 models; exact
  `muse-ember-1.1-free` present.
- Non-stream `POST /v1/chat/completions` with default routing (Chat
  Completions upstream path): 429 in 202 ms, typed JSON error
  `FreeUsageLimitError` — "Free usage limit reached. Free models work in
  OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going:
  https://opencode.ai/go". No assistant text.
- Retry with `responsesModels` extended by `muse-ember-*` (Responses
  upstream path): 429 in 336 ms, identical `FreeUsageLimitError` body.
- Streaming `stream: true` (default routing, because neither routing
  succeeded): 429 in 208 ms total; 0 SSE chunks; no `[DONE]`; same error
  body. The response terminated cleanly (no hang).
- Negative probe `definitely-not-a-real-model-xyz`: 400 in 207 ms, clean
  typed JSON `{"error":{"type":"server_error","message":"Upstream request
  failed: Model is unavailable."}}` — not HTML, no hang.

Secondary probe (DSH store ref `OPENCODE_GO_API_KEY`): `GET /v1/models`
200 in 486 ms (116 models, exact id present); chat default routing 429 in
206 ms and Responses retry 429 in 230 ms, both the identical
`FreeUsageLimitError`.

Routing decision for `muse-ember-1.1-free`: **unresolved empirically**.
Both routings returned the identical 429 free-usage-limit error for both
credentials, and the unknown-model probe shows model validation happens
before the quota check. The quota wall therefore precedes any format
routing, so this run cannot distinguish Chat Completions from Responses
for this model. No plugin default was changed (evidence is not clear
enough to override the reference defaults) and the e2e keeps default
routing. Re-verify with a credential whose account still has free-model
quota: set `OPENCODE_API_KEY` in the environment (or store it under that
ref) and rerun the probes below. The wall here is quota (429), not
credential rejection: no 401/403 was returned, the models catalog
returned 200, and chat requests reached the upstream quota check.

Env-gated e2e rerun (placeholder value; never commit a real one). The
plain form finds no test files under the default vitest config (it only
includes `*.spec.*`), so the working form selects the e2e config:

```sh
OPENCODE_API_KEY=<placeholder> pnpm vitest run --config vitest.e2e.config.ts packages/experimental/llm-zen-proxy/tests/zen-proxy.e2e.ts
```

Measured e2e outcome with the DSH store ref `OPENCODE_API_KEY` injected
in-process by a wrapper script: **2 passed, 2 failed** (4 tests, 2.05 s of
test time). The models and unknown-model tests passed; the non-stream and
streaming chat tests failed with `expected 429 to be 200` (the same
free-usage-limit wall). The mock-upstream unit spec passes separately:
79 passed.

Build note: `pnpm run build:artifacts` refreshed the built package
(Host compiler and Host bundle passed). Its Desktop bundle step failed on
a pre-existing worktree issue (pnpm refusing the symlinked `node_modules`
task-state path), which skipped the client and web steps; that failure is
unrelated to this package.

Listener check after shutdown: every probe instance closed and its port
verified free (connect refused); no listener remained on the probe ports
or on 8787, and no probe process was left running.

## Live gate findings (2026-12-10, experiments paused)

Measured live on 2026-12-10 by the PM session. Live proxy experiments
are paused after these findings. No credential values are recorded here;
credential sources are named only.

The Zen free-tier gate has three layers:

1. **TLS fingerprint.** Node and Python requests always return 429
   `FreeUsageLimitError`, even when fully shaped. Only Bun fetch passes
   this layer.
2. **Workspace key.** Bun fetch with the workspace key (DSH store ref
   `OPENCODE_API_KEY`) returns 403 `permission_error`,
   "Model access is disabled", a workspace console setting.
3. **Anonymous allowance.** Bun fetch with a Bearer public credential
   returns 429, because the per-IP anonymous allowance is saturated.

The reference proxy under Node also returns 429 live across its whole
fallback chain, and prints this warning itself.

Reference shaping was captured byte-level via a local sink:

- The full preamble (`agent-preamble.txt`, 8245 chars) is prepended into
  the first system message.
- Filtered v2 manifest tools edit/glob/grep/read/shell/write are placed
  ahead of caller tools.
- `tool_choice` is `"none"` when callerless.
- The upstream request forces `stream: true` and
  `stream_options.include_usage`, plus `max_completion_tokens` on probes.
- Identity headers: `x-opencode-client` is `cli`; `x-opencode-project`
  is a sha1 hex value; a session pair minted as `ses_` + 12 hex chars
  (~(ms*0x1000+ctr)) + 14 base62 chars is mirrored to
  `x-opencode-session`/-id and `x-session-affinity`/`x-session-id`;
  `b3`/`traceparent` are per request; the user agent is
  `opencode/latest/2.1.4/cli`.

Current implementation gap: `llm-zen-proxy` has the UA only. Reference
shaping and the Bun-subprocess upstream leg are deferred until the
allowance reset.

Automation note: an automation named `zen-proxy-quota-probe` is designed
to probe hourly (expires 2026-12-24) with Bun-shaped public requests
and, on HTTP 200 for `muse-ember-1.1-free`, resumes the paused
zen-proxy work.

Verified Go route: the direct OpenCode Go route
`https://opencode.ai/inference/go/openai/v1` with store ref
`OPENCODE_GO_API_KEY` and an `x-opencode-session` header returns HTTP 200
for model `muse-ember-1.1-free` on both `/responses` and
`/chat/completions` (Node/Bun fetch). User directive: use
`opencode-go/muse-ember-1.1-free` for exploratory tests now; proxy live
tests stay paused until quota reset. The Integrations OpenCode Go
template adds this route directly: it pre-fills `OPENCODE_GO_API_KEY`,
shows no Base URL field, and lists the installed catalog models merged
with the live Go listing
(`GET https://opencode.ai/inference/go/openai/v1/models`), so a model
the catalog has not caught up with, such as `muse-ember-1.1-free`, is
selectable. Catalog-unknown models are written with their own
per-model protocol and endpoint (`openai-completions` at the Go
OpenAI endpoint); catalog models keep their catalog routing, so
mixed-protocol selections initialize. Submitting the template when an
`opencode-go` entry already exists merges the selected models into
that entry through the validated patch path, preserving its fields
and credential reference; with nothing new to add it closes with an
already-connected notice.

GUI-proven on 2026-12-10 (fresh validation at `df41fe81ae`, no key typed):
the Integrations OpenCode Go form pre-filled `opencode-go` and
`OPENCODE_GO_API_KEY` with a blank API key and no Base URL field; checking
`muse-ember-1.1-free` in the catalog checklist and submitting merge-added
it into the existing `opencode-go` entry as a per-model `openai-completions`
route at `https://opencode.ai/inference/go/openai/v1` (profile re-read
confirmed the upgrade, the other models and the stored credential
reference preserved, and a fresh `.bak` from the save path). The model
picker then listed Muse Ember 1.1 Free under OpenCode Go, selecting it
initialized Ready, and a tiny prompt through that route settled with the
exact reply `proxy-ok`.

## Quota probe automation spec

- **Name**: `zen-proxy-quota-probe`
- **Trigger**: hourly (`every: 1 hour`); expires 2026-12-24.
- **Probe behavior**: a Code Mode probe runs a shaped Bun-fetch `POST` to the
  Zen chat completions endpoint
  (`https://opencode.ai/inference/openai/v1/chat/completions`) for model
  `muse-ember-1.1-free` with the literal public credential
  (`Authorization: Bearer public`). The request carries the reference
  identity headers (`user-agent: opencode/latest/2.1.4/cli`,
  `x-opencode-client: cli`, a sha1-hex `x-opencode-project`, a minted
  `ses_...` session mirrored to the session headers, and per-request
  `b3`/`traceparent`) and forces `stream: true`,
  `stream_options.include_usage`, and `max_completion_tokens`. The probe is
  minimal (one ping message); the full preamble and tool-manifest shaping
  belong to the resumed implementation work, not the probe.
- **Silence rule**: any non-200 response (including 429) and any fetch error
  return silently. Only HTTP 200 marks the automation done and sends the
  resume prompt below.
- **Creation record**: automation id `aut_260ac8347001xuH2doTGF2o4sC`,
  created 2026-12-10, status active, first due
  `2026-12-10T13:57:28.235-03:00`, expires `2026-12-24`.

Resume prompt (verbatim; copy exactly):

```text
Quota is back: zen-proxy-quota-probe received HTTP 200 for muse-ember-1.1-free. Resume the paused zen-proxy work in apps/rune/docs/zen-proxy.md (Live gate findings, 2026-12-10): implement the reference request shaping and the Bun-subprocess upstream leg for llm-zen-proxy, then re-run the live probes to confirm routing for muse-ember-1.1-free. Do not regress existing shaping. No GUI.
```
