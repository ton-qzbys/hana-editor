import { describe, expect, it } from "vitest";
import { contrast, DEFAULT_EDITOR_THEME, EDITOR_THEMES, themeById, themeStyle } from "./editorThemes";
import { DEFAULT_SETTINGS } from "./contract";

describe("editor themes", () => {
  it("has 12 dark and 3 light themes with unique ids; the default is Hana Dark", () => {
    expect(EDITOR_THEMES.filter((t) => t.dark)).toHaveLength(12);
    expect(EDITOR_THEMES.filter((t) => !t.dark)).toHaveLength(3);
    expect(new Set(EDITOR_THEMES.map((t) => t.id)).size).toBe(15);
    expect(DEFAULT_EDITOR_THEME).toBe("hana-dark");
    expect(DEFAULT_SETTINGS.editor_theme).toBe(DEFAULT_EDITOR_THEME);
    expect(EDITOR_THEMES[0].id).toBe("hana-dark");
  });

  it("colours only the code area: Hana themes follow the tokens, others set the same variables", () => {
    expect(themeStyle("hana-dark")).toBe("");
    expect(themeStyle("hana-light")).toBe("");
    const keys = (id: string) => Object.keys(themeById(id).vars).sort().join();
    for (const t of EDITOR_THEMES.filter((x) => Object.keys(x.vars).length)) {
      expect(keys(t.id), t.id).toBe(keys("one-dark"));
      for (const k of Object.keys(t.vars)) expect(k, t.id).toMatch(/^--c-(bg|text|text-faint|accent|code-|syn-)/);
    }
    expect(themeById("nope").id).toBe("hana-dark");
  });

  it("keeps code readable: text 4.5:1 and every syntax colour 3:1 on the background", () => {
    for (const t of EDITOR_THEMES.filter((x) => Object.keys(x.vars).length)) {
      const v = t.vars;
      expect(contrast(v["--c-text"], v["--c-bg"]), `${t.id} text`).toBeGreaterThan(4.5);
      for (const k of Object.keys(v).filter((x) => x.startsWith("--c-syn-"))) expect(contrast(v[k], v["--c-bg"]), `${t.id} ${k}`).toBeGreaterThan(3);
    }
  });
});
