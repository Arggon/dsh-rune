# Remote connection spike

Decision record for parity rows 116 (Remote connection and access, Partial, wave X1) and 119 (Session lock and multi-client coordination, Partial, wave X2) in [parity.md](../parity.md).
This phase is spike, decision, and prototype only.
No production remote feature lands here.

## Question

Can Rune, today a native client that spawns one local SDK runtime over stdio, connect to a DeepSeek Harness host on another machine or another process, and show, prompt, and coordinate sessions there without weakening the session write lock or the host authentication model?

Locked owner decisions bound the answer and are not revisited here.
Secondary model selectors in Settings > Models and the Providers panel stay.
The composer chip is the only session-chrome model selector.
Ctrl+K stays the attach chooser.

## Evidence

Measured parity state, read-only, at the start of this job.

```text
$ python3 apps/rune/scripts/check_parity.py
71 Yes / 34 Partial / 15 No across 120 rows
README counts: 71 Yes / 34 Partial / 15 No
parity check passed
EXIT:0
```

Row 116 reads `Web Yes | Desktop Yes | Rune Partial | X1` and row 119 reads `Web Yes | Desktop Yes | Rune Partial | X2` in `apps/rune/docs/parity.md`.
The check validates only ledger shape and README counts.
It does not measure remote behavior.

### Current Rune transport: one local child, newline JSON-RPC

`apps/rune/src/runtime/mod.rs` defines the bridge surface as a spawned Node process speaking newline-delimited JSON-RPC 2.0 over stdio, with `Bridge::spawn`, `Bridge::initialize`, `Bridge::prompt`, and `Bridge::try_recv` feeding the UI without blocking it.
`apps/rune/src/runtime/transport.rs` binds those pipes to concrete child types.
Its reader loop owns `ChildStdout`, its writer loop owns `ChildStdin`, its stderr loop owns `ChildStderr`, and its owner loop reaps the `Child` through an EOF, SIGTERM, SIGKILL ladder.
`apps/rune/src/runtime/client/lifecycle.rs` constructs that child from `launch::resolve` in `apps/rune/src/runtime/launch.rs`, which builds a no-shell Node argv for `dsh --profile sdk` from a local checkout.
There is no transport trait in the Rune runtime today.
The pure seam that does exist is framing.
`apps/rune/src/runtime/protocol.rs` contains pure `classify`, `read_bounded_line`, and response builders, with `MAX_FRAME_BYTES` at 32 MiB and no I/O.
Bridge request methods enumerate the SDK surface Rune depends on in `apps/rune/src/runtime/client/requests.rs` and `lifecycle.rs`, including `session/query`, `session/resume`, `plugins/*`, `market/*`, `credentials/*`, `schedule/*`, and `account/*`.

Two local-disk assumptions matter for any remote mode.
`apps/rune/src/history.rs` scans `<DSH_HOME>/sessions` on the local filesystem for the session list and loads transcripts from local `.jsonl` or `.jsonl.zstd` files.
`apps/rune/src/session_state.rs` persists Rune-only state under `<DSH_HOME>/rune/session-state.json`.
A remote Rune cannot reuse either path against a host home it cannot read, so session listing and resume must come from the host protocol in remote mode, not from local scan.

### SDK server: a transport peer seam, but single-client semantics

`packages/sdk/protocol/src/transport.ts` defines `JsonRpcTransportPeer` with `request` and `notify`, and implements it as `JsonRpcLineTransport` over caller-owned `Readable` and `Writable` streams.
`packages/sdk/server/src/index.ts` constructs exactly one such transport from `process.stdin` and `process.stdout`, and `packages/sdk/server/src/server.ts` holds one `HarnessSdkJsonRpcServer` over that one peer.
That server keeps one `initialized` flag, one `approvalRequests` setting, one user-question bridge bound to the one transport, and shutdown semantics that dispose the root runtime and exit the process.
Notifications such as `session.event` and `session.status` go to that single peer, and approval requests are issued as server-to-client requests to that same peer.
The peer interface is a real seam for framing.
The server state behind it is not multi-client.

Measured transport evidence:

```text
$ ./node_modules/.bin/vitest run packages/sdk/protocol/tests/transport.spec.ts
Test Files  1 passed (1)
Tests  19 passed (19)
EXIT:0
```

### Host gateway: multi-peer dispatch already exists

`packages/host/webserver/src/index.ts` provides HTTP and WebSocket-upgrade route registration over one concrete bind address.
Wildcard binds are rejected at load.
TLS is served when a certificate and key pair is configured, and plain HTTP on a non-loopback bind draws an exposure warning in `packages/bundle/web-app/src/index.ts`.
The default web bind is `127.0.0.1` in `packages/bundle/web-app/cordis.patch.yml`.

`packages/api/gateway/src/index.ts` and its README define the Host gateway used by Web and Desktop.
Unary calls travel as Connection RPC envelopes to `/api`, validated against Typert invocation descriptors, with an explicit Peer on every call and no default Peer.
Streams travel over one multiplexed WebSocket at `/api/remote.mux`, defined in `packages/api/gateway/src/stream-protocol.ts`, with per-connection heartbeat, bounded inboxes and outboxes, and cancellation.
Forwarded Host events travel on the internal `$events` logical stream.
Its first item is a `ready` frame carrying a client id and Host facts, and Agent-scoped waterfalls are answered through `$events/result`.
Only owner Peers with `interactions: 'answer'` receive and answer scoped waterfalls.
`packages/api/remote-access/src/index.ts` and its README add per-principal, per-resource decisions for non-owner Peers, checked in the gateway before lookup or business invocation.

The web profile composition already loads this stack.
`packages/bundle/base/cordis.patch.yml` loads `typert-gateway`, and `packages/bundle/web-app/cordis.patch.yml` loads `host-authentication-token`.
Desktop native code already speaks one part of this protocol directly.
`apps/desktop/src/account-backend.ts` imports `parseRemoteStreamServerMessage` and `REMOTE_STREAM_MUX_PATH` from `@deepseek-ai/dsh-api-gateway/stream-protocol` and opens the same authenticated mux WebSocket.
No equivalent native Rust client exists in Rune.
`apps/rune/Cargo.toml` lists no HTTP client and no WebSocket dependency today.

### Authentication today: launch token to signed cookie, per Peer

`packages/host/authentication-token/src/index.ts` registers the default token provider when the web profile loads it.
`packages/host/authentication-token/src/browser-auth.ts` mints a per-process launch token, serves it only in the printed entry URL, exchanges it at `/connect` for a signed API cookie, and redirects to the mux path with `no-referrer`.
The signing secret persists in the host credential store under `client-connection/browser-session`, and cookies expire after the configured lifetime, 30 days by default.
The browser cookie authenticates as the shared owner Peer.
The API cookie authenticates as an independent owner Peer with declared `interactions`, and the token plugin tracks one live socket per such Peer and can revoke it by disposing the Peer.
`packages/client/connection/src/api-request-trust.ts` adds the browser-trust fence on top of authentication.
Host, Origin, and Fetch-Metadata checks admit loopback, the bind address, or a declared `trustedHosts` authority, and refuse cross-site markers.
`packages/client/connection/src/authentication.ts` is the ordered verifier registry that returns the first live Peer or a 401 or 503 rejection.
Credential storage on the host side is local and file-based.
`packages/credentials/credentials-local/src/index.ts` writes its credential document at mode `0600` inside a `0700` directory and refuses looser permissions.
Rune has no keyring integration today.
A grep of `apps/rune/src` and `apps/rune/Cargo.toml` finds no keyring or secret-service dependency.

### Session lock today: kernel lease per session, writer-held across processes

`packages/session/session-persistence-jsonl/src/lease.ts` takes a non-blocking kernel `flock` on `session.lock` beside the session log, held for the life of a write handle.
Contention raises `SessionAlreadyOwnedError`, and the kernel releases the lock when the holder process exits, including on crash.
There is deliberately no expiry.
`packages/api/session-controller/src/agent.ts` maps that contention to the wire error `session/writer-held` with the session id.
So one host process can own a session for many clients, while a second host process with the same home cannot write-open it.
Rune has no session-lock UI today.
A grep for lock ownership in `apps/rune/src` finds only mutex and blocking uses, not writer-held presentation.

## Options considered

### Option (a): same SDK JSON-RPC over WebSocket with token auth

Keep the SDK method surface and framing, carry each newline frame as one WebSocket text message, and gate the socket with the existing token exchange.
Server side, `JsonRpcLineTransport` already abstracts over streams, so a WebSocket-to-stream adapter is small.
Client side, Rune's pure `protocol::classify` functions already separate framing from I/O.
The costs sit in server semantics.
`HarnessSdkJsonRpcServer` assumes one peer for initialize state, approvals, user questions, and shutdown.
Serving two clients from one runtime needs per-client server instances or a fan-out and answer-routing redesign, including who may answer an approval and who may shut the runtime down.
Serving one runtime per client avoids that redesign, but then two clients hold two runtimes over one home and collide at the kernel lease, and neither sees the other's live sessions.
Option (a) also creates a second authenticated network surface next to the gateway, duplicating the trust fence, Peer model, and reconnect logic that already exist.

### Option (b): adopt the Host gateway protocol wholesale

Keep stdio SDK as the local transport.
Add a remote transport that speaks the gateway protocol against a `dsh web` host: `/connect` token exchange, unary Connection RPC to `/api`, the `/api/remote.mux` WebSocket for streams, and `$events` for notifications, approvals, and user questions as forwarded waterfalls.
This inherits multi-Peer dispatch, owner answering, remote-access decisions for non-owner Peers, heartbeat and backpressure bounds, reconnect generations, and the existing session-controller client contracts in `packages/api/session-controller/src/client/`.
The cost is a new Rust gateway client in Rune and a method-mapping layer.
Rune's current bridge methods are SDK names such as `session/query` and `market/search`.
Gateway remotes are Typert endpoints such as the session-controller namespaces.
Some Rune features may have no gateway equivalent yet and must degrade explicitly in remote mode.
Desktop precedent proves a native caller can speak the mux stream protocol directly, but that caller is TypeScript inside an Electron main process, not a Rust client with no HTTP stack.

### Option (c): tunnel-based access with zero protocol change

Spawn the existing stdio runtime through a tunnel instead of a local Node child.
The concrete form is Rune launching `ssh <host> dsh --profile sdk ...` with piped stdio, reusing every transport thread unchanged because `transport::start` already owns generic child pipes.
An equivalent form forwards a local TCP port to a host-side stdio bridge.
Authentication, encryption, and host-key checking come from SSH.
No new server protocol lands.
The costs are product costs.
The host must run an installed `dsh` reachable over SSH, with its own checkout or package layout, which is a deployment story Rune does not have today.
Rune's local history scan still reads the wrong home, so the session list and resume-from-disk paths must be suppressed or replaced even here.
Tunnel setup, key management, and failure diagnosis move into Rune settings and support load.
This option is a credible manual workaround and a useful fallback.
It does not deliver the multi-client behavior that rows 116 and 119 describe.

| Criterion | (a) SDK JSON-RPC over WS | (b) Host gateway wholesale | (c) Tunnel, zero protocol change |
| --- | --- | --- | --- |
| Framing change | One WS message per NDJSON line | Unary `/api` envelopes plus mux stream frames | None |
| Server change | New per-client server semantics or per-client processes | None for the host; Rune implements the client | None |
| Multi-client | Weak and forked | Native, with Peer and owner-answering rules | One tunnel per client process |
| Session lock behavior | Writer-held across runtimes, live sessions fragmented | One host owns sessions, `session/writer-held` already on the wire | Same fragmentation as local stdio |
| Auth | New token surface beside existing one | Reuses launch token, signed cookies, trust fence | SSH keys and host keys |
| Rune work | Transport seam plus server redesign | Rust gateway client plus method mapping | Launch-command variant plus history suppression |
| Main risk | Shipping a second protocol that drifts from Web and Desktop | Method surface gaps between SDK bridge and gateway remotes | Deployment and support burden, no parity closure |

## Prototype evidence

A throwaway proof ran outside the tree, in `/tmp/opencode/remote-spike-proof.mts`, and is not retained in the repository.
It imported the real `JsonRpcLineTransport` from `packages/sdk/protocol/src/transport.ts` on both ends.
It bridged newline frames to WebSocket text messages using the `ws` package already present under `packages/api/gateway/node_modules`.
It requested `initialize` from client to server and `approval/request` from server back to client, in the same directions the SDK server uses.

```text
$ ./node_modules/.bin/tsx /tmp/opencode/remote-spike-proof.mts
initialize over WS: {"serverInfo":{"name":"deepseek-harness-sdk-runtime"}}
server->client approval/request over WS: {"outcome":"allowed-once"}
PROOF OK
EXIT:0
```

This proves framing and request correlation survive a WebSocket carrier for option (a).
It does not prove option (a) viable as a product protocol, because the proof uses one peer on each side, which is exactly the assumption the SDK server makes and a remote feature must break.
No Rust gateway client was attempted in this job.
Rust files under `apps/rune/src` were under parallel clippy work, and this job is read-only for code.
The viable next-wave slice is described under Implementation breakdown.

## Security model for the recommended option

The recommended option is (b), so its security model is the host's existing model, with Rune-side storage and display rules added.

Pairing reuses the host launch token flow.
The operator opens the authenticated URL printed by `dsh web`, or pastes that URL into Rune Settings > Runtime.
Rune performs the `/connect` exchange once, with `interactions=answer` for an owner client that must answer approvals and user questions, or `interactions=none` for a passive client.
The host sets a signed API cookie, redirects away from the token URL, and Rune stores only the resulting credential, never the launch token after exchange.
Revocation is host-side Peer disposal, which the token plugin already performs when a socket or Peer scope is released.

Transport encryption follows the bind.
Loopback binds may use plain HTTP and WebSocket on `127.0.0.1` or `::1`, matching the web default.
Non-loopback binds require TLS on the host, through `--tls-cert` and `--tls-key` in `packages/bundle/web-app/src/startup.ts`, or a trusted HTTPS proxy that the operator configured with `--public-url` and `--trusted-host`.
Rune must refuse plain `ws://` and `http://` bases for non-loopback hosts, because the cookie and every prompt would cross the LAN in clear text.
The webserver already rejects wildcard binds and warns on non-loopback plain HTTP.
Rune adds no new exposure default of its own.

Exposure defaults stay host-owned.
A Rune profile records a URL the operator entered.
It does not scan the network, accept inbound connections, or publish a listener.
There is no discovery protocol in the inspected gateway, webserver, or authentication packages.
Designing mDNS or broadcast discovery is out of scope for the first remote slice.
Manual entry plus the printed host URL is the discovery story, and environment variables cover automation.

Client credential storage must match the strictest existing local precedent.
Store remote profiles and their cookies under `<DSH_HOME>/rune/` in a file created at mode `0600` inside a `0700` directory, following `packages/credentials/credentials-local/src/index.ts`.
Do not store DeepSeek account credentials or provider API keys in Rune.
Those stay on the host, reached through the existing `account/*` and `credentials/*` flows, so a stolen Rune profile grants host access only until the host revokes the Peer, and grants nothing after expiry.
A future slice may move the cookie into the operating-system keychain.
That move is optional hardening, not a prerequisite, because Rune has no keychain dependency today and the `0600` file precedent already protects host-side secrets.

The launch token is per host process.
After a host restart, an old API Peer is gone because the token plugin holds API Peers in memory and authenticates new requests against that map.
Rune must therefore treat expiry and restart as a re-pairing event and prompt the operator to paste the new printed URL.
Minting a durable named device credential on the host is a separate host-side decision, recorded as an open question below.

## Session lock and multi-client behavior

Under option (b), the host process is the session owner.
One `dsh web` host owns every session it opened, and many Rune, browser, and Desktop clients attach to that one host as Peers.
The kernel lease still guards one writer per session artifact, so a second host process pointed at the same home receives `session/writer-held` when it tries to write-open an owned session.
That error already exists on the gateway wire with the session id.
Rune should render it as a held state on the session row, label it as held by another host process, and disable prompt, queue, and rename actions for that session.
Read history may still be shown when the host provides it.

Answering is the sharper multi-client rule.
Approvals and user questions arrive as forwarded waterfalls.
Only an owner Peer stream with `interactions: 'answer'` may answer.
A Rune remote profile that answers must open its event stream with that interaction mode.
A passive profile, and every non-owner liveshare viewer, must never see a prompt it cannot answer.
What happens when two owner clients both answer is host behavior to verify in the prototype slice, because the gateway delivers scoped waterfalls to answering owner streams and the pending event construction decides the winner, which the next wave must confirm with two live clients rather than assume.

Under option (a) with one runtime per client, lock behavior degrades to cross-process contention for every shared session.
Under option (c), the SSH-spawned runtime owns sessions exactly as a local runtime does, and a second Rune, local or tunneled, meets the same lease from outside.
Both are acceptable for a single-operator workaround.
Neither matches the Web and Desktop behavior that row 119 rates Yes.

## Client UX

Connection profiles live in Settings > Runtime.
That tab already exists at `apps/rune/src/ui/settings/runtime.rs` and already shows phase, provider, model, effort, repository, failure text, stderr tail, update check, and diagnostics.
It is the natural home because it describes the runtime the app is attached to, local or remote.
The Runtime tab gains a Connection section with the active profile name and status, an Add profile action that accepts a host URL or a full authenticated URL, Set active, Disconnect, and Remove actions, and a Re-pair action when the host reports expiry or restart.
No new session-chrome selector is added.
The header phase text and the Runtime tab carry connection status.
Ctrl+K remains the local attach chooser, unchanged.

Environment variables cover unattended and scripted launches.
`DSH_RUNE_REMOTE_URL` names a host origin and `DSH_RUNE_REMOTE_TOKEN` supplies a one-time pairing token when needed.
Environment configuration wins over the stored active profile for that launch.
Local launch variables already in use, such as `DSH_RUNE_REPO` and `DSH_HOME` in `apps/rune/src/runtime/launch.rs`, keep their current meaning and are ignored for transport selection when a remote profile is active.

Manual entry is the only discovery mechanism in the first slice.
The operator copies the URL printed by `dsh web` on the host.
Rune strips the launch token after the `/connect` exchange and never writes it to disk, logs, or diagnostics output.
When no remote profile is active, Rune behaves exactly as today, spawning the local SDK runtime and scanning local history.

## Recommendation

Adopt the Host gateway protocol wholesale for remote profiles, with Rune-side changes.
Keep the stdio SDK bridge as the local transport, behind a backend seam that both transports feed.
Reject option (a) as a production protocol, because its framing proof succeeds while its server semantics stay single-client and its auth surface duplicates the gateway trust model.
Treat option (c) as a documented manual workaround for operators who already run SSH, not as the shipped remote feature, because it closes no parity row and leaves history, listing, and multi-client behavior unsolved.

## Implementation breakdown

The breakdown is ordered so that each step ends in a verifiable unit.

1. Extract a transport seam in the Rune runtime, below `Bridge` and above the worker threads.
Today `transport::start` binds concrete child pipes.
The seam lets stdio and gateway backends both produce the same `Event` stream.
Proof is the existing runtime test suite passing unchanged against the stdio backend.
Name the boundary before adding a second actor behind it.
2. Build a minimal Rust gateway client spike against a real local `dsh web` host fixture.
The spike performs the `/connect` exchange, sends one unary session list call to `/api`, opens `/api/remote.mux`, and reads the `$events` ready frame.
It needs the HTTP and WebSocket dependencies Rune does not yet carry, so dependency choice is part of this step.
This step proves or refutes wholesale adoption cheaply.
3. Add the remote backend behind the seam.
Map gateway session lists, projections, events, approvals, and user questions into the same model events the UI already consumes.
Suppress local history scan and local session-state semantics while a remote profile is active.
Render `session/writer-held` as a held session state.
4. Map the remaining bridge surface method by method.
For each Rune feature, record whether its gateway remote exists, needs a client-side equivalent, or is local-only with an explicit unavailable state in remote mode.
Market, plugin install, connector authorization, schedule, settings, credentials, and DeepSeek account sign-in each need this verdict.
This mapping is the largest unknown and decides whether row 116 can reach Yes or stays Partial with named gaps.
5. Ship Settings > Runtime profiles, environment variables, `0600` credential storage, re-pairing on host restart, and the non-loopback TLS refusal.
6. Verify with two clients against one host.
One local Rune on stdio and one remote-profile Rune on the gateway must not corrupt each other's sessions when they point at different homes.
Two gateway clients against one host must exercise owner answering and writer-held visibility.
That pair of runs is the row 119 evidence.

Rows unblocked are 116 first and 119 second.
Row 116 reaches Yes only when step 4 shows no silent feature loss in remote mode.
Row 119 reaches Yes only when step 6 proves held-state visibility and single-answerer behavior with live clients.
Rows that are already Yes locally, such as create and resume or search, gain a remote variant through this work and need no status change.

## Risks and open questions

The gateway method surface may not cover every SDK-only feature Rune ships today.
The mapping in step 4 must be evidence, not assumption, and any uncovered feature needs either a host remote, a Rune-side equivalent, or a documented local-only boundary.
Adding HTTP and WebSocket dependencies to `apps/rune/Cargo.toml` brings TLS, proxy, and certificate-validation behavior that the spike must pin down, including private-CA hosts.
Pairing does not survive a host restart, because launch tokens are per-process and API Peers are in-memory.
A durable per-device credential would be a host authentication change and needs its own owner decision.
Multiple simultaneously answering owner clients need a live two-client test before anyone promises single-answerer semantics.
Remote terminal, workspace-file, and attachment behavior over the gateway exists for Web, but Rune's terminal is a local PTY today, so remote scope for those panels is a product decision, not a transport detail.
Finally, the throwaway WebSocket proof in this job demonstrates only framing.
It must not be cited as evidence that option (a) could ship, because it never exercised multi-client server state, authentication, or session ownership.

## Phase B addendum: gateway backend shipped, rows 116 and 119 stay Partial

This addendum records what Phase B actually landed and measured, in slice order.
Option (b) above is the shipped design: stdio stays the local transport behind the `Backend` seam (`runtime/backend.rs`), and `runtime/remote/` adds the gateway backend (`connect`, `rpc`, `mux`, `events`, `mapping`, `follow`, `backend`, plus the ignored live-fixture suite in `fixture_tests`).
Rows 116 and 119 remain Partial for the precise remainders named at the end of this addendum; neither row claims Yes.

### Crate rationale (measured)

`ureq = "3.6"` (3.6.0, rustls default) carries the `/connect` exchange and unary `/api` calls; its `cookies` and `json` features stay off, because Rune stores one whole Set-Cookie pair manually and parses envelopes with its existing serde_json.
A direct `rustls` dependency with the `ring` feature is also pinned, and the measurement behind it is recorded: ureq 3.6 switched its rustls provider from ring to aws-lc-rs, and the vendored browser-pane `net-trust` crate references `rustls::crypto::ring::default_provider` (it compiled against ureq 3.5's ring unification), so the build fails with E0433 until the ring feature is re-enabled directly.
`tungstenite = "0.30"` with `rustls-tls-webpki-roots` carries the sync mux socket.
Webpki roots are the only trust store in Phase B, so hosts behind a private CA need a public-CA endpoint or a trusted proxy; that limitation is deliberate and documented here rather than silently failing.
`uuid` with the `v4` feature mints RPC ids, mux stream ids, follow stream ids, and prompt request ids.

### Fixture deviation (measured)

The ignored live tests ran against real `dsh web` hosts started from the main checkout's built tree, because this worktree has no built client bundles: launching `pnpm dsh web` here fails in client-module reconciliation with ENOENT on `packages/client/ui-trajectory/lib/client.js`.
The gateway protocol is unchanged between those revisions for the exercised surface (exchange, `session/list`, `session/follow`, `session/prompt`, `$events` ready, writer-held), and the same tests should be rerun from this worktree after `pnpm run build:artifacts`.
Measured live results: backend roundtrip (exchange, Ready, session/list items, resume snapshot, prompt response, 27 events), two-client fan-out (client B received 17 session events after client A prompted), and second-host writer-held (below) all passed.
GUI app instances were never launched for this work; servers were local fixture processes started for the ignored tests and killed afterwards.

### Semantics corrections from live runs

Writer-held does not surface on follow: a second host on the same home completed a passive `session/follow` snapshot for a session the first host held, and the `session/writer-held` failure arrived only when the second host prompted, with details `{sessionId}`.
The held state therefore guards writes: prompt, retry, rename, and queue edit/remove/steer refuse locally (with the sidebar row labeled held), while follow/read continues to work.
Answering semantics are implemented from the gateway code, not yet live-proven: every answering client receives the waterfall, the first `result` or `rejected` outcome settles it, and the host sends a `cancel` frame to the others, which Rune surfaces as silent dismissal (`Event::ApprovalCancelled` for approvals, the existing `UserQuestionCancelled` for questions) so no second answer is posted.
Replacement-generation replay is likewise unverified: a mux close clears pending waterfalls and disconnects, a fresh `initialize` opens a new `$events` generation, and whether the host replays unsettled waterfalls into it was not exercised.

### Coverage and degraded methods

Session core is mapped: prompt (with image `mimeType` reshaped to `mediaType`, file receipts, preset pre-select), native slash lines to `commands/execute` (the gateway `session/prompt` does not route slash commands; the Web client calls `commands/execute` directly, and so does the mapper), resume via `session/follow` with `activate:true`, rename, fork, retry as an empty prompt, queue edit/remove/steer via `session/updateQueue`, and `files/upload` via `fileUploads/upload` with the session as `agentId`.
Admin surface is mapped with result reshaping: plugins list/set-enabled/install/remove/bundle toggle, bundles, market indexes/search/detail, settings describe/mutate, credentials describe/set/unset, schedule catalog/edit/run, account state/profile/balance/sign-in/sign-out/cancel/notifications, feedback list/put/delete, commands list (`agentId` is the session id), action cards (`agentId`), connector restart, and connector list from the first `mcpManager/watch` item reshaped to the connector row shape.
Every method without a gateway equivalent answers a typed `remoteUnsupported` Response error (data `{"remoteUnsupported": method}`) and never falls back to a local runtime silently.
The degraded list is exactly: `session/working-directory/set` (no remote), `presets/set-default` and `presets/composition` (registry service methods with no `@Remote`), `connectors/authorize`, `connectors/cancel-authorization`, and `connectors/sign-out` (no `@Remote` on the mcpManager auth methods; restart is remoted), and the cwd form of `skills/list` (the gateway `skills/list` is session-scoped `{request:{sessionId}}`, while Rune's caller passes a cwd).
Local-machine surfaces stay local in remote mode: the PTY terminal, workspace file tree/preview/edit, and archive copying from the local home; session listing and opening come from the gateway instead of the local scan, and exporting the in-memory transcript still works.
Presets roster rows pass through without a gateway-computed `isDefault`, and command completion relies on session events rather than a mapped `session.query.completed` emit.

### What remains for Yes

Row 116 needs host remotes (or an explicit local-only product decision) for the degraded list above, private-CA TLS support, and a durable per-device credential so pairing survives host restarts (today re-pairing is a manual paste of a fresh printed URL).
Row 119 needs the live two-client contention run in both answer orders against a credentialed fixture that raises real approval waterfalls, plus the replacement-generation replay check, before first-answer-wins can be claimed as measured rather than implemented-from-code.
Until those land, both rows stay Partial with the remainders named here and in `parity-audit-w0.md`.