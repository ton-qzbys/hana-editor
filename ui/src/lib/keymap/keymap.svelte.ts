import { comboLabel, isMac, matches } from "../../hana-ui/lib/keys";
import { COMMANDS, type CommandDef } from "./commands";
import { app } from "../state.svelte";

export type Preset = "vscode" | "intellij";
export const DOUBLE_SHIFT = "DoubleShift";
const DOUBLE_SHIFT_MS = 400;

/** The preset a keymap setting stands for ("custom" from an older file counts as VS Code: the own keys sit on top of it). */
export const presetOf = (keymap: string): Preset => (keymap === "intellij" ? "intellij" : "vscode");
export const presetKey = (def: CommandDef, preset: Preset): string => def[preset];

/** "Mod+Shift+P" written for the person ("Ctrl Shift P" / "⌘⇧P"); the double Shift of IntelliJ has its own words. */
export function label(combo: string): string {
  if (!combo) return "";
  if (combo === DOUBLE_SHIFT) return isMac() ? "⇧⇧" : "Shift Shift";
  return comboLabel(combo);
}

/** The combo of a key press as the keymap writes it, or null while only a modifier is down or the key could not be bound alone.
 *  Ctrl is Mod on Windows; on a Mac ⌘ is Mod and Ctrl stays Ctrl. A Thai layout is read by the physical key. */
export function comboFromEvent(e: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">, mac = isMac()): string | null {
  if (["Control", "Shift", "Alt", "Meta", "AltGraph", "Dead", "Process"].includes(e.key)) return null;
  let key = e.key;
  if (key.length === 1 && key.charCodeAt(0) > 127 && /^Key[A-Z]$/.test(e.code)) key = e.code.slice(3);
  else if (key.length === 1 && key.charCodeAt(0) > 127 && /^Digit[0-9]$/.test(e.code)) key = e.code.slice(5);
  else if (key === " ") key = "Space";
  else if (key.length === 1) key = key.toUpperCase();
  const mod = mac ? e.metaKey : e.ctrlKey;
  const ctrl = mac && e.ctrlKey;
  const parts = [mod && "Mod", ctrl && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean) as string[];
  const bare = /^F([1-9]|1[0-2])$/.test(key);
  if (!parts.length && !bare) return null;
  return [...parts, key === "Space" ? " " : key].join("+");
}

type Handler = () => void;

/** The app's shortcuts: which key does what. The preset (VS Code or IntelliJ) gives every command its key, the person's own keys
 *  (`settings.keys`) go on top. Features register their handler with `on(id, fn)`; a key whose command has no handler yet does nothing
 *  and leaves the key to the editor. */
class Keymap {
  private handlers = new Map<string, Handler>();
  private lastShift = 0;

  /** Register the handler of a command; the returned function removes it. */
  on(id: string, fn: Handler): () => void {
    this.handlers.set(id, fn);
    return () => { if (this.handlers.get(id) === fn) this.handlers.delete(id); };
  }

  get preset(): Preset { return presetOf(app.settings.keymap); }

  /** The key a command has now: the person's own key (an empty text means "no key") or the preset's. */
  keyOf(id: string): string {
    const own = app.settings.keys[id];
    if (own !== undefined) return own;
    const def = COMMANDS.find((x) => x.id === id);
    return def ? presetKey(def, this.preset) : "";
  }

  isOwn(id: string): boolean { return app.settings.keys[id] !== undefined; }
  ownCount(): number { return Object.keys(app.settings.keys).length; }

  /** Combos that two or more commands use: combo → command ids. */
  conflicts(): Map<string, string[]> {
    const by = new Map<string, string[]>();
    for (const d of COMMANDS) { const k = this.keyOf(d.id); if (k) by.set(k, [...(by.get(k) ?? []), d.id]); }
    for (const [k, ids] of [...by]) if (ids.length < 2) by.delete(k);
    return by;
  }

  /** Commands that use this combo now, other than `except`. */
  usedBy(combo: string, except?: string): string[] {
    return COMMANDS.filter((d) => d.id !== except && this.keyOf(d.id) === combo).map((d) => d.id);
  }

  async setKey(id: string, combo: string) { await app.saveSettings({ keys: { ...app.settings.keys, [id]: combo } }); }
  async resetKey(id: string) { const { [id]: _gone, ...rest } = app.settings.keys; await app.saveSettings({ keys: rest }); }
  async resetAll() { await app.saveSettings({ keys: {} }); }
  async setPreset(p: Preset, keepOwn = false) { await app.saveSettings({ keymap: p, ...(keepOwn ? {} : { keys: {} }) }); }

  /** A key press: the command whose key it is and that has a handler runs. Keys the editor already used (defaultPrevented) are left to it. */
  keydown(e: KeyboardEvent): boolean {
    if (e.key === "Shift" && !e.repeat) return false; // the double Shift is read on key up
    if (e.defaultPrevented) return false;
    for (const d of COMMANDS) {
      const combo = this.keyOf(d.id);
      if (!combo || combo === DOUBLE_SHIFT) continue;
      const fn = this.handlers.get(d.id);
      if (fn && matches(e, combo)) { e.preventDefault(); fn(); return true; }
    }
    this.lastShift = 0;
    return false;
  }

  /** Shift pressed and let go twice in a row, with nothing typed between (IntelliJ's search everywhere). */
  keyup(e: KeyboardEvent) {
    if (e.key !== "Shift" || e.ctrlKey || e.altKey || e.metaKey) return;
    const now = Date.now();
    if (this.lastShift && now - this.lastShift < DOUBLE_SHIFT_MS) {
      this.lastShift = 0;
      for (const d of COMMANDS) if (this.keyOf(d.id) === DOUBLE_SHIFT) this.handlers.get(d.id)?.();
    } else this.lastShift = now;
  }
}
export const keymap = new Keymap();
