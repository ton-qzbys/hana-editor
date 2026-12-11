import { describe as suite, expect, it } from "vitest";
import { chipShown, describe, updates } from "./update.svelte";
import { createMockApi } from "./mock";

suite("updates", () => {
  it("an offer needs a version; anything else is the newest", () => {
    expect(describe({ available: true, version: "0.1.1", notes: "x" })).toEqual({ kind: "offer", version: "0.1.1", notes: "x" });
    expect(describe({ available: true, version: null, notes: null })).toEqual({ kind: "latest" });
    expect(describe({ available: false, version: null, notes: null })).toEqual({ kind: "latest" });
  });
  it("the chip shows only when there is something to do or know", () => {
    expect(chipShown({ kind: "offer", version: "1", notes: null })).toBe(true);
    expect(chipShown({ kind: "failed", version: "1" })).toBe(true);
    expect(chipShown({ kind: "installing", percent: null })).toBe(true);
    for (const kind of ["idle", "checking", "latest"] as const) expect(chipShown({ kind })).toBe(false);
    expect(chipShown({ kind: "error", detail: "offline" })).toBe(false);
  });
  it("a quiet start check that fails leaves no chip", async () => {
    const api = createMockApi();
    api.checkUpdate = async () => { throw new Error("offline"); };
    await updates.start(api);
    expect(updates.state.kind).toBe("idle");
    await updates.check();
    expect(updates.state).toEqual({ kind: "error", detail: "Error: offline" });
  });
});
