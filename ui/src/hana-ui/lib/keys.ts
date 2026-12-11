/** Keyboard combos shared by every Hana app. A combo is written "Mod+K" ("Mod" = Ctrl on Windows, ⌘ on a Mac), "Ctrl+J"
 *  (the Control key on every system), "Alt+Shift+ArrowUp", "Mod++". Apps keep their own list of shortcuts (one place, so the
 *  shortcut list can never drift from what the keys do) and use `matches`, `comboLabel` and `withCombo` from here.
 *  A Thai keyboard layout still works: when the typed letter is not Latin, the physical key (`e.code`) is used. */
type KeyLike = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey"> & { code?: string };

/** A Mac keyboard: ⌘ for Mod and the Mac key names. `?os=mac` / `?os=windows` (the mock) wins over the real system. */
export const isMac = (): boolean => {
  if (typeof navigator === "undefined") return false;
  const q = typeof window !== "undefined" ? new URLSearchParams(window.location.search).get("os") : null;
  if (q === "mac") return true;
  if (q === "windows" || q === "linux") return false;
  return /Mac|iPhone|iPad/.test(navigator.platform);
};

/** An input method (Thai, Japanese …) is still building text. WKWebView sends the Enter that commits a composition AFTER
 *  compositionend with keyCode 229, so both are checked: that Enter must never act. */
export const composing = (e: Pick<KeyboardEvent, "isComposing" | "keyCode">): boolean => e.isComposing || e.keyCode === 229;

export interface Combo { mod: boolean; ctrl: boolean; alt: boolean; shift: boolean; key: string }
/** "Alt+Shift+ArrowUp" → parts. The last part is the key itself, so "Mod++" is Mod and "+". */
export function parseCombo(combo: string): Combo {
  const parts = combo.split("+");
  let key = parts.pop()!;
  if (key === "" && parts.at(-1) === "") { parts.pop(); key = "+"; }
  return { mod: parts.includes("Mod"), ctrl: parts.includes("Ctrl"), alt: parts.includes("Alt"), shift: parts.includes("Shift"), key };
}
/** Typed characters that need Shift on some keyboards: Shift is not checked for them. */
const SHIFTED = new Set(["+", "?", "_", "@"]);
const CODES: Record<string, { codes: string[]; shift?: boolean }> = {
  "[": { codes: ["BracketLeft"] }, "]": { codes: ["BracketRight"] }, ",": { codes: ["Comma"] }, ".": { codes: ["Period"] },
  "/": { codes: ["Slash"] }, "?": { codes: ["Slash"], shift: true }, "-": { codes: ["Minus", "NumpadSubtract"] },
  "_": { codes: ["Minus"], shift: true }, "=": { codes: ["Equal"] }, "+": { codes: ["Equal", "NumpadAdd"] },
  "@": { codes: ["Digit2"], shift: true }, "`": { codes: ["Backquote"] }, " ": { codes: ["Space"] },
  ")": { codes: ["Digit0"], shift: true },
};
function codesOf(key: string): { codes: string[]; shift?: boolean } | null {
  if (/^[a-z]$/i.test(key)) return { codes: [`Key${key.toUpperCase()}`] };
  if (/^[0-9]$/.test(key)) return { codes: [`Digit${key}`, `Numpad${key}`] };
  return CODES[key] ?? null;
}
const isLatinChar = (k: string) => k.length !== 1 || k.charCodeAt(0) < 128;

/** This key press is `combo` (a string or one parsed with `parseCombo`). */
export function matches(e: KeyLike, combo: string | Combo, mac = isMac()): boolean {
  const c = typeof combo === "string" ? parseCombo(combo) : combo;
  const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
  const noMod = !e.ctrlKey && !e.metaKey;
  if (c.ctrl) { if (!(e.ctrlKey && !e.metaKey)) return false; }
  else if (c.mod ? !mod : !noMod) return false;
  if (e.altKey !== c.alt) return false;
  if (!SHIFTED.has(c.key) && e.shiftKey !== c.shift) return false;
  // Ctrl Shift 0 types ")" on most layouts: the physical key decides
  if (c.shift && /^[0-9]$/.test(c.key) && e.code) return e.code === `Digit${c.key}` || e.code === `Numpad${c.key}`;
  if (isLatinChar(e.key)) return e.key.length === 1 ? e.key.toLowerCase() === c.key.toLowerCase() : e.key === c.key;
  // a letter of another alphabet came out (Thai layout): go by the physical key instead
  const f = e.code ? codesOf(c.key) : null;
  return !!f && f.codes.includes(e.code!) && (!f.shift || e.shiftKey);
}
/** Any of the combos. */
export const matchesAny = (e: KeyLike, combos: string[], mac = isMac()): boolean => combos.some((c) => matches(e, c, mac));

const WIN_NAMES: Record<string, string> = { BrowserBack: "Back", BrowserForward: "Forward", Mod: "Ctrl", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Escape: "Esc", "-": "−" };
const MAC_NAMES: Record<string, string> = { BrowserBack: "Back", BrowserForward: "Forward", Mod: "⌘", Ctrl: "⌃", Alt: "⌥", Shift: "⇧", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→", Escape: "Esc", "-": "−" };
/** One combo written for the platform: "Ctrl K" / "Alt Shift ↑" on Windows, "⌘K" / "⌥⇧↑" on macOS (Enter and Esc keep their words). */
export function comboLabel(combo: string, mac = isMac()): string {
  const c = parseCombo(combo);
  const names = mac ? MAC_NAMES : WIN_NAMES;
  const mods = [c.mod && "Mod", c.ctrl && "Ctrl", c.alt && "Alt", c.shift && "Shift"].filter(Boolean).map((m) => names[m as string] ?? (m as string));
  const key = names[c.key] ?? (c.key.length === 1 ? c.key.toUpperCase() : c.key);
  if (!mac) return [...mods, key].join(" ");
  const word = key.length > 1 && !/^[↑↓←→]$/.test(key);
  return mods.join("") + (word && mods.length ? " " : "") + key;
}
/** "Ctrl" on Windows, "⌘" on a Mac: what catalogs write as `{mod}`. */
export const modName = (mac = isMac()): string => (mac ? "⌘" : "Ctrl");
/** "Ctrl K" on Windows, "⌘K" on macOS. */
export const modLabel = (key: string, mac = isMac()): string => comboLabel(`Mod+${key}`, mac);
/** A tooltip that names its shortcut: "ค้นหา (Ctrl K)". `or` joins several combos (the app's catalog word). */
export function withCombo(label: string, combos: string | string[], or = " / ", mac = isMac()): string {
  const list = (Array.isArray(combos) ? combos : [combos]).map((c) => comboLabel(c, mac));
  return `${label} (${list.join(or)})`;
}
/** The value of aria-keyshortcuts (both platforms, so a screen reader names the right one). */
export function ariaCombo(combos: string | string[]): string {
  const aria = (s: string, mod: string) => {
    const c = parseCombo(s);
    const key = c.key === "+" ? "Plus" : c.key === " " ? "Space" : c.key.length === 1 ? c.key.toUpperCase() : c.key;
    return [c.mod && mod, c.ctrl && "Control", c.alt && "Alt", c.shift && "Shift", key].filter(Boolean).join("+");
  };
  const out = new Set<string>();
  for (const s of Array.isArray(combos) ? combos : [combos]) { out.add(aria(s, "Control")); if (parseCombo(s).mod) out.add(aria(s, "Meta")); }
  return [...out].join(" ");
}

type FieldLike = { tagName: string; type?: string; isContentEditable?: boolean } | null;
const NOT_TYPED = new Set(["button", "checkbox", "radio", "range", "color", "file", "submit", "reset", "image", "hidden"]);
/** A field the person types into (text box, text area, editable text). Plain keys must not act there. */
export function isTypingField(el: FieldLike): boolean {
  if (!el) return false;
  if (el.isContentEditable) return true;
  const tag = el.tagName.toUpperCase();
  if (tag === "TEXTAREA" || tag === "SELECT") return true;
  return tag === "INPUT" && !NOT_TYPED.has((el.type ?? "text").toLowerCase());
}

/** One shortcut of an app's list. */
export interface KeyEntry<Id extends string = string> {
  id: Id;
  /** What it does, in full words (shown in the shortcut list and tooltips). */
  label: string;
  group: string;
  /** Combos shown in the list. */
  keys: string[];
  /** Combos that also work but are not shown. */
  also?: string[];
}
/** Which entry of `list` this key press is, or null. */
export function keyOf<Id extends string>(list: KeyEntry<Id>[], e: KeyLike, mac = isMac()): Id | null {
  for (const k of list) if (matchesAny(e, [...k.keys, ...(k.also ?? [])], mac)) return k.id;
  return null;
}
