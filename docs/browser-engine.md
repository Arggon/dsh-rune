# Embedded browser engine

Rune's Browser view uses the `browser-pane` client and the on-demand
**OpenCode Browser Engine** CEF sidecar from
[anomalyco/opencode-rune](https://github.com/anomalyco/opencode-rune)
(MIT; CEF is BSD-3-Clause with its notices shipped in the archive).

The app binary contains no C++ or CEF. At runtime `browser-pane` finds an
installed engine or fetches it from the configured source after the first
frame, verifies the pinned trust rule, and talks to it over a private Unix
socket. Pages render through Rune's native surface; browser tabs, address
navigation, and input stay inside the Rune window.

## Development

Build with an engine binary and point Rune at it:

```sh
cargo build
OPENCODE_BROWSER_ENGINE_BIN="/path/OpenCode Browser Engine/opencode-browser-engine" \
  ./target/debug/dsh-rune
```

`OPENCODE_BROWSER_ENGINE_BIN` and `OPENCODE_BROWSER_SOCKET` are debug-build
overrides. A release build must set `OPENCODE_BROWSER_ENGINE_SOURCE` and
`OPENCODE_BROWSER_ENGINE_TRUST` at compile time; without a source the pane
reports `NotPublished` and keeps its tab model.

The upstream Linux engine is currently built with Chromium's OS sandbox off
(`--no-sandbox`). Treat rendered pages as untrusted and isolate or sandbox the
sidecar before shipping the browser in a release; this repository does not yet
provide a sandboxed engine artifact.

## Platform links

Account Usage and Top up links open in the embedded browser. **Host UI** in the
browser tab bar opens `DSH_WEB_URL` (default `http://127.0.0.1:3080`), so a
running DSH Web client, its plugin-built pages, and remote/Liveshare viewer
URLs can render in the same pane. The default Web URL requires a token; paste
an authenticated URL from `dsh web` or a remote deployment.
