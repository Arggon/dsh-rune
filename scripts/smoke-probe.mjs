#!/usr/bin/env node
// Stdio smoke probe for the bundled compiled host (self-host proof).
//
// Spawns `node <bundle>/node_modules/@deepseek-ai/dsh/lib/bin.js --profile sdk`
// with the rune patch + the four web-app preset patches, speaks newline-delimited
// JSON-RPC over stdio, and drives: initialize -> readAloud/follow -> readAloud/plan.
//
// Usage (all paths absolute; nothing may live under /tmp):
//   node scripts/smoke-probe.mjs --bundle <repo-or-copy> --home <DSH_HOME tmp under /mnt/datos> \
//     --session-id <id> --message-id <uuid> [--cwd <repo cwd>] [--timeout-ms 60000]
//
// Exit 0 only when all three calls answer (initialize ok, follow returns state,
// plan returns seq/segments). Logs every request/response line to stderr/stdout.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join } from "node:path";
import readline from "node:readline";

const args = process.argv.slice(2);
const opt = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 && i + 1 < args.length ? args[i + 1] : fallback;
};

const bundleRoot = opt("--bundle", "");
const dshHome = opt("--home", "");
const sessionId = opt("--session-id", "");
const messageId = opt("--message-id", "2e618c2e-74d6-44ed-b8c3-f54704132855");
const cwd = opt("--cwd", bundleRoot);
const timeoutMs = Number(opt("--timeout-ms", "60000"));

function fail(msg) {
  console.error(`SMOKE-FAIL: ${msg}`);
  process.exit(1);
}
if (!bundleRoot || !dshHome || !sessionId) {
  fail("--bundle, --home and --session-id are required");
}
if (bundleRoot.startsWith("/tmp/") || dshHome.startsWith("/tmp/")) {
  fail("bundle/home must not be under /tmp (tmpfs at 80%)");
}

const binJs = join(bundleRoot, "runtime-host/node_modules/@deepseek-ai/dsh/lib/bin.js");
const runePatch = join(bundleRoot, "sdk-rune.cordis.patch.yml");
const presets = ["standard", "ptc", "minimal", "cordis"].map((n) =>
  join(bundleRoot, `runtime-host/node_modules/@deepseek-ai/dsh-web-app/presets/${n}.patch.yml`),
);
for (const p of [binJs, runePatch, ...presets]) {
  if (!existsSync(p)) fail(`missing required path: ${p}`);
}

const hostCwd = join(bundleRoot, "runtime-host");
const argv = [
  binJs,
  "--profile",
  "sdk",
  "--patch",
  runePatch,
  ...presets.flatMap((p) => ["--patch", p]),
];
console.log(`spawn: node ${argv.join(" ")}`);
console.log(`cwd=${hostCwd} DSH_HOME=${dshHome} initialize.cwd=${cwd}`);

const child = spawn("node", argv, {
  cwd: hostCwd,
  env: { ...process.env, DSH_HOME: dshHome },
  stdio: ["pipe", "pipe", "pipe"],
});
child.stderr.on("data", (d) => process.stderr.write(`[host-stderr] ${d}`));

const pending = new Map();
const rl = readline.createInterface({ input: child.stdout });
rl.on("line", (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;
  let frame;
  try {
    frame = JSON.parse(trimmed);
  } catch {
    console.log(`[non-json stdout] ${trimmed.slice(0, 300)}`);
    return;
  }
  console.log(`[recv] ${trimmed.slice(0, 2000)}`);
  if (frame.id !== undefined && pending.has(frame.id)) {
    const { resolve, timer } = pending.get(frame.id);
    clearTimeout(timer);
    pending.delete(frame.id);
    resolve(frame);
  }
});

let nextId = 1;
function call(method, params) {
  const id = nextId++;
  const payload = JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n";
  console.log(`[send id=${id}] ${payload.trim().slice(0, 1000)}`);
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`timeout after ${timeoutMs}ms waiting for ${method} (id=${id})`));
    }, timeoutMs);
    pending.set(id, { resolve, timer });
    child.stdin.write(payload);
  });
}

const alive = () =>
  new Promise((r) => setTimeout(r, 50)).then(() => {
    if (child.exitCode !== null) fail(`host exited early with code ${child.exitCode}`);
  });

try {
  const init = await call("initialize", {
    cwd,
    provider: "deepseek-official",
    model: "deepseek-flash",
  });
  await alive();
  if (init.error) fail(`initialize error: ${JSON.stringify(init.error)}`);
  console.log(`OK initialize: ${JSON.stringify(init.result).slice(0, 500)}`);

  const follow = await call("readAloud/follow", {});
  if (follow.error) fail(`readAloud/follow error: ${JSON.stringify(follow.error)}`);
  const followState = follow.result?.state ?? follow.result;
  if (followState === undefined) fail(`readAloud/follow returned no state: ${JSON.stringify(follow.result).slice(0, 500)}`);
  console.log(`OK readAloud/follow state: ${JSON.stringify(followState).slice(0, 500)}`);

  const plan = await call("readAloud/plan", { sessionId, messageId });
  if (plan.error) fail(`readAloud/plan error: ${JSON.stringify(plan.error)}`);
  const result = plan.result ?? {};
  const hasSeq = result.seq !== undefined;
  const hasSegments = Array.isArray(result.segments);
  console.log(
    `OK readAloud/plan: seq=${JSON.stringify(result.seq)} segments=${hasSegments ? result.segments.length : "n/a"} keys=${Object.keys(result).join(",")}`,
  );
  if (!hasSeq && !hasSegments) {
    fail(`readAloud/plan returned neither seq nor segments: ${JSON.stringify(result).slice(0, 800)}`);
  }
  console.log("SMOKE-PASS: initialize + readAloud/follow + readAloud/plan all answered");
  child.stdin.end();
  child.kill("SIGTERM");
  process.exit(0);
} catch (err) {
  console.error(`SMOKE-FAIL: ${err.message}`);
  try {
    child.kill("SIGKILL");
  } catch {}
  process.exit(1);
}
