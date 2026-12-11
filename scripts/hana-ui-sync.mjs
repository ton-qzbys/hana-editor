#!/usr/bin/env node
// Copies one hana-ui commit into an app: ui/src/hana-ui/ (an exact copy of hana-ui's src/) + ui/hana-ui.lock (version from
// hana-ui's package.json, full commit, sha256 of every file). The app's lock vitest then fails if anyone edits a shared file
// inside the app. No git tags: an app pins a commit (the owner's choice, 2026-12-09).
//
//   node scripts/hana-ui-sync.mjs release/v0.1.0             # the newest commit of that branch, from GitHub
//   node scripts/hana-ui-sync.mjs 05ac9bc                    # one commit (7-40 hex), from GitHub
//   node scripts/hana-ui-sync.mjs 05ac9bc --from ../hana-ui  # from a local clone
//   node scripts/hana-ui-sync.mjs --check                    # only compare the folder with the lock
//   node scripts/hana-ui-sync.mjs 05ac9bc --term crates      # also copy crates/hana-term into ./crates/hana-term + crates/hana-term.lock
//                                                            # (the shared terminal engine; --check --term crates compares it)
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
  const a = { ref: null, from: DEFAULT_SOURCE, ui: "ui", check: false, term: null };
  for (let i = 0; i < argv.length; i++) {
    const v = argv[i];
    if (v === "--from") a.from = argv[++i];
    else if (v === "--ui") a.ui = argv[++i];
    else if (v === "--term") a.term = argv[++i];
    else if (v === "--check") a.check = true;
    else if (!v.startsWith("-") && !a.ref && /^[\w./-]+$/.test(v)) a.ref = v;
    else throw new Error(`unknown argument: ${v} (expected a commit or a branch like release/v0.1.0, --from <git source>, --ui <dir>, --term <crates dir>, --check)`);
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
export function sync({ ref, from, ui, term = null }) {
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
    if (term) lock.term = syncTerm(tmp, commit, resolve(term));
    return lock;
  } finally {
    rmSync(tmp, { recursive: true, force: true });
  }
}

/** Copies `crates/hana-term` of the checked-out clone `tmp` into `<crates>/hana-term` and writes `<crates>/hana-term.lock`
 *  (version from its Cargo.toml, the commit, sha256 of every file). A Rust test or node test in the app fails on any edit. */
function syncTerm(tmp, commit, crates) {
  const from = join(tmp, "crates", "hana-term");
  if (!existsSync(from)) throw new Error("this hana-ui commit has no crates/hana-term");
  const target = join(crates, "hana-term");
  rmSync(target, { recursive: true, force: true });
  cpSync(from, target, { recursive: true });
  const version = /^version\s*=\s*"([^"]+)"/m.exec(readFileSync(join(target, "Cargo.toml"), "utf8"))?.[1] ?? "0.0.0";
  const lock = { version, commit, files: hashFolder(target) };
  writeFileSync(join(crates, "hana-term.lock"), JSON.stringify(lock, null, 2) + "\n");
  return lock;
}

/** Problems between `<crates>/hana-term` and `<crates>/hana-term.lock` (empty = same). */
export function compareTerm(crates) {
  const lock = JSON.parse(readFileSync(join(crates, "hana-term.lock"), "utf8"));
  return compare(join(crates, "hana-term"), lock);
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
      if (a.term) {
        const tp = compareTerm(resolve(a.term));
        if (tp.length) { console.error(`${a.term}/hana-term differs from its lock:\n  ${tp.join("\n  ")}`); process.exit(1); }
        console.log(`${a.term}/hana-term matches its lock`);
      }
    } else {
      const lock = sync(a);
      console.log(`hana-ui ${lock.version} (${lock.commit.slice(0, 7)}): ${Object.keys(lock.files).length} files in ${a.ui}/src/hana-ui, lock written`);
      if (lock.term) console.log(`hana-term ${lock.term.version}: ${Object.keys(lock.term.files).length} files in ${a.term}/hana-term, lock written`);
    }
  } catch (e) {
    console.error(String(e instanceof Error ? e.message : e));
    process.exit(1);
  }
}
