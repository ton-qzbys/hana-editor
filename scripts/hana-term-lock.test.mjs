// Copy into the app as scripts/hana-term-lock.test.mjs (`node --test scripts/*.test.mjs` runs it). crates/hana-term is an exact
// copy of one hana-ui commit: change it in hana-ui first, merge, then `node scripts/hana-ui-sync.mjs <commit> --term crates`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { readFileSync } from "node:fs";
import { compareTerm } from "./hana-ui-sync.mjs";

const crates = fileURLToPath(new URL("../crates", import.meta.url));

test("crates/hana-term names a full commit", () => {
  const lock = JSON.parse(readFileSync(`${crates}/hana-term.lock`, "utf8"));
  assert.match(lock.commit, /^[0-9a-f]{40}$/);
  assert.match(lock.version, /^\d+\.\d+\.\d+$/);
});

test("every file of crates/hana-term matches the lock", () => {
  assert.deepEqual(compareTerm(crates), []);
});
