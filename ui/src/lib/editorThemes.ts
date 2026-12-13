import { themeReady } from "./themeReady.svelte";
/** The editor themes: 12 dark and 3 light, colours re-made from the public palettes (no vendor theme names that are not free to use).
 *  A theme colours the code area (`themeStyle`, an inline style on the code host) AND the workbench (`workbenchStyle`, `--wb-*` on the
 *  window frame: rail, sidebar, tab bar, panels, status bar, lists, scrollbars). The title bar, dialogs, buttons and popups keep Hana's
 *  tokens. Hana Dark and Hana Light have no values of their own: they follow `app-tokens.css`, so they also follow the app's theme.
 *  The palettes live in `editorThemeData.ts` (loaded on demand, `loadThemes`); the theme grid reads them from there too. */
export interface EditorThemeDef {
  id: string;
  /** Proper names: not translated. */
  name: string;
  dark: boolean;
  /** CSS custom properties set on the code area (empty = follow the app tokens). */
  vars: Record<string, string>;
  /** The workbench: custom properties `--wb-*` set on the window frame (empty = follow the app tokens). */
  bench: Record<string, string>;
}

export const DEFAULT_EDITOR_THEME = "hana-dark";

/** The two themes that follow the app's tokens: no palette, so they need no lazy part. */
const HANA: Record<string, EditorThemeDef> = {
  "hana-dark": { id: "hana-dark", name: "Hana Dark", dark: true, vars: {}, bench: {} },
  "hana-light": { id: "hana-light", name: "Hana Light", dark: false, vars: {}, bench: {} },
};
const loaded = new Map<string, EditorThemeDef>();
let loading: Promise<void> | null = null;
/** Bring in the palettes (once). Until they are in, a named theme reads as Hana Dark; `themeReady.n` changes when they arrive, so
 *  anything that drew with `themeStyle` / `workbenchStyle` draws again. */
export function loadThemes(): Promise<void> {
  return (loading ??= import("./editorThemeData").then((m) => {
    for (const t of m.EDITOR_THEMES) loaded.set(t.id, t);
    themeReady.n++;
  }));
}
/** True when the id needs the palettes (a named theme) and they are not here yet. */
export const needsThemes = (id: string): boolean => !(id in HANA) && !loaded.has(id);

/** A theme by id; an unknown id (a setting from a later version) gives Hana Dark. */
export function themeById(id: string): EditorThemeDef {
  void themeReady.n;
  return loaded.get(id) ?? HANA[id] ?? HANA["hana-dark"];
}

/** The workbench style for the window frame, e.g. `--wb-sidebar:#21252b;...` (empty for Hana Dark / Hana Light). Also carries the
 *  syntax colours, which the explorer's file icons borrow. */
export function workbenchStyle(id: string): string {
  const t = themeById(id);
  const syn = Object.entries(t.vars).filter(([k]) => k.startsWith("--c-syn-"));
  const scheme = Object.keys(t.bench).length ? [`color-scheme:${t.dark ? "dark" : "light"}`] : [];
  return [...Object.entries(t.bench), ...syn].map(([k, v]) => `${k}:${v}`).concat(scheme).join(";");
}

/** The inline style for the code area, e.g. `--c-bg:#282c34;--c-text:#abb2bf;...` (empty for Hana Dark / Hana Light). */
export function themeStyle(id: string): string {
  return Object.entries(themeById(id).vars).map(([k, v]) => `${k}:${v}`).join(";");
}

/** WCAG contrast ratio of two `#rrggbb` colours (used by the unit test: every palette keeps code readable). */
export function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const n = parseInt(hex.slice(1), 16);
    const [r, g, b2] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => { const c = v / 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b2;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** True when the theme re-colours the workbench (every named theme; Hana Dark / Hana Light follow the app). */
export const isThemedWorkbench = (id: string): boolean => Object.keys(themeById(id).bench).length > 0;
