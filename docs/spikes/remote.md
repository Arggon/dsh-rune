# Remote connection — decision residue

Status: landed (parity row 116 Yes, row 119 Yes). Stdio stays the local transport behind the `Backend` seam; `runtime/remote/` is the gateway backend. Live-fixture proof runs are `#[ignore]`d tests (`runtime/remote/fixture_tests.rs`) needing manually started `dsh web` hosts — they do not run in default `cargo test`. Everything without a gateway equivalent answers typed `remoteUnsupported`; there is no silent local fallback.

## Security model (keep — no check enforces this)

- Pairing: operator pastes the printed `dsh web` URL (or sets `DSH_RUNE_REMOTE_URL`/`DSH_RUNE_REMOTE_TOKEN`); one `/connect` exchange swaps the launch token for a signed cookie. Rune stores only the cookie credential, never the launch token after exchange. Revocation is host-side Peer disposal.
- Encryption follows the bind: loopback may use plain HTTP/WS; non-loopback requires TLS or a trusted HTTPS proxy. Rune refuses plain `http://`/`ws://` bases for non-loopback hosts — the cookie and every prompt would cross the LAN in clear text. Webpki roots are the only trust store: private-CA hosts are unsupported (deliberate, not silent failure).
- Storage: remote profiles live under `<DSH_HOME>/rune/` at mode `0600` in a `0700` directory; a loose file is refused on load; the cookie is redacted from `Debug` and diagnostics. Never store DeepSeek account credentials or provider API keys in Rune — those stay host-side. A stolen Rune profile grants host access only until the host revokes the Peer, and nothing after expiry.
- Exposure: Rune records only the operator-entered URL. It scans no network, accepts no inbound connections, and publishes no listener. Manual entry plus the printed host URL is the discovery story.
- Lifetime: launch tokens and API Peers are per host process. Pairing does not survive a host restart; paste a fresh URL and choose Re-pair. A durable per-device credential would be a host authentication change needing its own owner decision.

## Session lock

One host owns sessions for many clients. Writer-held guards writes (prompt, retry, rename, queue edit/remove/steer refuse locally; the sidebar row is labeled held) while follow/read continues. Every answering client receives an approval/question waterfall; the first answer settles it and the host cancels the others, surfaced as silent dismissal — never a second answer.
