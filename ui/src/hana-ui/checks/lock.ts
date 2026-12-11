/** The vendored copy of hana-ui inside an app (`ui/src/hana-ui/`) must match `ui/hana-ui.lock` byte for byte: shared parts are
 *  changed in hana-ui first, then synced (`node scripts/hana-ui-sync.mjs <commit>`). Node only. */
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

export interface HanaUiLock {
  /** hana-ui's package.json version at that commit, e.g. "0.1.0" (for people; the commit is what is pinned). */
  version: string;
  /** The full commit the copy was taken from. */
  commit: string;
  /** sha256 (hex) of every file, by path relative to the vendored folder, "/" separated. */
  files: Record<string, string>;
}

export function sha256(bytes: Buffer | string): string {
  return createHash("sha256").update(bytes).digest("hex");
}

export function listFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? listFiles(p) : [p];
  });
}

/** The hashes of a folder as they are now. Line endings are made "\n" first, so a Windows checkout (autocrlf) passes. */
export function hashFolder(dir: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const p of listFiles(dir).sort()) {
    const rel = relative(dir, p).split("\\").join("/");
    out[rel] = sha256(readFileSync(p).toString("latin1").replace(/\r\n/g, "\n"));
  }
  return out;
}

/** Every difference between the folder and the lock, in words: changed, missing or extra files. Empty = they match. */
export function lockProblems(dir: string, lock: HanaUiLock): string[] {
  const now = hashFolder(dir);
  const out: string[] = [];
  for (const [p, h] of Object.entries(lock.files)) {
    if (!(p in now)) out.push(`missing: ${p}`);
    else if (now[p] !== h) out.push(`changed: ${p} (edit it in hana-ui, merge, then sync that commit)`);
  }
  for (const p of Object.keys(now)) if (!(p in lock.files)) out.push(`extra: ${p} (hana-ui files only in this folder)`);
  return out;
}
