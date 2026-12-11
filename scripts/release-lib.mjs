// Rules of scripts/release.ps1 (copied from Hana Lens; a Mac release.sh can share them later): the change log, which version
// may be published, and how one platform's build is merged into the feeds without dropping another platform's.
// Tests: `node --test scripts/`.
//
// Feeds on the site (all under editor/):
//   builds.json                  the download page: { channel: "editor", builds: [ { version, builtAt, commit, notes[], platforms: { <platform>: { file, size } } } ] }, newest first
//   latest-<platform>.json       the in-app updater of builds that know it (endpoint "latest-{{target}}-{{arch}}.json", tried first)
//   latest.json                  the in-app updater's second endpoint (kept for Windows, like Lens)
// A platform's own file only ever holds that platform, so a Mac build can never hide a Windows update or the other way round.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const KEEP = 5;
/** Platforms whose older installs read only latest.json: a build of another platform never takes their entry away. */
export const LEGACY = ["windows-x86_64"];
export const PLATFORMS = ["windows-x86_64", "darwin-aarch64"];

/** 0.1.10 > 0.1.9; plain x.y.z (Editor has no pre-release versions). */
export function compareVersions(a, b) {
  const p = (v) => String(v).trim().replace(/^v/, "").split(".").map((n) => parseInt(n, 10) || 0);
  const x = p(a), y = p(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const o = (x[i] ?? 0) - (y[i] ?? 0);
    if (o) return Math.sign(o);
  }
  return 0;
}

/**
 * The change log in release-notes/NEXT.md: bullet lines, plain sentences, and an "approved: YYYY-MM-DD" line added only
 * after the owner said OK. Returns { notes, approved } or { error }.
 */
export function readNotes(text, { dryRun = false } = {}) {
  const lines = String(text).split(/\r?\n/);
  const approved = lines.some((l) => /^approved:\s*\d{4}-\d{2}-\d{2}\s*$/.test(l));
  if (!approved && !dryRun) return { error: 'release-notes/NEXT.md has no "approved: YYYY-MM-DD" line: the owner has not approved this change log yet.' };
  const notes = lines.filter((l) => /^\s*-\s+\S/.test(l)).map((l) => l.replace(/^\s*-\s+/, "").trim());
  if (!notes.length) return { error: 'release-notes/NEXT.md has no bullet lines ("- ...").' };
  if (notes.some((n) => /\(#\d+\)\s*$/.test(n))) return { error: "A change log line ends with a PR number. Write plain sentences, not PR titles." };
  return { notes, approved };
}

/**
 * May this platform publish this version? null = yes, else the reason in words.
 * A version may be new (newer than every build), or one the other platform already published (this platform catches up).
 */
export function checkVersion(builds, version, platform) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) return `Version must look like 0.1.0, got '${version}'.`;
  if (!PLATFORMS.includes(platform)) return `Unknown platform '${platform}'.`;
  const list = builds?.builds ?? [];
  const same = list.find((b) => b.version === version);
  if (same?.platforms?.[platform]) return `Version ${version} is already published for ${platform}.`;
  const mine = list.filter((b) => b.platforms?.[platform]).sort((x, y) => compareVersions(y.version, x.version))[0];
  if (mine && compareVersions(version, mine.version) <= 0) return `Version ${version} is not newer than the published ${platform} build ${mine.version}.`;
  if (same) return null;
  const newest = [...list].sort((x, y) => compareVersions(y.version, x.version))[0];
  if (newest && compareVersions(version, newest.version) < 0) return `Version ${version} is older than the published ${newest.version}: build that version or a newer one.`;
  return null;
}

/**
 * Puts one platform of one build into the feeds. Writes nothing (see `main`).
 * cur:  { latest (latest.json or null), own (latest-<platform>.json or null), builds (builds.json or null) }
 * opts: { host, version, builtAt, pubDate, commit, notes[], platform, installer: {file, size}, updater: {file, signature} }
 *       (file = path under the site root, e.g. editor/files/0.1.9/HanaEditor-0.1.9-aarch64.dmg)
 * Returns { latest, own, builds, prune }; latest is null when latest.json stays as it is.
 */
export function mergeFeed(cur, opts) {
  const { version, platform } = opts;
  const entry = { signature: opts.updater.signature, url: `${opts.host.replace(/\/$/, "")}/${encodeURI(opts.updater.file)}` };
  const fresh = (notes) => ({ version, notes: notes.join("\n"), pub_date: opts.pubDate, platforms: { [platform]: entry } });

  // builds.json: every kept version with its platforms, newest first; a second platform joins the version's entry and keeps its notes.
  const list = (cur.builds?.builds ?? []).map((b) => ({ ...b, platforms: { ...b.platforms } }));
  let b = list.find((x) => x.version === version);
  if (!b) {
    b = { version, builtAt: opts.builtAt, commit: opts.commit, notes: opts.notes, platforms: {} };
    list.push(b);
  }
  b.platforms[platform] = { file: opts.installer.file, size: opts.installer.size };
  list.sort((x, y) => compareVersions(y.version, x.version));
  const notes = b.notes?.length ? b.notes : opts.notes;

  // latest-<platform>.json: this platform alone.
  const own = fresh(notes);

  // latest.json: same version = this platform is added beside the other one. A newer version replaces it, unless that
  // would take away the entry of a platform whose older installs read only this file (they would get an error, not an update).
  let latest = null;
  const l = cur.latest?.version ? cur.latest : null;
  const order = l ? compareVersions(version, l.version) : 1;
  if (order === 0) latest = { ...l, platforms: { ...l.platforms, [platform]: entry } };
  else if (order > 0) {
    const stranded = Object.keys(l?.platforms ?? {}).filter((p) => p !== platform && LEGACY.includes(p));
    if (!stranded.length) latest = fresh(notes);
  }

  return { latest, own, builds: { channel: "editor", builds: list.slice(0, KEEP) }, prune: list.slice(KEEP).map((x) => x.version) };
}

function readJson(file) {
  try {
    const t = readFileSync(file, "utf8").replace(/^﻿/, "").trim();
    return t ? JSON.parse(t) : null;
  } catch (e) {
    if (e.code === "ENOENT") return null;
    throw new Error(`${file} is not valid JSON: ${e.message}`);
  }
}
const write = (file, v) => writeFileSync(file, JSON.stringify(v, null, 2) + "\n", "utf8");

/**
 *   notes <NEXT.md> [--dry-run]       prints the notes as a JSON array (exit 1 with the reason)
 *   check <builds.json> <version> <platform>   exit 1 with the reason when this build may not be published
 *   merge <opts.json>                 reads latest.json, latest-own.json, builds.json from opts.dir, writes *.new next to them
 *                                     (latest.json.new only when it changes) and prints the versions to prune as a JSON array
 *   versions                          prints the version of Cargo.toml, src-tauri/tauri.conf.json and ui/package.json
 */
function main(argv) {
  const [cmd, ...a] = argv;
  const fail = (m) => { process.stderr.write(m + "\n"); process.exit(1); };
  if (cmd === "notes") {
    const r = readNotes(readFileSync(a[0], "utf8"), { dryRun: a.includes("--dry-run") });
    if (r.error) fail(r.error);
    if (!r.approved) process.stderr.write("note: the change log has no approved line yet (fine for a dry run, a real release needs it)\n");
    console.log(JSON.stringify(r.notes));
  } else if (cmd === "check") {
    const why = checkVersion(readJson(a[0]), a[1], a[2]);
    if (why) fail(why);
  } else if (cmd === "merge") {
    const opts = readJson(a[0]);
    const cur = { latest: readJson(join(opts.dir, "latest.json")), own: readJson(join(opts.dir, "latest-own.json")), builds: readJson(join(opts.dir, "builds.json")) };
    const r = mergeFeed(cur, opts);
    write(join(opts.dir, "builds.json.new"), r.builds);
    write(join(opts.dir, "latest-own.json.new"), r.own);
    if (r.latest) write(join(opts.dir, "latest.json.new"), r.latest);
    console.log(JSON.stringify(r.prune));
  } else if (cmd === "versions") {
    const root = new URL("..", import.meta.url);
    const cargo = /^\s*version\s*=\s*"([^"]+)"/m.exec(readFileSync(new URL("Cargo.toml", root), "utf8"))?.[1];
    const tauri = readJson(new URL("src-tauri/tauri.conf.json", root))?.version;
    const ui = readJson(new URL("ui/package.json", root))?.version;
    console.log(JSON.stringify({ cargo, tauri, ui }));
  } else fail(`unknown command '${cmd ?? ""}'`);
}

// run as a program (not when a test imports it); a file name check, because a Windows drive letter may differ in case from import.meta.url
if (/release-lib\.mjs$/.test(process.argv[1] ?? "")) main(process.argv.slice(2));
