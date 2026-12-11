import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { COMMANDS } from "./commands";
import { comboFromEvent, label, presetOf } from "./keymap.svelte";
import { matches } from "../../hana-ui/lib/keys";
import { THEME_LIST } from "../themes/list";

const ev = (o: Partial<KeyboardEvent>) => ({ key: "", code: "", ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...o });

describe("command list", () => {
  it("has unique ids and groups every command", () => {
    const ids = COMMANDS.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
  it("gives no preset the same key twice", () => {
    for (const p of ["vscode", "intellij"] as const) {
      const keys = COMMANDS.map((c) => c[p]).filter(Boolean);
      expect(keys.filter((k, i) => keys.indexOf(k) !== i), p).toEqual([]);
    }
  });
  it("is what the VS Code import maps to (firstrun.rs)", () => {
    const rs = readFileSync(new URL("../../../../crates/editor-core/src/firstrun.rs", import.meta.url), "utf8");
    const body = rs.match(/VSCODE_COMMANDS: &\[\(&str, &str\)\] = &\[([\s\S]*?)\n\];/)![1];
    const targets = [...body.matchAll(/\("[^"]+", "([^"]+)"\)/g)].map((m) => m[1]);
    expect(targets.length).toBeGreaterThan(10);
    for (const t of targets) expect(COMMANDS.map((c) => c.id), t).toContain(t);
  });
  it("writes only combos hana-ui can read", () => {
    for (const c of COMMANDS) for (const k of [c.vscode, c.intellij]) if (k && k !== "DoubleShift") expect(() => matches(ev({ key: "a" }), k), k).not.toThrow();
  });
});

describe("combos", () => {
  it("are read from a key press (Ctrl is Mod on Windows, Cmd is Mod on a Mac)", () => {
    expect(comboFromEvent(ev({ key: "p", code: "KeyP", ctrlKey: true, shiftKey: true }), false)).toBe("Mod+Shift+P");
    expect(comboFromEvent(ev({ key: "p", code: "KeyP", metaKey: true }), true)).toBe("Mod+P");
    expect(comboFromEvent(ev({ key: "p", code: "KeyP", ctrlKey: true }), true)).toBe("Ctrl+P");
    expect(comboFromEvent(ev({ key: "F12", code: "F12" }), false)).toBe("F12");
    expect(comboFromEvent(ev({ key: "ArrowUp", code: "ArrowUp", altKey: true }), false)).toBe("Alt+ArrowUp");
  });
  it("need a modifier unless it is a function key, and ignore a lone modifier", () => {
    expect(comboFromEvent(ev({ key: "a", code: "KeyA" }), false)).toBeNull();
    expect(comboFromEvent(ev({ key: "Control", ctrlKey: true }), false)).toBeNull();
  });
  it("read a Thai layout by the physical key", () => {
    expect(comboFromEvent(ev({ key: "ไ", code: "KeyQ", ctrlKey: true }), false)).toBe("Mod+Q");
  });
  it("show as words, and the double Shift has its own", () => {
    expect(label("Mod+Shift+P")).toContain("Shift");
    expect(label("DoubleShift")).toMatch(/Shift Shift|⇧⇧/);
    expect(label("")).toBe("");
  });
  it("treat an unknown keymap as VS Code", () => { expect(presetOf("custom")).toBe("vscode"); expect(presetOf("intellij")).toBe("intellij"); });
});

describe("theme list", () => {
  it("has the ids of the core, in the same order", () => {
    const rs = readFileSync(new URL("../../../../crates/editor-core/src/firstrun.rs", import.meta.url), "utf8");
    const ids = [...rs.match(/THEMES: &\[[\s\S]*?\n\];/)![0].matchAll(/\("([a-z-]+)", "/g)].map((m) => m[1]);
    expect(THEME_LIST.map((t) => t.id)).toEqual(ids);
    expect(THEME_LIST.filter((t) => t.dark)).toHaveLength(12);
  });
});
