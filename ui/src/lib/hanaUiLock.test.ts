// Copy into the app as ui/src/lib/hanaUiLock.test.ts. The shared UI under ui/src/hana-ui/ is an exact copy of one hana-ui
// commit: a change made here would be lost at the next sync and would drift from the other apps. Change hana-ui, merge, then
// run `node scripts/hana-ui-sync.mjs <commit>` in the app.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { lockProblems, type HanaUiLock } from "../hana-ui/checks/lock";

const ui = new URL("../../", import.meta.url); // ui/
const lock = JSON.parse(readFileSync(new URL("hana-ui.lock", ui), "utf8")) as HanaUiLock;

describe("hana-ui is used as synced", () => {
  it("names a version and a full commit", () => {
    expect(lock.version).toMatch(/^\d+\.\d+\.\d+$/);
    expect(lock.commit).toMatch(/^[0-9a-f]{40}$/);
  });
  it("every file under src/hana-ui matches the lock", () => {
    expect(lockProblems(fileURLToPath(new URL("src/hana-ui/", ui)), lock)).toEqual([]);
  });
});
