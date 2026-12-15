# Self-host runtime for dsh-rune: vendoring design

Status: design only (no code changed). Tree `tree-7dce79eb0a33a357`, task
#61. Measurements taken 2026-12-13 against EXT checkout
`/mnt/datos/Projects/deepseek-harness/.agents/worktrees/dsh-69397111-928c`
at rev `d61e237cd52155a8ae19f5dd15c10e2b7f53be47`, Rune worktree rev
`f0220f09dc41f20fa874354f5a6dfc9a8f9e433b`. All sizes below are my own
measurements unless labelled "lead".

## 1. Context and goal

Today dsh-rune is not self-sufficient: to talk to the DeepSeek Harness SDK
over stdio it must find a *complete source checkout* of deepseek-harness
(`package.json` + `apps/cli/src/bin.ts` + `apps/cli/tsconfig.json` +
installed `node_modules`, `src/runtime/launch.rs:249-254`) and launch it in
TypeScript source mode:

```
node --import tsx/esm apps/cli/src/bin.ts --profile sdk
  --patch apps/cli/src/sdk-source.cordis.patch.yml
  --patch <sdk-rune.cordis.patch.yml>
  --patch packages/bundle/web-app/presets/{standard,ptc,minimal,cordis}.patch.yml
  [--patch ~/.dsh/profiles/sdk/rune.cordis.patch.yml]
```

(`src/runtime/launch.rs:23-42,196-231`; resolution order Options hint →
`DSH_RUNE_REPO` → `DSH_INSTALL_DIR` parent → ancestor walk,
`launch.rs:256-330`; child `cwd` = checkout root; env adds
`TSX_TSCONFIG_PATH=<root>/apps/cli/tsconfig.json` and optionally `DSH_HOME`.)

Goal (owner): dsh-rune must run anywhere without a neighbouring
deepseek-harness checkout — no `~/Projects/deepseek-harness` dependence.
This doc evaluates three ways to ship the host runtime with rune:

- **A — vendor source**: copy the workspace source closure into rune
  (`runtime/`), keep the tsx source launch, install prod deps on first run.
- **B — vendor compiled**: ship the deployed `node_modules` tree
  (`pnpm deploy --prod` of the closure manifest), launch
  `node …/@deepseek-ai/dsh/lib/bin.js --profile sdk …` with no tsx and no
  source patch.
- **C — download first-run**: fetch a release-asset tarball of B into
  `~/.dsh/rune-runtime/<rev>` with verified download, repo stays tiny.

## 2. Measured sizes

How measured (all commands rerunnable):

- EXT totals: `bdu -d 1 <EXT>` → 13.4 GiB disk / 12.7 GiB apparent,
  229,252 files (`apps/` 8.0 GiB, `.cache/` 2.5 GiB, `node_modules/`
  2.3 GiB / 110,015 files, `packages/` 421 MiB). Lead measured 13.9 GiB
  full / `node_modules` 2.2 GiB / `apps` 8.4 GiB — same tree, tool variance.
- Workspace scan: python3 `os.walk(followlinks=False)` over
  `EXT/{packages,apps,vendor}` skipping `node_modules` and symlinked dirs,
  collecting every `package.json` name→dir (490 workspace packages).
- Closure: the deploy manifest `EXT/python/sdk-runtime/package.json`
  (name `dsh-python-runtime-closure`, lines: 162 `@deepseek-ai/*`
  `workspace:` deps) is only the *root set*. `pnpm deploy --prod` installs
  the transitive closure over `dependencies`+`optionalDependencies` —
  exactly the BFS in EXT's own verifier
  (`EXT/scripts/verify-runtime-closure.ts:44-115`: queue seeded from
  manifest deps, expanded over dependencies+optionalDependencies, peers
  must be explicit manifest deps). Replaying that BFS:
  **379 workspace packages** (162 roots + 217 transitive via
  `dependencies`, +2 via `optionalDependencies`:
  `@deepseek-ai/dsh-cua-macos`, `@deepseek-ai/dsh-cua-windows`).
  Both packages are absent from the lead's "162" framing; every size below
  is given for the 162-root set *and* the true 379 deploy closure.
- `src/`/`lib/` sizes: python3 walk per package dir, `followlinks=False`,
  symlinked dirs/files skipped, sum of `st_size`.
- External union: BFS from the 379 packages' `dependencies` (non-
  `@deepseek-ai`) through each located package's own `package.json`
  `dependencies`, resolved via `EXT/node_modules/<name>` then the
  `EXT/node_modules/.pnpm/*/node_modules/<name>` index (1,253 entries),
  deduped by realpath, nested `node_modules` excluded. 231 unique external
  packages. Native suspects then measured directly in `.pnpm`.

### 2.1 Verification of the lead's numbers

Lead reported `src-only 30.7 MiB/3922 files`, `src+lib 75 MiB/7870 files`
for "the 162-pkg closure". I cannot reproduce those numbers under either
closure definition (python walk, symlink-skip):

| Set | `src/` | `lib/` | `src`+`lib` |
|---|---|---|---|
| 162 manifest roots | 9.0 MiB / 871 | 44.3 MiB / 3,948 | 53.3 MiB / 4,819 |
| 379 deploy closure | 31.6 MiB / 3,700 | 204.1 MiB / 15,555 | 235.7 MiB / 19,255 |

The lead's 30.7 MiB src figure is close to the 379-closure src (31.6 MiB;
difference plausibly locale/`package.json` exclusion), but its 75 MiB
src+lib does not match either set — most likely it counted a `files`-field
payload (top-level `lib/*.js` only) rather than recursive `lib/`. The
decisive numbers for the decision are the tables in §2.2–2.3, measured
recursively and reproducibly as described above.

### 2.2 Option A — source closure

| Component | Size | Files | Notes |
|---|---|---|---|
| `src/` of 379 closure pkgs | 31.6 MiB | 3,700 | incl. `apps/cli/src` (0.05 MiB/10) and 7 vendor pkgs (0.26 MiB/31) |
| `*.patch.yml` in pkgs (excl. `src/lib`) | 0.20 MiB | 122 | incl. the 4 web-app presets under `packages/bundle/web-app/presets/` |
| `package.json` × 379 | 0.81 MiB | 379 | needed by tsx/node resolution |
| `locale/*.json` × 379 | 0.45 MiB | 2,490 | display metadata, plugin-manager |
| `tsconfig.base.json` + root `package.json` + `pnpm-workspace.yaml` | 0.10 MiB | 3 | tsx paths (see §4) |
| `pnpm-lock.yaml` (for frozen install) | 1.39 MiB | 1 | reproducibility |
| **Tracked payload subtotal** | **≈34.5 MiB** | ≈7k | |
| Prod `node_modules` after install | ≈240–262 MiB raw | ≈19k+ | same external union as B (§2.3), uncompressed on disk |
| tsx itself | missing from prod install | — | source launch needs tsx; it is a root *dev*Dependency in EXT, so A must add/promote it |

Vendor packages the closure needs (7): `@deepseek-ai/cordis`,
`cordis-plugin-group`, `cordis-plugin-include`, `cordis-plugin-loader`,
`cordis-plugin-timer`, `@deepseek-ai/cosmokit`, `@deepseek-ai/schemastery`
(all under `EXT/vendor/*`; `pnpm-workspace.yaml` also pins cosmokit/
schemastery via `link:` overrides). This vendored set is small (0.26 MiB
of `src/`) but non-optional: cordis/loader/include are the plugin runtime.

### 2.3 Option B — compiled closure

Workspace part (379 packages, recursive `lib/`):

| Component | Size | Files |
|---|---|---|
| `lib/` raw | 204.1 MiB | 15,555 |
| of which `*.map` (strippable) | 58.6 MiB | — |
| of which `lib/types/*.d.ts` (strippable) | 10.4 MiB | — |
| JS + other payload | 135.2 MiB | — |
| `*.md` in pkgs (skill instructions; exe route keeps `node_modules/**/*.md`) | ≈10.0 MiB | 1,204 |
| `package.json` / patches / locale (as in A) | ≈1.5 MiB | — |

External part (prod union, deduped by realpath):

| Component | Size |
|---|---|
| 231 packages via `dependencies` BFS | 170.5 MiB / 19,067 files |
| `optionalDependencies` platform pkgs (host linux-x64 only, *not* in the BFS above; `pnpm deploy --prod` installs them): `sherpa-onnx-linux-x64` 31.8 MiB, `@img/sharp-libvips-linux-x64` 53.5 MiB, `@img/sharp-linux-x64` 0.8 MiB, `@vscode/ripgrep-linux-x64` 5.5 MiB | ≈91.6 MiB |
| **External raw total** | **≈262 MiB** |
| node-pty trim (keep host prebuild only; measured prebuilds: darwin-*/linux-* ≈0.1 MiB each, win32-x64 11.7 MiB, win32-arm64 11.2 MiB; raw dir counted all platforms) | −≈23 MiB on a linux host |
| Strip `*.map`/`*.d.ts`/README/CHANGELOG (mirrors `EXT/scripts/build-exe-for-python-sdk.ts:359-361`) | −30–40% of JS text weight (estimate) |

Top external packages by size: `node-pty` 25.6 MiB (raw, all-platform
prebuilds), `openai` 23.0 MiB, `@google/genai` 12.9 MiB,
`@opentelemetry/semantic-conventions` 11.5 MiB, `web-streams-polyfill`
8.6 MiB, `@mixmark-io/domino` 7.4 MiB, `@modelcontextprotocol/{client,server}`
6.5/6.1 MiB, `zod` 5.9 MiB, `@agentclientprotocol/sdk` 5.3 MiB.

**B deployed total ≈ 330–400 MiB on disk** (≈135 MiB workspace JS/assets +
≈200–260 MiB external after trims/strips; ranges reflect strip variance).
Tarball (C) estimate ≈90–140 MiB compressed (JS compresses ~3:1; native
binaries barely) — an estimate, to be confirmed by actually staging §6.

Native/binary suspects (all host-configured; per-platform release assets
multiply these):

| Package | Size | Needed by | Risk |
|---|---|---|---|
| `node-pty` (+ prebuilds) | 25.6 MiB raw; ≈0.1–12 MiB trimmed per platform | `dsh-subprocess-local` | prebuild arch must match target; exe route stages target-only (`build-exe-for-python-sdk.ts:508-545`) |
| `sherpa-onnx-linux-x64` | 31.8 MiB | `dsh-experimental-speech-to-text-sensevoice` — **mounted by rune's patch** | largest speech cost; optional-dep platform filtering is load-bearing |
| `@img/sharp-libvips-linux-x64` (+`sharp-linux-x64` 0.8) | 54.3 MiB | `dsh-attachment-local` | largest single external; glibc variants multiply |
| `@vscode/ripgrep-linux-x64` (`bin/rg`) | 5.5 MiB | `dsh-util-ripgrep` | in node deploy this is a normal spawned file; exe route copies it as sidecar (`build-exe-for-python-sdk.ts:476-501`) |
| `koffi` | 1.7 MiB | fs-local, persistence, sandbox-acl, directory-picker | native FFI, platform prebuilds inside one pkg |
| `protobufjs` | 3.6 MiB | transitive | pure JS; listed only because it ships a build script |
| esbuild / rollup | **absent** from prod union | — (build-time only) | good: no bundler binaries leak into B |

### 2.4 Option C — download first-run

Same payload as B, delivered as a release asset: ≈90–140 MiB compressed
(estimate, §2.3), fetched once into `~/.dsh/rune-runtime/<rev>/`. Repo
payload ≈0 (pin file + script only). Rune already has the verified-download
machinery for exactly this shape (`src/update_client.rs:1-7`: static JSON
feed, SHA-256 verified download, atomic replace; `sha2` is already a
dependency, `Cargo.toml`).

### 2.5 Summary table

| | A source | B compiled vendored | C = B via download |
|---|---|---|---|
| Payload shipped in repo | ≈34.5 MiB tracked | ≈330–400 MiB tree (gitignored, generated) | ≈0 in repo; tarball release asset |
| First-run cost | `pnpm install --prod` (≈262 MiB externals + tsx) | none | one download ≈90–140 MiB |
| Launch | unchanged tsx source mode | `node lib/bin.js`, no tsx, no source patch | = B |
| Matches installed builds? | no (source patch disables typert-loader) | yes | yes |
| Offline dev (`cargo run` w/o EXT) | only after install step | works once generated | works after first download |

## 3. How installed `dsh` launches `--profile sdk` (no tsx, no source patch)

Evidence chain:

1. `@deepseek-ai/dsh` (`EXT/apps/cli/package.json`) declares
   `"bin": {"dsh": "lib/bin.js"}` and `files: [lib/*.js, lib/*.js.map,
   lib/types/*.d.ts, lib/types/*.d.ts.map, docs, src]`. The built
   `EXT/apps/cli/lib/bin.js` (1,182 B) is a thin carrier: it dynamic-imports
   `./bin-<hash>.js` and calls `runCli(options)` ("Installed CLI entry for
   disk launchers and embedded runtimes", `EXT/apps/cli/src/installed-bin.ts:4,14-24`).
   Same `runCli` as source: `EXT/apps/cli/src/bin.ts:36-44` — profile mode
   calls `runProfile({patchFiles: invocation.patches, …})`.
2. `runProfile` composes the patch stack in
   `EXT/apps/cli/src/profile-boot.ts:3-4,211-216,234`: bundle layers in
   `dsh.profile.bundles` order → profile's own `cordis.patch.yml` →
   `$DSH_HOME/cordis.patch.yml` home layer → `--patch` overlays
   (`overlayPaths: patchFiles.map(file => resolve(file))`, i.e. resolved
   against child `cwd`) → telemetry switch.
3. The `sdk` profile's bundles are
   `['@deepseek-ai/dsh-base', '@deepseek-ai/dsh-sdk-app']`
   (`EXT/packages/util/official-bundles/src/bundles.ts`,
   `PROFILE_TEMPLATES.sdk`). The sdk-app bundle patch
   (`EXT/packages/bundle/sdk-app/cordis.patch.yml`) mounts the JSON-RPC
   server and *configures* `typert-loader`
   (`config.packages: ['@deepseek-ai/dsh-file-reference']`); it does not
   disable it. The base bundle mounts the loader row
   (`EXT/packages/bundle/base/cordis.patch.yml:49-50`).
4. The source patch (`EXT/apps/cli/src/sdk-source.cordis.patch.yml`, 5
   lines) exists only because "Clean source checkouts have no
   build-generated Typert contributor modules" and disables `typert-loader`;
   "installed builds retain the complete dsh-base row". Measured: in built
   EXT, all **50 closure packages exporting `./typert` have their built
   `lib/typert.host.js` target present** (0 missing) — generation happens in
   the artifact build (`EXT/scripts/build.ts:116-117`: "Artifact steps
   generate Typert from source before Host compilation"). In a source
   checkout those `lib/` artifacts don't exist, so tsx mode must disable
   the loader. **Compiled mode must not apply the source patch.**
5. The 4 preset patches are *rune's addition*, not installed-dsh defaults:
   `launch.rs:35-40,208-211` appends them so rune exposes the shipped agent
   presets in its roster. They are plain YAML shipped in the web-app
   package's `files` (`presets/*.patch.yml`,
   `EXT/packages/bundle/web-app/package.json`), present in any deployed
   tree. Plugin-name check: all preset plugin names resolve inside the 379
   closure (`dsh-plugin-manager/tools`, `dsh-plugin-market/tools` are
   subpath exports of in-closure packages); EXT's verifier
   (`verify-runtime-closure.ts:115-130`) already enforces preset coverage
   for the deploy manifest.
6. Rune's own patch (`sdk-rune.cordis.patch.yml`, 24 plugin names): 23 of
   24 resolve in the 379 closure. **Exception:
   `@deepseek-ai/dsh-llm-zen-proxy` is in neither the 162 manifest nor the
   379 closure** (no closure package depends on it), yet rune mounts it
   (`disabled: true` by default; the Zen add-provider template enables it).
   A B/C bundle must add this one package explicitly (its deps
   `dsh-credentials`, `dsh-error`, `schemastery` are already in closure) —
   see §6.
7. The single-exe route is B plus packaging: `pnpm deploy --prod
   --filter dsh-python-runtime-closure --config.node-linker=hoisted
   --config.link-workspace-packages=true …`
   (`EXT/scripts/build-exe-for-python-sdk.ts:26-29,341-353`), then
   materialize symlinks + dedupe workspace packages
   (`build-exe-for-python-sdk-staging.ts`), strip maps/types/docs
   (`build-exe-for-python-sdk.ts:359-361`), and wrap with
   `runtime-bootstrap.mjs` + `@yao-pkg/pkg --sea`. The bootstrap adds
   resource downloads, subprocess-runner selection and SEA handling; a
   plain-fs deploy launched as `node lib/bin.js` needs none of it (source
   mode already proves plain launch works). The Python wheel is therefore
   irrelevant to rune's sdk launch: it packages the *same* closure into a
   single exe with embedded Node for Python-S SDK consumers
   (`EXT/python/sdk-runtime/README.md`); office/primary-runtime downloads
   serve `skill-office` authoring, not the sdk stdio server (sdk-app patch
   mounts `workspace-dependencies` disabled unless `DSH_PRIMARY_RUNTIME`
   is set).

**Bundled launch argv (B/C)** = source argv minus `--import tsx/esm`, minus
the source patch, with the entry replaced by the deployed
`lib/bin.js`, and with rune/preset/overlay patch paths made absolute
(see §5):

```
node <bundle>/node_modules/@deepseek-ai/dsh/lib/bin.js --profile sdk
  --patch <abs sdk-rune.cordis.patch.yml>
  --patch <abs bundle>/node_modules/@deepseek-ai/dsh-web-app/presets/standard.patch.yml
  … (ptc, minimal, cordis)
  [--patch ~/.dsh/profiles/sdk/rune.cordis.patch.yml]
```

`TSX_TSCONFIG_PATH` is dropped in bundled mode; `DSH_HOME` handling is
unchanged (`launch.rs:227-229`).

## 4. tsx resolution (why source mode needs the checkout layout)

TSX resolves `@deepseek-ai/*` imports to **source**, via tsconfig paths —
not via package `exports`. Evidence:

- `EXT/tsconfig.base.json` carries ~723 `@deepseek-ai/*` path aliases; the
  generated region (`:538` "BEGIN generated package aliases" …
  `:775` "END") maps e.g. `@deepseek-ai/dsh-sdk-app` →
  `./packages/bundle/sdk-app/src` (`:658`). The header comment states the
  intent: "Source-level resolution for every repo-local graph."
- `EXT/apps/cli/tsconfig.json` extends the base (`../../tsconfig.base.json`),
  and rune points tsx at it via `TSX_TSCONFIG_PATH` (`launch.rs:223-226`).
- Package `exports` point the other way: sampled `@deepseek-ai/dsh-session`,
  `@deepseek-ai/cordis`, `@deepseek-ai/dsh-sdk-app` all declare
  `"." → {types: ./lib/types/…, default: ./lib/index.js}` (compiled), with
  `./src/*` as a secondary export. Plain Node therefore loads `lib/`;
  tsx + paths loads `src/`.

Consequence: Option A cannot just copy `src/` trees — it must also copy
`tsconfig.base.json` (with its generated aliases consistent with the
vendored layout), `apps/cli/tsconfig.json`, and keep the EXT directory
shape (`packages/*/*`, `vendor/*`, `apps/*`) or regenerate paths. Option B
needs none of this: Node resolves `exports` → `lib/index.js` in the
deployed tree.

## 5. Option analyses

### A — vendor source + tsx (launch unchanged)

Pros: smallest tracked payload (≈34.5 MiB); reviewers can diff vendored
source against the pinned rev; debugging stays in familiar source mode;
sync = recopy + reinstall.
Cons/risks: (1) tsx is not in a prod install — A must promote/vendor tsx or
keep devDeps, breaking the "prod-only" story; (2) first run needs a full
`pnpm install` (≈262 MiB externals, network or warm store, minutes) —
worse than C's single tarball fetch; (3) tsconfig path-alias fragility
(§4): any upstream package move silently breaks resolution until paths are
regenerated (`pnpm run gen-tsconfig-paths`); (4) diverges from installed
builds (typert-loader disabled forever — the source patch becomes
permanent, so bundled-vs-installed behaviour drift is baked in);
(5) `pnpm-workspace.yaml` organises the copy; keeping the whole shape is
most of a checkout anyway.

### B — vendor compiled deploy tree

Pros: (1) matches installed builds exactly (typert retained, `lib/bin.js`
entry is the shipped artifact, §3); (2) no tsx, no path aliases, no
first-run install — the tree is runnable as copied; (3) EXT already owns
the deploy route (`pnpm deploy --prod` + materialize + dedupe + strip),
so rune's sync script mirrors proven steps rather than inventing packaging;
(4) works offline for `cargo run` once generated.
Cons/risks: (1) largest on-disk payload (≈330–400 MiB) — must be
gitignored/generated, never tracked (repo would carry ~400 MiB per pin
bump in history); (2) native deps are host/platform-specific (§2.3):
sherpa-onnx (31.8 MiB), sharp-libvips (53.5 MiB), ripgrep (5.5 MiB),
node-pty prebuilds must match the target platform/arch — a bundle generated
on linux-x64 does not run on macOS/Windows; (3) `dsh-llm-zen-proxy` gap
(§3.6) needs an explicit add-on step; (4) still requires system Node
≥ EXT engines (`^24.22.3 || >=26.13.1`); the exe route (embedded Node) is
the fix but is a much larger build (see §7 Q5); (5) debugging a bundled
failure means reading compiled JS + sourcemaps (stripped maps hurt —
keep `*.js.map` for workspace pkgs if size allows, strip only externals).

### C — download B on first run

Pros: repo stays at ≈0 payload; one verified tarball (≈90–140 MiB est.)
replaces A's install and B's repo bloat; reuse `update_client.rs`
machinery (SHA-256 verify + atomic rename, cache keyed by pin rev);
per-platform assets natural (5 EXT targets in
`EXT/python/sdk-runtime/platforms.json`).
Cons/risks: (1) first run needs network — offline dev machines break
(goal says "must be self-sufficient"; a cached bundle satisfies it after
first fetch, but CI/offline still needs B generated locally); (2) needs a
release pipeline publishing per-platform tarballs + checksums (rune has
no `.github/workflows/` today — this is new infra, owner wall); (3) cache
invalidation/GC policy (`~/.dsh/rune-runtime/<rev>` per pin; stale revs
trimmed manually, mirroring EXT's resource-cache stance).

### Cross-cutting: cordis patch paths, DSH_HOME, overlay

- Patch args are resolved against child `cwd` (`profile-boot.ts:234`).
  Source mode gets away with relative paths because `cwd` = checkout root.
  Bundled mode must pass **absolute** patch paths (rune patch via existing
  `rune_patch_arg` manifest/exe-adjacent logic, `launch.rs:51-75`; presets
  under bundle `node_modules/@deepseek-ai/dsh-web-app/presets/`; overlay
  already absolute) and may then keep `cwd` = bundle root for profile-dir
  anchoring. Do not rely on cwd-relative resolution in bundled mode.
- Per-profile overlay `~/.dsh/profiles/sdk/rune.cordis.patch.yml`
  (`src/profile_config/rune_overlay.rs:20`,
  `src/profile_config.rs:23`) is appended last when present
  (`launch.rs:181-187`) — unchanged in B/C; it lives in `DSH_HOME`, never
  in the bundle. The home layer `$DSH_HOME/cordis.patch.yml` is applied by
  profile-boot regardless of launch mode.
- `DSH_HOME`: bundled mode keeps `runtime_env`'s `DSH_HOME` injection and
  drops only `TSX_TSCONFIG_PATH`.

## 6. Recommendation

**Adopt B (compiled vendored deploy tree), generated by a sync script into
a gitignored `runtime-host/`, delivered later as C-shaped release assets.**

Rationale: B is the only option that (a) is behaviour-identical to
installed `dsh` (typert-loader retained; no permanent source-patch
divergence), (b) needs no first-run install or network, (c) reuses EXT's
own proven deploy pipeline instead of new packaging, and (d) drops the
tsx/path-alias fragility entirely. C is B's distribution channel, not a
competing runtime — recommending "B now, C as its release form" keeps one
launch path. A perpetuates source-mode drift (disabled typert-loader,
install-at-first-run, alias maintenance) for a ≈34 MiB saving that B's
gitignored generation already avoids in-repo.

### 6.1 launch.rs resolution redesign

Introduce a second root kind, **bundle root**, alongside checkout root.
A complete bundle has: `node_modules/@deepseek-ai/dsh/package.json`,
`node_modules/@deepseek-ai/dsh/lib/bin.js`,
`node_modules/@deepseek-ai/dsh-web-app/presets/{standard,ptc,minimal,cordis}.patch.yml`,
and the rune patch resolvable via `rune_patch_arg`-style lookup.

Proposed resolve order (explicit user intent still wins; bundled wins over
implicit walks):

1. `Options::repo_root` if complete checkout (caller hint, unchanged)
2. `DSH_RUNE_BUNDLED_HOST` env if complete bundle (**new**, explicit override;
   mirrors `DSH_RUNE_REPO` semantics for the bundled kind)
3. exe-adjacent `runtime-host/` if complete bundle (installed binary)
4. `CARGO_MANIFEST_DIR/runtime-host/` if complete bundle (`cargo run` dev)
5. `DSH_RUNE_REPO` complete checkout (unchanged)
6. `DSH_INSTALL_DIR` parent complete checkout (unchanged)
7. ancestor walk for complete checkout (unchanged)

Open precedence question for owner (§7 Q6): whether `DSH_RUNE_REPO` should
outrank exe-adjacent bundle. Proposal above keeps explicit env overrides
(2, 5) above implicit adjacency (3, 4) and walks (7); swap 3↔5 if installed
bundles must beat a stray developer checkout env.

Bundled argv/env per §3; `LaunchSpec.cwd` = bundle root; errors reuse the
typed style (`RepoIncomplete`-analog naming the first missing bundle part).
Source mode remains the fallback and its tests
(`argv_matches_the_source_launch`, `launch.rs:480-503`) stay intact.

### 6.2 Sync mechanism

- `runtime/HARNESS_REV` (tracked): one line, full SHA
  (`d61e237cd52155a8ae19f5dd15c10e2b7f53be47` at time of writing).
- `scripts/sync-runtime.sh` (tracked): args = EXT checkout path
  (or `$DSH_RUNE_HARNESS_SRC`); verifies `git -C <src> rev-parse HEAD`
  equals the pin (fail loud on mismatch); runs the EXT deploy route into
  `runtime-host/`:
  `pnpm --filter dsh-python-runtime-closure deploy --prod
  --config.allow-unused-patches=true --config.node-linker=hoisted
  --config.link-workspace-packages=true --config.hoist-workspace-packages=false
  --config.pnpmfile=<EXT>/scripts/python-runtime-deploy.pnpmfile.mjs`
  (flags mirror `build-exe-for-python-sdk.ts:341-353`); then materializes
  links, dedupes workspace packages, strips `*.map`/`*.d.ts`/
  README/CHANGELOG under `node_modules` (mirroring `:359-361` + staging
  helpers), trims node-pty to the host prebuild, **copies the
  `dsh-llm-zen-proxy` package (+`lib/`) into the bundle** (§3.6), and
  writes `runtime-host/.complete` containing pin rev + tree SHA-256.
  The script mirrors EXT steps by invoking EXT's own staging helpers where
  importable rather than reimplementing them (first-slice decision).
- `.gitignore`: add `/runtime-host/` (pin + script stay tracked).

### 6.3 First verifiable slice (exact files)

1. `runtime/HARNESS_REV` — pin `d61e237cd52155a8ae19f5dd15c10e2b7f53be47`.
2. `scripts/sync-runtime.sh` — as §6.2; must be idempotent and refuse to
   run on pin mismatch.
3. `.gitignore` — `+/runtime-host/`.
4. `src/runtime/launch.rs` — bundle predicate + candidates 2–4 (§6.1),
   bundled argv builder (no tsx, no source patch, absolute patch paths,
   no `TSX_TSCONFIG_PATH`), `DSH_RUNE_BUNDLED_HOST` handling, unit tests
   (bundled argv shape; precedence: bundle beats ancestor walk, explicit
   env beats bundle; incomplete-bundle error names missing part).
   Source-mode code paths untouched.
5. `build.rs` — **explicitly out of slice**: do not copy a ~350 MiB tree on
   every `cargo build`. Generation is the sync script's job; release
   packaging copies `runtime-host/` beside the exe.
6. Smoke test (manual, documented in this file's PR): copy rune tree +
   generated `runtime-host/` to `/tmp/rune-smoke`, run with
   `DSH_RUNE_REPO` unset and no EXT ancestor, via `cargo run` headless
   snap **or** stdio probe (`initialize` + read-aloud/plan probe) —
   pass = SDK answers without any checkout on the walk path. Negative:
   remove `runtime-host/node_modules/@deepseek-ai/dsh/lib/bin.js` →
   typed error naming the missing bundled part; restore the file → works.

Out of slice: C download pipeline, per-platform release assets, exe/SEA
embedding, zen-proxy upstream manifest fix.

## 7. Open questions for owner

1. **Distribution of B**: gitignored-generated (dev) + release asset (C
   mechanics) — confirm, vs tracked vendor in git (≈350 MiB payload and
   history bloat per pin bump; not recommended) vs download-only.
2. **Platforms**: host-only bundle now (linux-x64 measured), or all five
   EXT targets from day one? Native payload (sherpa 31.8 + sharp-libvips
   53.5 + ripgrep 5.5 + node-pty per platform) multiplies per target.
3. **zen-proxy gap**: add `@deepseek-ai/dsh-llm-zen-proxy` to EXT's deploy
   manifest upstream, or keep rune's sync-script overlay copy? Profile
   parity prefers upstream; sync overlay is self-contained.
4. **Shrink candidates**: sherpa-onnx (SenseVoice local STT, 31.8 MiB) and
   sharp-libvips (53.5 MiB) are mounted by rune's patch / closure — keep,
   or patch-disable to cut ≈85 MiB? (SenseVoice is rune-mounted;
   verify before cutting.)
5. **Node floor**: B still needs system Node ≥24.22.3 (`EXT/package.json`
   engines; host here is v26.14.0). Accept, or embed Node via the exe route
   (removes the requirement, adds SEA build + sidecars §3.7)?
6. **Precedence**: `DSH_RUNE_REPO` vs exe-adjacent bundle (§6.1) — which
   wins when both exist?

## Appendix: key citations

| Fact | Citation |
|---|---|
| Current resolve order + completeness predicate | `src/runtime/launch.rs:8-15,249-254,256-330` |
| Source argv (tsx, source patch, presets) + env | `src/runtime/launch.rs:23-42,196-231` |
| Rune patch resolution (manifest/exe-adjacent) | `src/runtime/launch.rs:51-75` |
| Per-profile overlay path + append-last | `src/profile_config/rune_overlay.rs:20`; `src/runtime/launch.rs:181-187` |
| `bin=dsh → lib/bin.js`, `files` payload | `EXT/apps/cli/package.json` |
| Installed carrier imports `bin-<hash>.js` | `EXT/apps/cli/lib/bin.js`; `EXT/apps/cli/src/installed-bin.ts:14-24` |
| Profile mode → `runProfile(patchFiles)` | `EXT/apps/cli/src/bin.ts:36-44` |
| Patch-stack order; `cwd`-relative overlay resolution | `EXT/apps/cli/src/profile-boot.ts:3-4,211-216,234` |
| sdk bundles = base + sdk-app | `EXT/packages/util/official-bundles/src/bundles.ts` (`PROFILE_TEMPLATES.sdk`) |
| sdk-app keeps typert-loader (config only) | `EXT/packages/bundle/sdk-app/cordis.patch.yml` |
| Base mounts typert-loader row | `EXT/packages/bundle/base/cordis.patch.yml:49-50` |
| Source patch rationale (no generated modules in clean checkouts) | `EXT/apps/cli/src/sdk-source.cordis.patch.yml:1-5` |
| Typert generation in artifact build | `EXT/scripts/build.ts:116-117` |
| Deploy route flags (`pnpm deploy --prod`, hoisted, link-workspace) | `EXT/scripts/build-exe-for-python-sdk.ts:26-29,341-353` |
| Strip maps/types/docs; ripgrep sidecar; node-pty staging | `EXT/scripts/build-exe-for-python-sdk.ts:359-361,476-501,508-545` |
| Closure verifier BFS semantics | `EXT/scripts/verify-runtime-closure.ts:44-115` |
| tsconfig source aliases (generated region) | `EXT/tsconfig.base.json:1-35,538,658,775` |
| Package `exports` → `lib/` (default) | e.g. `EXT/packages/core/session/package.json`, `EXT/vendor/cordis/package.json` |
| Presets shipped in web-app `files` | `EXT/packages/bundle/web-app/package.json` |
| Verified-download machinery (for C) | `src/update_client.rs:1-7` |

### Addendum: master re-pin (2026-12-15)

The pin advanced to master HEAD `5cbf6b8d614020bb10f4c1343b0f26c61a40767f`
(40 commits past the `dsh-v0.3.0-rc.2` tag; master still reports version
`0.3.0-rc.2`, so the pin is identified by SHA). Both vendored patches apply
cleanly on HEAD unchanged (`git apply --check` verified). Delta absorbed:
llm-pi-ai 1.9.0 -> 1.10.0 (39 catalog entries removed, OpenRouter limits
lowered, `xhigh`/`off`/`minimal` reasoning levels retired, GPT-6.3 Astra
added; pi-ai image default 2000px when a dimension is uncapped), agent
test registration moved to `agent-loop-testkit` (no production surface in
Rune), Web greet / connectors-import / WebKit model-menu fixes (Web-only;
Rune mounts none of those packages). Wire `packages/sdk/*` and all `@Remote`
signatures Rune maps are byte-identical across the range. The pi-ai 1.10
catalog refresh also exposed pre-existing drift in Rune's hardcoded
`opencode-go` table (16 ids the installed catalog never described, 58 valid
ids it omitted — identical in the 1.9.0 catalog, so not a 1.10 regression):
the table now mirrors `opencode.json` exactly (91 ids) with a drift-catching
test. Bundle evidence: `build:artifacts` 8/8 gates, anti-stale OK, stdio
smoke PASS (initialize / follow sign-in-required / plan seq=9947), isolated
copy PASS; full cargo suite green after adapting fixtures to the refreshed
catalog and making one worktree fixture immune to the session TMPDIR that
points inside the worktree.

### Addendum: rc.2 re-pin (2026-12-14)

The pin moved `bb1d075` -> `3c8592f5417a5cb74e52832ac656260f3a3b58ee`
(tag `dsh-v0.3.0-rc.2`; upstream master sits 40 commits ahead at the same
reported version — pi-ai 1.10.0, the `agent-testing` testkit move and the
connectors-import hide are post-tag, so the tag pin keeps pi-ai 1.9.0). The
old pin object never reached the canonical clone (`not our ref` from GitHub;
it was an EXT-local commit), which forces the new sync shape:
`scripts/sync-runtime.sh` keeps SRC read-only, clones a private copy of the
pin under `.runtime-tmp/build-src/`, applies the vendored Rune patches from
`patches/` (`sdk-readaloud-bridge.patch`: SDK stdio `readAloud/*` dispatch +
protocol wire types + streaming transport; `worktrees-remote.patch`: the
`worktrees` TypertRemoteService), then builds and deploys from there. SRC
only needs to contain the pin object — no clean tree, no checkout at the pin.
Reproducing a bundle from a different machine: a complete deepseek-harness
clone as SRC + this repo (patches included) + `pnpm install` on first sync.
Repo-local pnpm store (`.runtime-tmp/pnpm-store`) for install **and** deploy:
the shared store DB failed with `ERR_SQLITE_ERROR` at deploy time during this
re-pin (install passed, deploy re-opened the global DB). Evidence on the new
bundle (583M, `.complete` rev matches the pin): `build:artifacts` 8/8 gates
pass with both patches applied; stdio smoke PASS (`initialize`,
`readAloud/follow` -> `sign-in-required` credential-free, `readAloud/plan`
`seq=9947` / 1 segment for message `2e618c2e-74d6-44ed-b8c3-f54704132855`) and
PASS again from an isolated tree copy without `DSH_RUNE_REPO` or a checkout
ancestor; `cargo test` 1078 passed / 8 ignored + 1 sandbox-only diagnostics
failure (passes outside the sandbox: read-only FS artifact, not a regression).
The espeak precompile guard in the sync is now a no-op at this pin (package
absent upstream) and stays only as a self-heal for future pins.

## Appendix: live smoke evidence (2026-12-13, branch dsh-10ec6d87-694f)

Pin `bb1d0752560e70d4c4c3ce919f651ec1bd46cd72` (`runtime/HARNESS_REV`).
Bundle regenerated by `scripts/sync-runtime.sh` from a clean detached
worktree at the pin: 573M, `runtime-host/.complete` rev matches. The sync
now builds before deploying (`pnpm run build:artifacts`, mirroring
`build-exe-for-python-sdk.ts`), refuses a dirty SRC, pins `TMPDIR` under
the repo (cc temps quota-fail on /tmp at 80%), precompiles the pin's
unreferenced `dsh-text-to-speech-espeak` package (absent from
`tsconfig.host.json` at bb1d075 and at HEAD; tsdown host bundling fails
`UNRESOLVED_ENTRY` without it), and verifies post-deploy that the staged
SDK server lib carries `readAloud/follow` dispatch (anti-stale guard: the
first published bundle shipped a pre-bridge lib and answered
`initialize` but returned `-32603` for `readAloud/follow`).

Stdio probe (`scripts/smoke-probe.mjs`), `DSH_RUNE_REPO` unset,
`DSH_HOME` a temp copy under /mnt/datos of the real session
`session-10ec6d87-b293-4c42-ac72-74ff2cb11a6c`:

1. Repo bundle: `initialize` OK; `readAloud/follow` OK
   (`state="sign-in-required"`, voices stella/tide — temp home has no
   credentials); `readAloud/plan` for message
   `2e618c2e-74d6-44ed-b8c3-f54704132855` OK (`seq=9947`, 1 segment).
2. Copied tree (`/mnt/datos/Projects/dsh-rune-smoke-copy`, repo without
   `target` + `runtime-host/`, no complete-checkout ancestor): same
   three calls PASS against the copy's own bundle.
3. Negative: renaming `runtime-host/.../dsh/lib/bin.js` makes explicit
   `DSH_RUNE_BUNDLED_HOST` resolution fail with typed
   `BundleIncomplete` naming `node_modules/@deepseek-ai/dsh/lib/bin.js`
   (unit test `explicit_incomplete_bundle_env_is_a_typed_error`, green);
   restoring the file returns `complete`.

`@deepseek-ai/dsh-llm-zen-proxy` does not exist at pin bb1d075 (only in
EXT rev d61e237); the sync warns and continues, and the bundled host
starts and answers stdio without it (mounted `disabled: true` in
`sdk-rune.cordis.patch.yml`). Suite at close: 1077 passed / 0 failed /
8 ignored, clippy clean.
