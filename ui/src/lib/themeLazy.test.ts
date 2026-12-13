import { describe, expect, it } from "vitest";
import { loadThemes, needsThemes, themeStyle } from "./editorThemes";

// its own file: the palettes are loaded once per module, and this test needs them not loaded yet
describe("the lazy palettes", () => {
  it("a named theme reads as Hana Dark until the palettes are in, then as itself", async () => {
    expect(needsThemes("one-dark")).toBe(true);
    expect(themeStyle("one-dark")).toBe("");
    await loadThemes();
    expect(needsThemes("one-dark")).toBe(false);
    expect(themeStyle("one-dark")).toContain("--c-bg:#282c34");
    expect(needsThemes("hana-dark")).toBe(false);
  });
});

