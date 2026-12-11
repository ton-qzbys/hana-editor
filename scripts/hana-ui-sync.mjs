#!/usr/bin/env node
// Copies one hana-ui commit into an app: ui/src/hana-ui/ (an exact copy of hana-ui's src/) + ui/hana-ui.lock (version from
// hana-ui's package.json, full commit, sha256 of every file). The app's lock vitest then fails if anyone edits a shared file
// inside the app. No git tags: an app pins a commit (the owner's choice, 2026-12-09).
//
//   node scripts/hana-ui-sync.mjs release/v0.1.0             # the newest commit of that branch, from GitHub
//   node scripts/hana-ui-sync.mjs 05ac9bc                    # one commit (7-40 hex), from GitHub
//   node scripts/hana-ui-sync.mjs 05ac9bc --from ../hana-ui  # from a local clone
//   node scripts/hana-ui-sync.mjs --check                    # only compare the folder with the lock
//
// Run it from the app's root (the folder that holds ui/); --ui <dir> for another place. No npm package and no token at build
// time: the copy is committed, so every machine builds offline the same way.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative, resolve } from "node:path";

export const DEFAULT_SOURCE = "https://github.com/ton-qzbys/hana-ui.git";

/** Same rule as src/checks/lock.ts: line endings made "\n", then sha256. */
export function hashFolder(dir) {
  const files = (d) => readdirSync(d).flatMap((n) => { const p = join(d, n); return statSync(p).isDirectory() ? files(p) : [p]; });
  const out = {};
  for (const p of files(dir).sort()) {
    const rel = relative(dir, p).split("\\").join("/");
    out[rel] = createHash("sha256").update(readFileSync(p).toString("latin1").replace(/\r\n/g, "\n")).digest("hex");
  }
  return out;
}

export function parseArgs(argv) {
  const a = { ref: null, from: DEFAULT_SOURCE, ui: "ui", check: false };
  for (let i = 0; i < argv.length; i++) {
    const v = argv[i];
    if (v === "--from") a.from = argv[++i];
    else if (v === "--ui") a.ui = argv[++i];
    else if (v === "--check") a.check = true;
    else if (!v.startsWith("-") && !a.ref && /^[\w./-]+$/.test(v)) a.ref = v;
    else throw new Error(`unknown argument: ${v} (expected a commit or a branch like release/v0.1.0, --from <git source>, --ui <dir>, --check)`);
  }
  if (!a.check && !a.ref) throw new Error("say which commit or branch to copy, e.g. release/v0.1.0");
  return a;
}

/** The differences between a folder and its lock, in words (empty = same). */
export function compare(dir, lock) {
  const now = existsSync(dir) ? hashFolder(dir) : {};
  const out = [];
  for (const [p, h] of Object.entries(lock.files)) if (!(p in now)) out.push(`missing: ${p}`); else if (now[p] !== h) out.push(`changed: ${p}`);
  for (const p of Object.keys(now)) if (!(p in lock.files)) out.push(`extra: ${p}`);
  return out;
}

/** Fetches `ref` (a commit or a branch) from `from` and writes `<ui>/src/hana-ui/` + `<ui>/hana-ui.lock`. Returns the lock. */
export function sync({ ref, from, ui }) {
  const uiDir = resolve(ui);
  if (!existsSync(join(uiDir, "src"))) throw new Error(`${uiDir}/src not found: run from the app's root or pass --ui`);
  const tmp = mkdtempSync(join(tmpdir(), "hana-ui-"));
  try {
    const run = (...a) => execFileSync("git", ["-C", tmp, "-c", "advice.detachedHead=false", ...a], { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
    execFileSync("git", ["clone", "--quiet", "--no-checkout", from, tmp], { stdio: ["ignore", "inherit", "inherit"] });
    const isCommit = /^[0-9a-f]{7,40}$/.test(ref);
    run("checkout", "--quiet", isCommit ? ref : `origin/${ref}`);
    const commit = run("rev-parse", "HEAD").trim();
    const version = JSON.parse(readFileSync(join(tmp, "package.json"), "utf8")).version;
    const target = join(uiDir, "src", "hana-ui");
    rmSync(target, { recursive: true, force: true });
    cpSync(join(tmp, "src"), target, { recursive: true });
    const lock = { version, commit, files: hashFolder(target) };
    writeFileSync(join(uiDir, "hana-ui.lock"), JSON.stringify(lock, null, 2) + "\n");
    return lock;
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

const isMain = process.argv[1] && resolve(process.argv[1]) === resolve(new URL(import.meta.url).pathname);
if (isMain) {
  try {
    const a = parseArgs(process.argv.slice(2));
    if (a.check) {
      const lock = JSON.parse(readFileSync(join(resolve(a.ui), "hana-ui.lock"), "utf8"));
      const p = compare(join(resolve(a.ui), "src", "hana-ui"), lock);
      if (p.length) { console.error(`ui/src/hana-ui differs from hana-ui ${lock.version} (${lock.commit.slice(0, 7)}):\n  ${p.join("\n  ")}`); process.exit(1); }
      console.log(`ui/src/hana-ui matches hana-ui ${lock.version} (${lock.commit.slice(0, 7)})`);
    } else {
      const lock = sync(a);
      console.log(`hana-ui ${lock.version} (${lock.commit.slice(0, 7)}): ${Object.keys(lock.files).length} files in ${a.ui}/src/hana-ui, lock written`);
    }
  } catch (e) {
    console.error(String(e instanceof Error ? e.message : e));
    process.exit(1);
  }
}
