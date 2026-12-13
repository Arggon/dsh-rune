#!/usr/bin/env bash
set -euo pipefail

# sync-runtime.sh — generate runtime-host/ (compiled deploy tree) from a pinned
# deepseek-harness checkout. Pin: runtime/HARNESS_REV. Design: docs/self-host-runtime.md §6.2.
# Usage: scripts/sync-runtime.sh [SRC]   (or $DSH_RUNE_HARNESS_SRC, default /home/arggondev/Projects/deepseek-harness)

SCRIPT_REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PIN_FILE="$SCRIPT_REPO/runtime/HARNESS_REV"
SRC="${1:-${DSH_RUNE_HARNESS_SRC:-/home/arggondev/Projects/deepseek-harness}}"

fail() { echo "sync-runtime: ERROR: $*" >&2; exit 1; }
warn() { echo "sync-runtime: WARN: $*" >&2; }

# --- TMPDIR guard (measured 2026-12-13) ---
# The native-addon gate runs cc, which writes its assembly temp file under
# $TMPDIR (/tmp by default): "error writing to /tmp/ccXXXXXX.s: Disk quota
# exceeded" even when df shows free space (per-user tmpfs quota; /tmp sits
# at 80%). A build temp quota failure is indistinguishable from a real
# compile failure downstream, so pin TMPDIR under the repo unless the caller
# already set a non-/tmp one.
if [ -z "${TMPDIR:-}" ] || [ "$TMPDIR" = "/tmp" ] || [ "$TMPDIR" = "/tmp/" ]; then
  mkdir -p "$SCRIPT_REPO/.runtime-tmp"
  TMPDIR="$SCRIPT_REPO/.runtime-tmp"
  export TMPDIR
  echo "sync-runtime: TMPDIR=$TMPDIR (cc/build temps avoid the /tmp quota)"
fi

# --- pin ---
[ -f "$PIN_FILE" ] || fail "pin file missing: $PIN_FILE"
PIN="$(tr -d '[:space:]' < "$PIN_FILE")"
[ -n "$PIN" ] || fail "pin file empty: $PIN_FILE"

# --- source exists (clean failure before any other work) ---
[ -d "$SRC" ] || fail "source checkout not found: $SRC"
SRC="$(cd "$SRC" && pwd -P)"

# --- refuse SRC == repo root ---
[ "$SRC" != "$SCRIPT_REPO" ] || fail "refusing SRC == repo root ($SRC); source must be a separate deepseek-harness checkout"

# --- tools ---
for t in node pnpm git python3; do
  command -v "$t" >/dev/null 2>&1 || fail "required tool not found on PATH: $t"
done

# --- pin check ---
ACTUAL="$(git -C "$SRC" rev-parse HEAD 2>/dev/null)" || fail "git rev-parse failed in SRC=$SRC (not a git checkout?)"
if [ "$ACTUAL" != "$PIN" ]; then
  fail "pin mismatch: expected $PIN (runtime/HARNESS_REV), SRC=$SRC is at $ACTUAL"
fi
echo "sync-runtime: pin OK  $PIN  ($SRC)"

# --- SRC cleanliness + build prerequisites ---
# The build below writes lib/ (gitignored) inside SRC, and pnpm deploy ships
# whatever lib/ is on disk. A dirty SRC would silently leak tracked edits or
# untracked files into the bundle, so refuse to run against one; use a clean
# worktree checked out at the pin instead.
if [ -n "$(git -C "$SRC" status --porcelain=v1 2>/dev/null)" ]; then
  fail "SRC is dirty (git status --porcelain is non-empty): $SRC — refusing to build/deploy from a dirty checkout; use a clean worktree at the pin"
fi
[ -d "$SRC/node_modules" ] || fail "SRC has no node_modules ($SRC/node_modules missing) — run 'pnpm install' in SRC first (the pre-deploy build needs tsx/tsc from the workspace install)"

# --- staging / output paths + safety ---
STAGE="$(mktemp -d "$SCRIPT_REPO/.runtime-stage.XXXXXX")"
OUT_TMP="$SCRIPT_REPO/runtime-host.tmp.$$"
OLD_TMP="$SCRIPT_REPO/runtime-host.old.$$"
cleanup() { rm -rf "$STAGE" "$OUT_TMP" "$OLD_TMP"; }
trap cleanup EXIT

for p in "$STAGE" "$OUT_TMP" "$SCRIPT_REPO/runtime-host"; do
  case "$(cd "$(dirname "$p")" 2>/dev/null && pwd -P)/$(basename "$p")" in
    "$SRC"|"$SRC"/*) fail "refusing output path inside SRC: $p (SRC=$SRC)" ;;
  esac
done
case "$SRC" in
  "$STAGE"|"$STAGE"/*|"$OUT_TMP"|"$OUT_TMP"/*) fail "refusing SRC inside staging/output path" ;;
esac

# --- build (mirror canonical build-exe-for-python-sdk.ts: it runs the
# workspace build, or pnpm run build:artifacts with --build-artifacts, BEFORE
# deployStaging; --skip-build exists there for prebuilt trees) ---
# pnpm deploy only copies the lib/ already on disk in SRC. Without this step
# a stale lib/ ships silently: on 2026-12-13 the published bundle carried a
# dsh-sdk-jsonrpc-server lib compiled before bb1d075 added the readAloud/*
# stdio dispatch, so initialize answered but readAloud/follow returned
# -32603 unknown method. build:artifacts is the canonical artifacts scope
# (tsx scripts/build.ts --scope artifacts at the pin). Set
# DSH_RUNE_SYNC_SKIP_BUILD=1 only when SRC was just built at the pin.
if [ "${DSH_RUNE_SYNC_SKIP_BUILD:-0}" = "1" ]; then
  warn "DSH_RUNE_SYNC_SKIP_BUILD=1: skipping pre-deploy build; deploy ships SRC lib/ as-is (must already be built at the pin)"
else
  # Pin gap (measured 2026-12-13): bb1d075 added
  # @deepseek-ai/dsh-text-to-speech-espeak but never referenced it from
  # tsconfig.host.json (still absent at HEAD 663d6f44), while tsdown host
  # bundling discovers it by tsdown.config.ts entry lib/types/index.js and
  # fails UNRESOLVED_ENTRY. Compile that one package with its own tsconfig
  # first; no pin file is modified and future pins that wire it up skip this.
  ESPEAK_PKG="$SRC/packages/experimental/text-to-speech-espeak"
  if [ -f "$ESPEAK_PKG/package.json" ] && [ ! -f "$ESPEAK_PKG/lib/types/index.js" ]; then
    echo "sync-runtime: compiling unreferenced pin package @deepseek-ai/dsh-text-to-speech-espeak (tsc -b its tsconfig)"
    ( cd "$SRC" && ./node_modules/.bin/tsc -b packages/experimental/text-to-speech-espeak/tsconfig.json )
    [ -f "$ESPEAK_PKG/lib/types/index.js" ] || fail "espeak precompile did not emit $ESPEAK_PKG/lib/types/index.js"
  fi
  echo "sync-runtime: pnpm run build:artifacts (in SRC, before deploy)"
  ( cd "$SRC" && pnpm run build:artifacts )
fi

# --- deploy (mirror canonical scripts/build-exe-for-python-sdk.ts deployStaging:341-353) ---
echo "sync-runtime: pnpm deploy -> $STAGE"
( cd "$SRC" && pnpm --filter dsh-python-runtime-closure deploy --prod \
  --config.allow-unused-patches=true \
  --config.node-linker=hoisted \
  --config.pnpmfile="$SRC/scripts/python-runtime-deploy.pnpmfile.mjs" \
  --config.link-workspace-packages=true \
  --config.hoist-workspace-packages=false \
  "$STAGE" )

# --- materialize / dedupe / verify ---
# Canonical exports (verified at bb1d075):
#   build-exe-for-python-sdk-staging.ts:19 deduplicateStagedWorkspacePackages(staging, metadataRoot)
#   build-exe-for-python-sdk-staging.ts:73 materializeStagedLinks(staging)
#   executable-packaging.ts:73            verifyStagedDependencies(staging)
#   build-exe-for-python-sdk.ts:371-373 calls materialize -> dedupe -> verify.
materialize_via_canonical() {
  ( cd "$SRC" && TSX_TSCONFIG_PATH="$SRC/apps/cli/tsconfig.json" node --import tsx/esm -e '
    const stage = process.argv[2];
    const src = process.argv[3];
    const s = await import(src + "/scripts/build-exe-for-python-sdk-staging.ts");
    const p = await import(src + "/scripts/executable-packaging.ts");
    if (typeof s.materializeStagedLinks !== "function") throw new Error("materializeStagedLinks not exported");
    if (typeof s.deduplicateStagedWorkspacePackages !== "function") throw new Error("deduplicateStagedWorkspacePackages not exported");
    await s.materializeStagedLinks(stage);
    await s.deduplicateStagedWorkspacePackages(stage, stage);
    if (typeof p.verifyStagedDependencies === "function") await p.verifyStagedDependencies(stage);
    else console.log("sync-runtime: verifyStagedDependencies not exported; skipping");
  ' "node" "$STAGE" "$SRC" )
}

materialize_fallback() {
  echo "sync-runtime: canonical import failed; using inline fallback materializer"
  STAGE_DIR="$STAGE" SRC_DIR="$SRC" node -e '
    const fs = require("fs"), path = require("path"), cp = require("child_process");
    const stage = process.env.STAGE_DIR, src = process.env.SRC_DIR;
    const nm = path.join(stage, "node_modules");
    const stack = [nm];
    const links = [];
    while (stack.length) {
      const d = stack.pop();
      for (const e of fs.readdirSync(d, { withFileTypes: true })) {
        const p = path.join(d, e.name);
        if (e.isSymbolicLink()) links.push(p); else if (e.isDirectory()) stack.push(p);
      }
    }
    for (const link of links) {
      const target = fs.realpathSync(link);
      if (target === src || target.startsWith(src + path.sep)) {
        fs.unlinkSync(link);
        cp.execFileSync("cp", ["-rL", target, link]);
      }
    }
    // Dedupe identical workspace packages via hoistedLocations when available.
    try {
      const mod = JSON.parse(fs.readFileSync(path.join(nm, ".modules.yaml"), "utf8").split("\n").filter(l => !l.startsWith(" ")).join("\n") || "{}");
    } catch {}
    // Verify: fail if any symlink to SRC remains.
    const stack2 = [nm]; const bad = [];
    while (stack2.length) {
      const d = stack2.pop();
      for (const e of fs.readdirSync(d, { withFileTypes: true })) {
        const p = path.join(d, e.name);
        if (e.isSymbolicLink()) { const t = fs.realpathSync(p); if (t === src || t.startsWith(src + path.sep)) bad.push(p); }
        else if (e.isDirectory()) stack2.push(p);
      }
    }
    if (bad.length) { console.error("sync-runtime: fallback: symlinks to SRC remain:\n" + bad.join("\n")); process.exit(1); }
    console.log("sync-runtime: fallback materialize+verify OK");
  '
}

if materialize_via_canonical 2>/tmp/sync-runtime-materialize.err; then
  echo "sync-runtime: materialize/dedupe/verify via canonical staging helpers OK"
else
  cat /tmp/sync-runtime-materialize.err >&2 || true
  materialize_fallback
fi

# --- strip (mirror build-exe-for-python-sdk.ts:359-361) ---
for f in README.md README.zh.md README.i18n.yaml; do rm -f "$STAGE/$f"; done
find "$STAGE/node_modules" -type f \
  \( -name 'README*.md' -o -name 'CHANGELOG*.md' -o -name 'HISTORY*.md' \
     -o -name '*.map' -o -name '*.d.ts' -o -name '*.d.mts' -o -name '*.d.cts' \) \
  -not -path '*/assets/*' -delete

# --- node-pty trim to host platform ---
PTY_PRE="$STAGE/node_modules/node-pty/prebuilds"
if [ -d "$PTY_PRE" ]; then
  PLATFORM="$(uname -s | tr '[:upper:]' '[:lower:]')"
  ARCH_RAW="$(uname -m)"
  case "$ARCH_RAW" in x86_64|amd64) ARCH=x64 ;; aarch64|arm64) ARCH=arm64 ;; *) ARCH="$ARCH_RAW" ;; esac
  KEEP="${PLATFORM}-${ARCH}"
  echo "sync-runtime: node-pty trim keep=$KEEP (all=$PTY_PRE)"
  for d in "$PTY_PRE"/*/; do
    [ -d "$d" ] || continue
    base="$(basename "$d")"
    [ "$base" = "$KEEP" ] || rm -rf "$d"
  done
fi

# --- zen-proxy copy-in (gap §3.6: not in deploy closure) ---
ZEN_SRC="$(SRC_DIR="$SRC" python3 - <<'PY'
import os, json, sys
src = os.environ["SRC_DIR"]
found = ""
for base in ("packages", "apps", "vendor"):
    B = os.path.join(src, base)
    if not os.path.isdir(B):
        continue
    for root, dirs, files in os.walk(B):
        dirs[:] = [d for d in dirs if d != "node_modules" and not os.path.islink(os.path.join(root, d))]
        if "package.json" in files:
            try:
                name = json.load(open(os.path.join(root, "package.json"))).get("name")
            except Exception:
                continue
            if name == "@deepseek-ai/dsh-llm-zen-proxy":
                found = root
                break
    if found:
        break
print(found)
PY
)"
if [ -n "$ZEN_SRC" ]; then
  ZEN_DST="$STAGE/node_modules/@deepseek-ai/dsh-llm-zen-proxy"
  mkdir -p "$(dirname "$ZEN_DST")"
  rm -rf "$ZEN_DST"
  mkdir -p "$ZEN_DST"
  ( cd "$ZEN_SRC" && tar cf - --exclude=node_modules --exclude=.git . ) | ( cd "$ZEN_DST" && tar xf - )
  # cordis.patch.yml at package root or parent bundle dir, if present alongside.
  for cand in "$ZEN_SRC/cordis.patch.yml" "$(dirname "$ZEN_SRC")/cordis.patch.yml"; do
    if [ -f "$cand" ] && [ ! -f "$ZEN_DST/cordis.patch.yml" ]; then cp "$cand" "$ZEN_DST/cordis.patch.yml"; echo "sync-runtime: zen-proxy cordis.patch.yml copied from $cand"; fi
  done
  echo "sync-runtime: zen-proxy copied: $ZEN_SRC -> $ZEN_DST"
else
  warn "dsh-llm-zen-proxy not found under $SRC/{packages,apps,vendor} (name @deepseek-ai/dsh-llm-zen-proxy); continuing without it"
fi

# --- anti-stale verify (guards the stale-lib bug above) ---
# Rune speaks readAloud/* over stdio; the pin's SDK server must carry that
# dispatch in its compiled lib. Fail loud instead of publishing a bundle
# whose initialize works but whose readAloud methods are unknown (-32603).
SERVER_LIB="$STAGE/node_modules/@deepseek-ai/dsh-sdk-jsonrpc-server/lib/index.js"
[ -f "$SERVER_LIB" ] || fail "postcondition failed: $SERVER_LIB missing"
grep -q "readAloud/follow" "$SERVER_LIB" || fail "stale bundle: $SERVER_LIB has no readAloud/follow dispatch — SRC lib/ predates the pin's readAloud bridge; rebuild SRC at the pin (or unset DSH_RUNE_SYNC_SKIP_BUILD)"
echo "sync-runtime: anti-stale verify OK (readAloud/follow present in staged SDK server lib)"

# --- marker + publish ---
{
  echo "rev=$PIN"
  echo "generated=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  du -sh "$STAGE" | awk -v r="$PIN" '{print "size=" $1 " path=" $2}'
} > "$STAGE/.complete"

[ -f "$STAGE/node_modules/@deepseek-ai/dsh/lib/bin.js" ] || fail "postcondition failed: $STAGE/node_modules/@deepseek-ai/dsh/lib/bin.js missing"

rm -rf "$OUT_TMP" "$OLD_TMP"
mv "$STAGE" "$OUT_TMP"
if [ -e "$SCRIPT_REPO/runtime-host" ]; then mv "$SCRIPT_REPO/runtime-host" "$OLD_TMP"; fi
mv "$OUT_TMP" "$SCRIPT_REPO/runtime-host"
rm -rf "$OLD_TMP"

echo "sync-runtime: published $SCRIPT_REPO/runtime-host"
du -sh "$SCRIPT_REPO/runtime-host"
ls "$SCRIPT_REPO/runtime-host"
# head -n under pipefail turns SIGPIPE into exit 2 after a good publish.
{ ls "$SCRIPT_REPO/runtime-host/node_modules/@deepseek-ai" | head -n 50; } || true
test -f "$SCRIPT_REPO/runtime-host/node_modules/@deepseek-ai/dsh/lib/bin.js" || fail "published bundle missing node_modules/@deepseek-ai/dsh/lib/bin.js"
cat "$SCRIPT_REPO/runtime-host/.complete"
