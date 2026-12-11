import type { Api, FileContent, FileNode, ProjectInfo, Settings } from "./contract";
import { DEFAULT_SETTINGS } from "./contract";
import { baseName } from "./files";
import { i18n } from "./i18n";
import { theme } from "../hana-ui/lib/theme.svelte";

export type Page = "editor" | "settings" | "onboarding";
export type SideView = "explorer" | "search" | "git" | "run";
export type BottomTab = "problems" | "run" | "tests" | "terminal";

export interface OpenFile { path: string; name: string; content: FileContent; /** the text as typed (not yet saved when it differs from `content.text`) */ text: string }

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
  side = $state<SideView>("explorer");
  bottom = $state<BottomTab | null>(null);
  rightOpen = $state(false);
  /** Ask the editor to put the cursor on a line of a file (the next time that file is in front). */
  goto = $state<{ path: string; line: number } | null>(null);
  cursor = $state({ line: 1, col: 1 });
  paletteOpen = $state(false);
  harnessRunning = $state(false);
  helperReady = $state(false);

  async init(api: Api, mock: boolean) {
    this.api = api;
    this.mock = mock;
    this.version = (await api.appInfo()).version;
    this.settings = await api.getSettings();
    this.applySettings();
    this.harnessRunning = (await api.harnessStatus().catch(() => null))?.running ?? false;
    // `?scene=no-project` (the mock only) starts with no folder open, to look at that empty state
    if (!(mock && new URLSearchParams(location.search).get("scene") === "no-project")) await this.openProject("");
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
    this.page = "editor";
  }

  closeFile(path: string) {
    const i = this.openFiles.findIndex((f) => f.path === path);
    if (i < 0) return;
    this.openFiles = this.openFiles.filter((f) => f.path !== path);
    if (this.active === path) this.active = this.openFiles[Math.min(i, this.openFiles.length - 1)]?.path ?? null;
  }

  get current(): OpenFile | null { return this.openFiles.find((f) => f.path === this.active) ?? null; }
  isDirty(f: OpenFile): boolean { return f.text !== f.content.text; }
}
export const app = new AppState();
