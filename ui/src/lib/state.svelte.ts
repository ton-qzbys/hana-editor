import type { Api, FileContent, FileNode, ProjectInfo, Settings } from "./contract";
import { DEFAULT_SETTINGS } from "./contract";
import { baseName } from "./files";
import { i18n } from "./i18n";
import { theme } from "../hana-ui/lib/theme.svelte";

export type Page = "editor" | "settings" | "onboarding";
export type SideView = "explorer" | "search" | "git" | "run" | "tools";
export type PaletteMode = "all" | "files" | "text" | "symbols" | "commands";
export type BottomTab = "problems" | "usages" | "hierarchy" | "run" | "tests" | "terminal" | "request" | "health" | "debug";

/** A diff opened as a tab (L5): the file it is about, which side, and per document line what it is and which number to show. */
export interface OpenDiff { source: string; staged: boolean; kinds: ("add" | "remove" | "context" | "gap")[]; numbers: (number | null)[] }
export interface OpenFile { /** A tab that is not a code file: the Git graph, or the conflict view of one file (lane B3). */ view?: "graph" | "conflict" | "history"; path: string; name: string; content: FileContent; /** the text as typed (not yet saved when it differs from `content.text`) */ text: string; /** the encoding or line ending was changed and not saved yet */ meta?: boolean; diff?: OpenDiff }

/** The app's one state: the api, the settings, the open project, the open files. Lanes add their own state files beside this one. */
class AppState {
  api!: Api;
  mock = $state(false);
  page = $state<Page>("editor");
  settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  version = $state("");
  project = $state<ProjectInfo | null>(null);
  tree = $state<Record<string, FileNode[]>>({});
  openFiles = $state<OpenFile[]>([]);
  active = $state<string | null>(null);
  /** The file in the second code area (to the right of the main one), or null. Never the file in front. */
  split = $state<string | null>(null);
  side = $state<SideView>("explorer");
  bottom = $state<BottomTab | null>(null);
  /** The bottom panel has a Request tab (something was tried or sent): set by the project tools, which load on demand. */
  requestTab = $state(false);
  rightOpen = $state(false);
  /** The right panel shows the AI chat or the Harness edits list (lane L6). */
  rightTab = $state<"chat" | "edits">("chat");
  cursor = $state({ line: 1, col: 1 });
  /** The selected lines of the code area (1-based, inclusive), or null when nothing is selected: "History of these lines" reads it. */
  selLines = $state<{ path: string; from: number; to: number } | null>(null);
  /** The search-everywhere box (Ctrl P, Ctrl T, Ctrl Shift P, Shift Shift): which tab it opens on, or null when closed. */
  palette = $state<PaletteMode | null>(null);
  /** The in-file find / replace bar (Ctrl F, Ctrl H): closed, find only, or find + replace. */
  findBar = $state<"find" | "replace" | null>(null);
  findN = $state(0);
  /** The Search view: its replace row is open, and a counter that asks it to focus its box. */
  searchReplace = $state(false);
  searchFocus = $state(0);
  /** Where the editor should move to once the file is in front (set by `openAt`, taken by the code area). */
  jump = $state<{ path: string; line: number; col: number; n: number } | null>(null);
  harnessRunning = $state(false);
  /** A part that wants Settings to open on one section (e.g. "harness"); Settings takes it and clears it. */
  settingsSection = $state<string | null>(null);
  helperReady = $state(false);

  async init(api: Api, mock: boolean) {
    this.api = api;
    this.mock = mock;
    this.version = (await api.appInfo()).version;
    this.settings = await api.getSettings();
    this.applySettings();
    this.harnessRunning = (await api.harnessStatus().catch(() => null))?.running ?? false;
    // `?scene=no-project` (the mock only) starts with no folder open, to look at that empty state
    if (mock) {
      if (new URLSearchParams(location.search).get("scene") !== "no-project") await this.openProject("");
    } else {
      // the real app reopens the last folder that still exists; with none it starts on the "open a folder" screen.
      // A failure here must never stop the window from drawing (an empty path is refused by the core: 0.1.0 stayed black).
      const recent = await api.recentProjects().catch(() => []);
      for (const r of recent) {
        try { await this.openProject(r.path); break; } catch { this.project = null; this.tree = {}; }
      }
    }
    if (!this.settings.onboarded) this.page = "onboarding";
  }

  /** At start the settings file and the webview's own choice (hana-ui keeps language and theme in localStorage) are made equal. */
  applySettings() {
    const lang = this.settings.language as "th" | "en" | "system";
    if (i18n.choice !== lang) i18n.set(lang, false);
    const look = this.settings.theme as "dark" | "light" | "system";
    if (theme.choice !== look) theme.set(look);
  }

  /** A save from Settings: a new language reloads the window so every screen starts again in it (hana-ui's rule). */
  async saveSettings(patch: Partial<Settings>) {
    const before = this.settings;
    this.settings = await this.api.saveSettings({ ...before, ...patch });
    if (patch.theme && patch.theme !== before.theme) theme.set(patch.theme as "dark" | "light" | "system");
    if (patch.language && patch.language !== before.language) i18n.set(patch.language as "th" | "en" | "system");
  }

  async openProject(path: string) {
    this.project = await this.api.openFolder(path);
    this.tree = { "": await this.api.listDir("") };
    this.openFiles = [];
    this.active = null;
    this.split = null;
  }

  async toggleDir(path: string) {
    if (this.tree[path]) { const { [path]: _gone, ...rest } = this.tree; this.tree = rest; return; }
    this.tree = { ...this.tree, [path]: await this.api.listDir(path) };
  }

  async openFile(path: string) {
    if (!this.openFiles.some((f) => f.path === path)) {
      const content = await this.api.readFile(path);
      this.openFiles = [...this.openFiles, { path, name: baseName(path), content, text: content.text }];
    }
    this.active = path;
    if (this.split === path) this.split = null; // a file is never in both areas
    this.page = "editor";
  }

  /** Shows the Search view (Ctrl Shift F); `replace` also opens its replace row (Ctrl Shift H). */
  showSearch(replace: boolean) {
    this.page = "editor";
    this.side = "search";
    this.searchReplace = replace || this.searchReplace;
    this.searchFocus++;
  }

  openFind(mode: "find" | "replace") {
    if (!this.current) return;
    this.findBar = mode;
    this.findN++;
  }

  /** Opens a file and puts the cursor on `line` / `col` (1-based). */
  async openAt(path: string, line: number, col = 1) {
    await this.openFile(path);
    this.jump = { path, line, col, n: (this.jump?.n ?? 0) + 1 };
  }

  /** After a project replace or its undo: the open files that were not edited by hand are read again (a file with unsaved typing is
   *  left as it is; the replace review keeps such a file out). `null` = every open file. */
  async reloadFiles(paths: string[] | null) {
    const next: OpenFile[] = [];
    for (const f of this.openFiles) {
      if (!this.isDirty(f) && (!paths || paths.includes(f.path))) {
        const content = await this.api.readFile(f.path).catch(() => f.content);
        next.push({ ...f, content, text: content.text });
      } else next.push(f);
    }
    this.openFiles = next;
  }

  closeFile(path: string) {
    const i = this.openFiles.findIndex((f) => f.path === path);
    if (i < 0) return;
    this.openFiles = this.openFiles.filter((f) => f.path !== path);
    if (this.split === path) this.split = null;
    if (this.active === path) this.active = this.openFiles[Math.min(i, this.openFiles.length - 1)]?.path ?? null;
  }

  get current(): OpenFile | null { return this.openFiles.find((f) => f.path === this.active) ?? null; }
  isDirty(f: OpenFile): boolean { return f.text !== f.content.text || !!f.meta; }
}
export const app = new AppState();
