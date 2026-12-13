import { EDITOR_THEMES } from "../editorThemeData";

/** The 15 editor themes: id, name, dark/light and the six colours the picker tile paints its sample with. THE one list: the core's
 *  `list_themes` (`crates/editor-core/src/firstrun.rs`) has the same ids in the same order (a vitest checks), L1 builds the real
 *  CodeMirror theme of each id (it can extend an entry with the full syntax colours), L8's theme grid and onboarding only read it.
 *  Raw colours are allowed here (a data file, not a style sheet). Hana Dark and Hana Light follow the app's tokens in the editor itself. */
export interface ThemeEntry {
  id: string;
  name: string;
  dark: boolean;
  preview: { bg: string; fg: string; keyword: string; string: string; type: string; fn: string };
}
/** The picker tile's colours come from `editorThemes.ts` (the palettes exist once); Hana Dark / Hana Light follow the app's tokens in the
 *  editor itself, so their tiles keep these fixed samples. */
const HANA = {
  "hana-dark": { bg: "#1c1c1e", fg: "#ececeb", keyword: "#ee8db0", string: "#7ccf9f", type: "#7fa2e6", fn: "#b79be0" },
  "hana-light": { bg: "#fffaf3", fg: "#1e1c1b", keyword: "#a92f5c", string: "#1a6f45", type: "#2f5fb0", fn: "#6b3fa0" },
} as const;

export const THEME_LIST: ThemeEntry[] = EDITOR_THEMES.map((t) => ({
  id: t.id,
  name: t.name,
  dark: t.dark,
  preview: t.id in HANA ? HANA[t.id as keyof typeof HANA] : { bg: t.vars["--c-bg"], fg: t.vars["--c-text"], keyword: t.vars["--c-syn-keyword"], string: t.vars["--c-syn-string"], type: t.vars["--c-syn-type"], fn: t.vars["--c-syn-function"] },
}));

export const themeById = (id: string): ThemeEntry => THEME_LIST.find((x) => x.id === id) ?? THEME_LIST[0];
