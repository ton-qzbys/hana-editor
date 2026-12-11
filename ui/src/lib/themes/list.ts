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
const p = (bg: string, fg: string, keyword: string, string: string, type: string, fn: string) => ({ bg, fg, keyword, string, type, fn });

export const THEME_LIST: ThemeEntry[] = [
  { id: "hana-dark", name: "Hana Dark", dark: true, preview: p("#1c1c1e", "#ececeb", "#ee8db0", "#7ccf9f", "#7fa2e6", "#b79be0") },
  { id: "one-dark", name: "One Dark", dark: true, preview: p("#282c34", "#abb2bf", "#c678dd", "#98c379", "#e5c07b", "#61afef") },
  { id: "dracula", name: "Dracula", dark: true, preview: p("#282a36", "#f8f8f2", "#ff79c6", "#f1fa8c", "#8be9fd", "#50fa7b") },
  { id: "tokyo-night", name: "Tokyo Night", dark: true, preview: p("#1a1b26", "#a9b1d6", "#bb9af7", "#9ece6a", "#2ac3de", "#7aa2f7") },
  { id: "catppuccin-mocha", name: "Catppuccin Mocha", dark: true, preview: p("#1e1e2e", "#cdd6f4", "#cba6f7", "#a6e3a1", "#f9e2af", "#89b4fa") },
  { id: "darcula", name: "IntelliJ Darcula", dark: true, preview: p("#2b2b2b", "#a9b7c6", "#cc7832", "#6a8759", "#a9b7c6", "#ffc66d") },
  { id: "github-dark", name: "GitHub Dark", dark: true, preview: p("#0d1117", "#e6edf3", "#ff7b72", "#a5d6ff", "#ffa657", "#d2a8ff") },
  { id: "nord", name: "Nord", dark: true, preview: p("#2e3440", "#d8dee9", "#81a1c1", "#a3be8c", "#8fbcbb", "#88c0d0") },
  { id: "gruvbox-dark", name: "Gruvbox Dark", dark: true, preview: p("#282828", "#ebdbb2", "#fb4934", "#b8bb26", "#fabd2f", "#8ec07c") },
  { id: "rose-pine", name: "Rosé Pine", dark: true, preview: p("#191724", "#e0def4", "#31748f", "#f6c177", "#9ccfd8", "#ebbcba") },
  { id: "monokai", name: "Monokai", dark: true, preview: p("#272822", "#f8f8f2", "#f92672", "#e6db74", "#66d9ef", "#a6e22e") },
  { id: "solarized-dark", name: "Solarized Dark", dark: true, preview: p("#002b36", "#839496", "#859900", "#2aa198", "#b58900", "#268bd2") },
  { id: "github-light", name: "GitHub Light", dark: false, preview: p("#ffffff", "#1f2328", "#cf222e", "#0a3069", "#953800", "#8250df") },
  { id: "solarized-light", name: "Solarized Light", dark: false, preview: p("#fdf6e3", "#657b83", "#859900", "#2aa198", "#b58900", "#268bd2") },
  { id: "hana-light", name: "Hana Light", dark: false, preview: p("#fffaf3", "#1e1c1b", "#a92f5c", "#1a6f45", "#2f5fb0", "#6b3fa0") },
];

export const themeById = (id: string): ThemeEntry => THEME_LIST.find((x) => x.id === id) ?? THEME_LIST[0];
