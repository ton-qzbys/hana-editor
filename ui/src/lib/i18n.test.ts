import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { TH } from "../i18n/th";
import { EN } from "../i18n/en";
import { TOOLS_TH } from "../i18n/parts/tools.th";
import { TOOLS_EN } from "../i18n/parts/tools.en";
import { DEBUG_TH } from "../i18n/parts/debug.th";
import { DEBUG_EN } from "../i18n/parts/debug.en";

const names = (s: string) => [...new Set([...s.matchAll(/\{(\w+)(?:#[^}]*)?\}/g)].map((m) => m[1]))].sort();

describe("lazy catalogs (loaded with their screen)", () => {
  it("have the same keys and {names} in Thai and English, and no key of the main catalog", async () => {
    const { GIT_TH } = await import("../i18n/parts/git.th");
    const { GIT_EN } = await import("../i18n/parts/git.en");
    expect(Object.keys(GIT_EN).sort()).toEqual(Object.keys(GIT_TH).sort());
    for (const k of Object.keys(GIT_TH) as (keyof typeof GIT_TH)[]) {
      expect(names(GIT_EN[k]), k).toEqual(names(GIT_TH[k]));
      expect(Object.keys(TH), k).not.toContain(k);
    }
  });
});

describe("project tools catalogs (lazy, lane B6)", () => {
  it("have the same keys and {names}, none repeated in the main catalogs", () => {
    expect(Object.keys(TOOLS_EN).sort()).toEqual(Object.keys(TOOLS_TH).sort());
    for (const k of Object.keys(TOOLS_TH) as (keyof typeof TOOLS_TH)[]) {
      expect(names(TOOLS_EN[k]), k).toEqual(names(TOOLS_TH[k]));
      expect(Object.keys(TH), k).not.toContain(k);
    }
  });
});

describe("Debug catalogs (lazy, lane B5)", () => {
  it("have the same keys and {names}, none repeated in the main catalogs", () => {
    expect(Object.keys(DEBUG_EN).sort()).toEqual(Object.keys(DEBUG_TH).sort());
    for (const k of Object.keys(DEBUG_TH) as (keyof typeof DEBUG_TH)[]) {
      expect(names(DEBUG_EN[k]), k).toEqual(names(DEBUG_TH[k]));
      expect(Object.keys(TH), k).not.toContain(k);
    }
  });
});

describe("catalogs", () => {
  it("have the same keys", () => expect(Object.keys(EN).sort()).toEqual(Object.keys(TH).sort()));
  it("use the same {names} in every line", () => {
    for (const k of Object.keys(TH) as (keyof typeof TH)[]) expect(names(EN[k]), k).toEqual(names(TH[k]));
  });
  it("hold every word the core sends (words.rs) and every error kind", () => {
    const rs = readFileSync(new URL("../../../crates/editor-core/src/words.rs", import.meta.url), "utf8");
    for (const m of rs.matchAll(/\("(engine\.[A-Za-z.]+)", "([^"]*)"\)/g)) {
      // the Debug words are a lazy part (the first paint stays small)
      const lazy = m[1].startsWith("engine.debug.");
      expect(Object.keys(lazy ? DEBUG_TH : TH), m[1]).toContain(m[1]);
      expect(((lazy ? DEBUG_EN : EN) as Record<string, string>)[m[1]], m[1]).toBe(m[2]);
    }
    for (const kind of ["not_built", "not_found", "file", "settings", "language_helper", "java", "git", "harness", "bad_pattern", "cancelled", "internal"]) expect(Object.keys(TH)).toContain(`error.${kind}`);
  });
});
