import type { EditorThemeDef } from "./editorThemes";

/** The palettes of the 13 named themes and the workbench made from each. A lazy part: the first paint does not carry it (only a saved
 *  named theme, the theme grid and the first-run page load it). Hana Dark / Hana Light have no palette: they follow the app's tokens. */
/** Workbench colours a theme may set by hand; the ones it leaves out are mixed from the palette (see `workbench`). */
interface Bench { rail?: string; side?: string; tabs?: string; tab?: string; panel?: string; status?: string; border?: string; accent?: string }
interface Palette { bench?: Bench; bg: string; fg: string; sel: string; line: string; caret: string; kw: string; str: string; num: string; com: string; type: string; fn: string; ann: string; prop: string }

/** A palette → the custom properties `editorTheme.ts` reads. The gutter takes the comment colour. */
function vars(p: Palette): Record<string, string> {
  return {
    "--c-bg": p.bg, "--c-text": p.fg, "--c-text-faint": p.com, "--c-accent": p.caret,
    "--c-code-line": p.line, "--c-code-selection": p.sel, "--c-code-match": p.sel, "--c-code-ghost": p.com,
    "--c-syn-keyword": p.kw, "--c-syn-string": p.str, "--c-syn-number": p.num, "--c-syn-comment": p.com, "--c-syn-type": p.type,
    "--c-syn-function": p.fn, "--c-syn-annotation": p.ann, "--c-syn-property": p.prop,
  };
}

/** Mix two `#rrggbb` colours: `amount` (0..1) of `b` into `a`. */
export function mix(a: string, b: string, amount: number): string {
  const n = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [x, y] = [n(a), n(b)];
  return "#" + x.map((v, i) => Math.round(v + (y[i] - v) * amount).toString(16).padStart(2, "0")).join("");
}

/** The workbench of one theme, as `--wb-*` custom properties: what the sidebar, rail, tabs, panels and status bar are made of.
 *  A hand-set colour wins; the rest is mixed from the editor background and text (darker/lighter, never a new hue). Every pair of
 *  text and background keeps the contrast the unit test checks. */
function workbench(p: Palette, isDark: boolean): Record<string, string> {
  const edge = isDark ? "#000000" : "#000000", lift = isDark ? "#ffffff" : "#ffffff";
  const b = p.bench ?? {};
  const side = b.side ?? (isDark ? mix(p.bg, edge, 0.18) : mix(p.bg, edge, 0.035));
  const rail = b.rail ?? (isDark ? mix(p.bg, edge, 0.3) : mix(p.bg, edge, 0.04));
  const tabs = b.tabs ?? side;
  const border = b.border ?? (isDark ? mix(p.bg, edge, 0.42) : mix(p.bg, edge, 0.12));
  const status = b.status ?? rail;
  const accent = b.accent ?? p.caret;
  const hover = isDark ? mix(side, lift, 0.07) : mix(side, edge, 0.06);
  return {
    "--wb-rail": rail, "--wb-sidebar": side, "--wb-tabbar": tabs, "--wb-tab-active": b.tab ?? p.bg, "--wb-editor": p.bg,
    "--wb-panel": b.panel ?? p.bg, "--wb-status": status, "--wb-border": border, "--wb-accent": accent,
    "--wb-fg": p.fg, "--wb-fg-muted": mix(p.fg, p.bg, 0.15), "--wb-fg-faint": mix(p.fg, p.bg, 0.4),
    "--wb-hover": hover, "--wb-selected": mix(side, accent, isDark ? 0.12 : 0.12), "--wb-selected-fg": isDark ? p.fg : mix(p.fg, edge, 0.3),
    "--wb-line": p.line, "--wb-selection": p.sel, "--wb-focus": accent,
    "--wb-err": isDark ? "#f2777a" : "#c0392b", "--wb-scroll": mix(p.bg, p.fg, 0.22), "--wb-scroll-hover": mix(p.bg, p.fg, 0.4),
  };
}
const dark = (id: string, name: string, p: Palette): EditorThemeDef => ({ id, name, dark: true, vars: vars(p), bench: workbench(p, true) });
const light = (id: string, name: string, p: Palette): EditorThemeDef => ({ id, name, dark: false, vars: vars(p), bench: workbench(p, false) });

export const EDITOR_THEMES: EditorThemeDef[] = [
  { id: "hana-dark", name: "Hana Dark", dark: true, vars: {}, bench: {} },
  dark("one-dark", "One Dark", { bench: { side: "#21252b", rail: "#21252b", tabs: "#21252b", status: "#21252b", border: "#181a1f", accent: "#528bff" }, bg: "#282c34", fg: "#abb2bf", sel: "#3e4451", line: "#2c313c", caret: "#528bff", kw: "#c678dd", str: "#98c379", num: "#d19a66", com: "#7f848e", type: "#e5c07b", fn: "#61afef", ann: "#e5c07b", prop: "#e06c75" }),
  dark("dracula", "Dracula", { bench: { side: "#21222c", rail: "#191a21", tabs: "#21222c", status: "#191a21", border: "#191a21", accent: "#bd93f9" }, bg: "#282a36", fg: "#f8f8f2", sel: "#44475a", line: "#2f3140", caret: "#f8f8f0", kw: "#ff79c6", str: "#f1fa8c", num: "#bd93f9", com: "#7384b8", type: "#8be9fd", fn: "#50fa7b", ann: "#50fa7b", prop: "#ffb86c" }),
  dark("tokyo-night", "Tokyo Night", { bg: "#1a1b26", fg: "#c0caf5", sel: "#283457", line: "#202233", caret: "#c0caf5", kw: "#bb9af7", str: "#9ece6a", num: "#ff9e64", com: "#7480ad", type: "#2ac3de", fn: "#7aa2f7", ann: "#e0af68", prop: "#73daca" }),
  dark("catppuccin-mocha", "Catppuccin Mocha", { bg: "#1e1e2e", fg: "#cdd6f4", sel: "#45475a", line: "#262637", caret: "#f5e0dc", kw: "#cba6f7", str: "#a6e3a1", num: "#fab387", com: "#8087a2", type: "#f9e2af", fn: "#89b4fa", ann: "#f9e2af", prop: "#89dceb" }),
  dark("darcula", "IntelliJ Darcula", { bench: { side: "#3c3f41", rail: "#3c3f41", tabs: "#3c3f41", status: "#3c3f41", border: "#323232", accent: "#4a88c7" }, bg: "#2b2b2b", fg: "#a9b7c6", sel: "#214283", line: "#323232", caret: "#bbbbbb", kw: "#cc7832", str: "#6a8759", num: "#6897bb", com: "#8a8a8a", type: "#20999d", fn: "#ffc66d", ann: "#bbb529", prop: "#9876aa" }),
  dark("github-dark", "GitHub Dark", { bench: { side: "#010409", rail: "#010409", tabs: "#010409", status: "#161b22", border: "#30363d" }, bg: "#0d1117", fg: "#e6edf3", sel: "#264f78", line: "#161b22", caret: "#2f81f7", kw: "#ff7b72", str: "#a5d6ff", num: "#79c0ff", com: "#8b949e", type: "#ffa657", fn: "#d2a8ff", ann: "#ffa657", prop: "#79c0ff" }),
  dark("nord", "Nord", { bg: "#2e3440", fg: "#d8dee9", sel: "#434c5e", line: "#343b49", caret: "#d8dee9", kw: "#81a1c1", str: "#a3be8c", num: "#b48ead", com: "#7b88a1", type: "#8fbcbb", fn: "#88c0d0", ann: "#d08770", prop: "#d8dee9" }),
  dark("gruvbox-dark", "Gruvbox Dark", { bg: "#282828", fg: "#ebdbb2", sel: "#504945", line: "#32302f", caret: "#ebdbb2", kw: "#fb4934", str: "#b8bb26", num: "#d3869b", com: "#928374", type: "#fabd2f", fn: "#8ec07c", ann: "#fe8019", prop: "#83a598" }),
  dark("rose-pine", "Rosé Pine", { bg: "#191724", fg: "#e0def4", sel: "#403d52", line: "#1f1d2e", caret: "#e0def4", kw: "#31748f", str: "#f6c177", num: "#ebbcba", com: "#908caa", type: "#9ccfd8", fn: "#ebbcba", ann: "#c4a7e7", prop: "#c4a7e7" }),
  dark("monokai", "Monokai", { bg: "#272822", fg: "#f8f8f2", sel: "#49483e", line: "#2e2f28", caret: "#f8f8f0", kw: "#f92672", str: "#e6db74", num: "#ae81ff", com: "#8a8670", type: "#66d9ef", fn: "#a6e22e", ann: "#a6e22e", prop: "#f8f8f2" }),
  dark("solarized-dark", "Solarized Dark", { bg: "#002b36", fg: "#93a1a1", sel: "#073642", line: "#06323d", caret: "#93a1a1", kw: "#859900", str: "#2aa198", num: "#d33682", com: "#6c8791", type: "#b58900", fn: "#268bd2", ann: "#cb4b16", prop: "#93a1a1" }),
  light("github-light", "GitHub Light", { bg: "#ffffff", fg: "#1f2328", sel: "#b6e3ff", line: "#f6f8fa", caret: "#0969da", kw: "#cf222e", str: "#0a3069", num: "#0550ae", com: "#59636e", type: "#953800", fn: "#8250df", ann: "#953800", prop: "#0550ae" }),
  light("solarized-light", "Solarized Light", { bg: "#fdf6e3", fg: "#586e75", sel: "#eee8d5", line: "#f5eedb", caret: "#586e75", kw: "#6f8000", str: "#1f8a82", num: "#c02a72", com: "#6f8283", type: "#9a7400", fn: "#1f78b8", ann: "#b8420f", prop: "#586e75" }),
  { id: "hana-light", name: "Hana Light", dark: false, vars: {}, bench: {} },
];

