import { fileURLToPath } from "node:url";
// `node --test scripts/` : change log, version and feed-merge rules shared by release.ps1 (Windows) and release.sh (Mac).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { checkVersion, compareVersions, mergeFeed, readNotes } from "./release-lib.mjs";

const HOST = "https://site.example";
const WIN = "windows-x86_64";
const MAC = "darwin-aarch64";
const build = (version, platform, notes = [`Notes of ${version}`]) => ({
  host: HOST, version, platform, notes, builtAt: "2026-12-08T01:00:00+07:00", pubDate: "2026-12-07T18:00:00Z", commit: `c${version}`,
  installer: { file: `editor/files/${version}/${platform === WIN ? `HanaEditor-${version}-setup.exe` : `HanaEditor-${version}-aarch64.dmg`}`, size: 100 },
  updater: { file: `editor/files/${version}/${platform === WIN ? `HanaEditor-${version}-setup.exe` : `HanaEditor-${version}-aarch64.app.tar.gz`}`, signature: `sig-${platform}-${version}` },
});
// one release run: the script reads latest.json, its own latest-<platform>.json and builds.json, then uploads what changed
function publish(site, opts) {
  const r = mergeFeed({ latest: site.latest, own: site[opts.platform] ?? null, builds: site.builds }, opts);
  return { ...site, builds: r.builds, latest: r.latest ?? site.latest, [opts.platform]: r.own, prune: r.prune };
}

test("versions compare as numbers", () => {
  assert.equal(compareVersions("0.1.10", "0.1.9"), 1);
  assert.equal(compareVersions("0.2.0", "0.10.0"), -1);
  assert.equal(compareVersions("v1.0.0", "1.0.0"), 0);
});

test("change log: needs the approved line (a dry run only warns), bullets, no PR numbers", () => {
  assert.deepEqual(readNotes("- One\n- Two\napproved: 2026-12-03\n"), { notes: ["One", "Two"], approved: true });
  assert.deepEqual(readNotes("- One\r\n  - Two\r\napproved: 2026-12-03\r\n").notes, ["One", "Two"], "CRLF from a Windows checkout");
  assert.match(readNotes("- One\n").error, /approved/);
  assert.deepEqual(readNotes("- One\n", { dryRun: true }), { notes: ["One"], approved: false });
  assert.match(readNotes("approved: 2026-12-03\n").error, /bullet/);
  assert.match(readNotes("- Fix the thing (#12)\napproved: 2026-12-03\n").error, /PR number/);
  assert.match(readNotes("- One\napproved: soon\n").error, /approved/);
});

test("version check: new versions go up, the other platform may catch up, nothing is published twice", () => {
  const feed = { builds: [{ version: "0.1.8", platforms: { [WIN]: {} } }, { version: "0.1.7", platforms: { [WIN]: {} } }] };
  assert.equal(checkVersion(null, "0.1.0", MAC), null, "first build ever");
  assert.equal(checkVersion(feed, "0.1.9", WIN), null);
  assert.equal(checkVersion(feed, "0.1.8", MAC), null, "Mac catches up with the version Windows published");
  assert.match(checkVersion(feed, "0.1.8", WIN), /already published/);
  assert.match(checkVersion(feed, "0.1.7", WIN), /already published/);
  assert.match(checkVersion(feed, "0.1.6", WIN), /not newer/);
  assert.match(checkVersion(feed, "0.1.6", MAC), /older than the published 0\.1\.8/);
  assert.match(checkVersion(feed, "1.0", WIN), /look like/);
  const macAhead = { builds: [{ version: "0.1.9", platforms: { [MAC]: {} } }, ...feed.builds] };
  assert.equal(checkVersion(macAhead, "0.1.9", WIN), null, "Windows catches up with a version Mac published first");
  assert.match(checkVersion(macAhead, "0.1.9", MAC), /already published/);
});

test("Windows then Mac of the same version: both stay in builds.json and latest.json, each has its own file", () => {
  let site = { latest: null, builds: null };
  site = publish(site, build("0.1.9", WIN, ["Windows notes"]));
  site = publish(site, build("0.1.9", MAC, ["Mac notes"]));
  assert.equal(site.builds.builds.length, 1);
  assert.deepEqual(Object.keys(site.builds.builds[0].platforms).sort(), [MAC, WIN]);
  assert.deepEqual(site.builds.builds[0].notes, ["Windows notes"], "the second platform keeps the first one's notes");
  assert.equal(site.builds.builds[0].commit, "c0.1.9");
  assert.deepEqual(Object.keys(site.latest.platforms).sort(), [MAC, WIN]);
  assert.equal(site.latest.platforms[WIN].signature, "sig-windows-x86_64-0.1.9");
  assert.equal(site.latest.platforms[MAC].url, `${HOST}/editor/files/0.1.9/HanaEditor-0.1.9-aarch64.app.tar.gz`);
  assert.deepEqual(Object.keys(site[WIN].platforms), [WIN]);
  assert.deepEqual(Object.keys(site[MAC].platforms), [MAC]);
  assert.equal(site[MAC].notes, "Windows notes");
});

test("a Mac build ahead of Windows never hides the Windows build or update", () => {
  let site = { latest: null, builds: null };
  site = publish(site, build("0.1.8", WIN));
  site = publish(site, build("0.1.9", MAC));
  // the download page still has the Windows file of 0.1.8
  assert.deepEqual(site.builds.builds.map((b) => [b.version, Object.keys(b.platforms)]), [["0.1.9", [MAC]], ["0.1.8", [WIN]]]);
  // older Windows installs read only latest.json: it still offers them 0.1.8 for Windows, not a 0.1.9 without a Windows entry
  assert.equal(site.latest.version, "0.1.8");
  assert.deepEqual(Object.keys(site.latest.platforms), [WIN]);
  // the Mac app reads its own file
  assert.equal(site[MAC].version, "0.1.9");
  // Windows catches up: latest.json moves on
  site = publish(site, build("0.1.9", WIN));
  assert.equal(site.latest.version, "0.1.9");
  assert.ok(site.latest.platforms[WIN]);
  assert.deepEqual(Object.keys(site.builds.builds[0].platforms).sort(), [MAC, WIN]);
});

test("a Windows build ahead of Mac replaces latest.json (Mac apps read their own file)", () => {
  let site = { latest: null, builds: null };
  site = publish(site, build("0.1.9", WIN));
  site = publish(site, build("0.1.9", MAC));
  site = publish(site, build("0.2.0", WIN));
  assert.equal(site.latest.version, "0.2.0");
  assert.deepEqual(Object.keys(site.latest.platforms), [WIN]);
  assert.equal(site[MAC].version, "0.1.9", "the Mac feed is untouched");
});

test("today's feed (Windows only, written by the old release.ps1) takes a first Mac build", () => {
  const old = {
    latest: { version: "0.1.8", notes: "x", pub_date: "2026-12-03T00:00:00Z", platforms: { [WIN]: { signature: "s", url: `${HOST}/editor/files/0.1.8/HanaEditor-0.1.8-setup.exe` } } },
    builds: { channel: "editor", builds: [{ version: "0.1.8", builtAt: "2026-12-03T00:00:00+07:00", commit: "abc", notes: ["Old notes"], platforms: { [WIN]: { file: "editor/files/0.1.8/HanaEditor-0.1.8-setup.exe", size: 5 } } }] },
  };
  const site = publish(old, build("0.1.8", MAC));
  assert.deepEqual(Object.keys(site.latest.platforms).sort(), [MAC, WIN]);
  assert.equal(site.latest.platforms[WIN].signature, "s", "the Windows entry is kept as it was");
  assert.deepEqual(site.builds.builds[0].notes, ["Old notes"]);
  assert.equal(site.builds.builds[0].commit, "abc");
});

test("five versions are kept; older ones are pruned whatever platforms they had", () => {
  let site = { latest: null, builds: null };
  for (const v of ["0.1.1", "0.1.2", "0.1.3", "0.1.4", "0.1.5"]) site = publish(site, build(v, WIN));
  site = publish(site, build("0.1.5", MAC));
  assert.deepEqual(site.prune, []);
  site = publish(site, build("0.1.6", MAC));
  assert.deepEqual(site.prune, ["0.1.1"]);
  assert.deepEqual(site.builds.builds.map((b) => b.version), ["0.1.6", "0.1.5", "0.1.4", "0.1.3", "0.1.2"]);
});

test("the command line used by both scripts", () => {
  const lib = fileURLToPath(new URL("./release-lib.mjs", import.meta.url));
  const dir = mkdtempSync(join(tmpdir(), "editor-release-"));
  const run = (...a) => execFileSync(process.execPath, [lib, ...a], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  writeFileSync(join(dir, "NEXT.md"), "<!-- comment -->\n- One\napproved: 2026-12-03\n");
  assert.deepEqual(JSON.parse(run("notes", join(dir, "NEXT.md"))), ["One"]);
  writeFileSync(join(dir, "NOPE.md"), "- One\n");
  assert.throws(() => run("notes", join(dir, "NOPE.md")), /approved/);
  assert.deepEqual(JSON.parse(run("notes", join(dir, "NOPE.md"), "--dry-run")), ["One"]);
  // missing remote files arrive as empty files
  for (const f of ["latest.json", "latest-own.json", "builds.json"]) writeFileSync(join(dir, f), "");
  run("check", join(dir, "builds.json"), "0.1.9", MAC);
  writeFileSync(join(dir, "opts.json"), JSON.stringify({ dir, ...build("0.1.9", MAC) }));
  assert.deepEqual(JSON.parse(run("merge", join(dir, "opts.json"))), []);
  const builds = JSON.parse(readFileSync(join(dir, "builds.json.new"), "utf8"));
  assert.equal(builds.channel, "editor");
  assert.ok(builds.builds[0].platforms[MAC]);
  assert.ok(existsSync(join(dir, "latest.json.new")));
  assert.equal(JSON.parse(readFileSync(join(dir, "latest-own.json.new"), "utf8")).version, "0.1.9");
  writeFileSync(join(dir, "builds.json"), readFileSync(join(dir, "builds.json.new")));
  assert.throws(() => run("check", join(dir, "builds.json"), "0.1.9", MAC), /already published/);
  // a Windows PowerShell 5 file with a byte order mark still reads
  writeFileSync(join(dir, "bom.json"), "﻿" + JSON.stringify({ builds: [] }));
  run("check", join(dir, "bom.json"), "0.1.0", WIN);
  const v = JSON.parse(run("versions"));
  assert.equal(v.cargo, v.tauri);
  assert.equal(v.tauri, v.ui);
});

test("npm helper pins are SRI strings: the script compares with the sha512- prefix", async () => {
  const { createHash } = await import("node:crypto");
  const body = Buffer.from("hello");
  const pinned = "sha512-" + createHash("sha512").update(body).digest("base64"); // what the manifest holds (npm integrity)
  const bare = createHash("sha512").update(body).digest("base64"); // what the script computed before the fix
  assert.notEqual(bare, pinned);
  const ps1 = readFileSync(join(import.meta.dirname, "release.ps1"), "utf8");
  assert.match(ps1, /\$got = 'sha512-' \+ \[Convert\]::ToBase64String\(\$sha\.ComputeHash\(\$fs\)\)/);
  // every pinned npm integrity in the Rust lock is in that same prefixed form
  const lock = readFileSync(join(import.meta.dirname, "..", "crates/editor-core/src/lsp/web_lock.rs"), "utf8");
  const all = [...lock.matchAll(/integrity: "([^"]+)"/g)].map((m) => m[1]);
  assert.ok(all.length > 0 && all.every((i) => i.startsWith("sha512-")));
});
