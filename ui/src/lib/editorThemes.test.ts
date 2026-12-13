import { beforeAll, describe, expect, it } from "vitest";
import { contrast, DEFAULT_EDITOR_THEME, loadThemes, themeById, themeStyle, workbenchStyle } from "./editorThemes";
import { EDITOR_THEMES } from "./editorThemeData";
import { DEFAULT_SETTINGS } from "./contract";
import { THEME_LIST } from "./themes/list";
import { codeStyle } from "./editorLook";

beforeAll(async () => { await loadThemes(); });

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

  it("the settings tiles read the same palettes (same ids, order and colours)", () => {
    expect(THEME_LIST.map((t) => t.id)).toEqual(EDITOR_THEMES.map((t) => t.id));
    for (const t of EDITOR_THEMES.filter((x) => x.vars["--c-bg"])) expect(THEME_LIST.find((x) => x.id === t.id)!.preview.bg).toBe(t.vars["--c-bg"]);
  });

  it("the code area style carries the theme, the font size and the font family", () => {
    const s = { ...DEFAULT_SETTINGS, editor_theme: "nord", font_size: 16, font_family: "Fira Code" };
    expect(codeStyle(s)).toContain("--c-bg:#2e3440");
    expect(codeStyle(s)).toContain("--editor-font-size:16px");
    expect(codeStyle(s)).toContain("--editor-font-family:Fira Code, var(--font-term)");
    expect(codeStyle({ ...DEFAULT_SETTINGS })).not.toContain("--editor-font-family");
    expect(codeStyle({ ...s, font_family: "x;}<" })).not.toMatch(/[<>}]/);
  });
});

describe("the workbench of a theme", () => {
  const named = EDITOR_THEMES.filter((x) => Object.keys(x.bench).length);
  it("every named theme sets the whole workbench; Hana Dark and Hana Light follow the app", () => {
    expect(named.length).toBe(13);
    for (const t of EDITOR_THEMES) if (!named.includes(t)) expect(t.bench).toEqual({});
    for (const t of named) for (const k of ["--wb-rail", "--wb-sidebar", "--wb-tabbar", "--wb-tab-active", "--wb-editor", "--wb-panel", "--wb-status", "--wb-border", "--wb-accent", "--wb-hover", "--wb-selected", "--wb-line", "--wb-selection", "--wb-scroll"]) expect(t.bench[k], `${t.id} ${k}`).toMatch(/^#[0-9a-f]{6}$/);
  });
  it("text stays readable on every surface of the workbench", () => {
    for (const t of named) {
      const b = t.bench;
      for (const surface of ["--wb-sidebar", "--wb-rail", "--wb-status", "--wb-tabbar", "--wb-panel"]) {
        expect(contrast(b["--wb-fg"], b[surface]), `${t.id} text on ${surface}`).toBeGreaterThan(4.5);
        expect(contrast(b["--wb-fg-muted"], b[surface]), `${t.id} muted on ${surface}`).toBeGreaterThan(3);
      }
      expect(contrast(b["--wb-selected-fg"], b["--wb-selected"]), `${t.id} selected row`).toBeGreaterThan(4.5);
      expect(contrast(b["--wb-err"], b["--wb-sidebar"]), `${t.id} error colour`).toBeGreaterThan(3);
    }
  });
  it("workbenchStyle carries the colour scheme of the theme", () => {
    expect(workbenchStyle("one-dark")).toContain("color-scheme:dark");
    expect(workbenchStyle("github-light")).toContain("color-scheme:light");
    expect(workbenchStyle("hana-dark")).toBe("");
  });
});
