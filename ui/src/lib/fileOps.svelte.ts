import type { EditorError, FileChanged } from "./contract";
import { app, type OpenFile } from "./state.svelte";
import { baseName, dirName } from "./files";
import { t, type MsgKey } from "./i18n";

/** Lane L1: saving, the file questions (new, rename, delete), the notice line and the watcher's `file_changed`. */
export interface Notice { text: string; /** an action beside the words (Undo) */ action?: { label: string; run: () => void | Promise<void> } }
export type EntryAsk = { kind: "new-file" | "new-folder"; parent: string } | { kind: "rename"; path: string };

/** An error from a command in plain words: the core's `engine.*` key when it sent one, else the line of its kind. */
export function errorWords(e: unknown): string {
  const err = (e && typeof e === "object" && "kind" in e ? e : { kind: "internal" }) as EditorError;
  if (err.detail?.startsWith("engine.")) return t(err.detail as MsgKey);
  return t(`error.${err.kind}` as MsgKey);
}

const join = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);

function focusedPath(): string | null {
  return app.split && document.activeElement?.closest('[data-testid="split-pane"]') ? app.split : app.active;
}

class FileOps {
  notice = $state<Notice | null>(null);
  entry = $state<EntryAsk | null>(null);
  folderDialog = $state(false);
  /** Open files that changed on disk while they had typing in them: the user picks Reload or Keep mine. */
  diskChanged = $state<Record<string, boolean>>({});
  private timer: ReturnType<typeof setTimeout> | undefined;

  say(n: Notice | null, seconds = 8) {
    this.notice = n;
    clearTimeout(this.timer);
    if (n) this.timer = setTimeout(() => (this.notice = null), seconds * 1000);
  }
  fail(e: unknown) { this.say({ text: errorWords(e) }); }

  // ---- save
  /** Ctrl S saves the file the cursor is in: the second code area's file when focus is there, else the one in front. */
  /** Set by lane L3: format the file before it is written (the "format on save" setting). */
  beforeSave: ((path: string) => Promise<void>) | null = null;
  async save(path: string | null = focusedPath()): Promise<boolean> {
    if (path && this.beforeSave) await this.beforeSave(path).catch(() => {});
    const f = app.openFiles.find((x) => x.path === path);
    if (!f || !app.isDirty(f)) return true;
    if (f.content.read_only) { this.say({ text: t("file.readOnlyNoSave", { name: f.name }) }); return false; }
    try {
      await app.api.saveFile(f.path, f.text, f.content.encoding, f.content.line_ending);
    } catch (e) { this.fail(e); return false; }
    // the same `content` object is kept (the code area tells "same file read" by it): only its text moves
    f.content.text = f.text;
    f.meta = false;
    delete this.diskChanged[f.path];
    return true;
  }
  async saveAll() {
    const dirty = app.openFiles.filter((f) => app.isDirty(f) && !f.content.read_only);
    for (const f of dirty) if (!(await this.save(f.path))) return;
    if (dirty.length) this.say({ text: t("file.savedAll", { n: dirty.length }) }, 3);
  }
  setEncoding(encoding: string) {
    const f = app.current;
    if (!f || f.content.encoding === encoding) return;
    f.content.encoding = encoding;
    f.meta = true;
  }
  setLineEnding(lineEnding: string) {
    const f = app.current;
    if (!f || f.content.line_ending === lineEnding) return;
    f.content.line_ending = lineEnding;
    f.meta = true;
  }

  // ---- folder
  async openFolder(path: string) {
    try { await app.openProject(path.trim()); this.folderDialog = false; } catch (e) { this.fail(e); }
  }

  // ---- tree questions
  async refreshDir(dir: string) {
    if (dir !== "" && !app.tree[dir]) return;
    try { app.tree = { ...app.tree, [dir]: await app.api.listDir(dir) }; } catch { /* gone: the parent refresh shows it */ }
  }
  async submitEntry(name: string): Promise<boolean> {
    const ask = this.entry;
    name = name.trim();
    if (!ask || !name) return false;
    if (/[\\:*?"<>|]/.test(name) || name === "." || name === "..") { this.say({ text: t("file.badName") }); return false; }
    try {
      if (ask.kind === "rename") {
        const to = join(dirName(ask.path), name.replace(/^\/+/, ""));
        await app.api.renameEntry(ask.path, to);
        this.follow(ask.path, to);
        await this.refreshDir(dirName(ask.path));
      } else {
        const path = join(ask.parent, name);
        await app.api.createEntry(path, ask.kind === "new-folder");
        if (ask.parent && !app.tree[ask.parent]) await app.toggleDir(ask.parent);
        await this.refreshDir(ask.parent);
        if (ask.kind === "new-file") await app.openFile(path);
      }
      this.entry = null;
      return true;
    } catch (e) { this.fail(e); return false; }
  }
  /** What Ctrl C / Ctrl X put aside for Ctrl V in the tree. */
  clip = $state<{ path: string; cut: boolean } | null>(null);

  /** Open files that live under `from` follow it to `to` (rename and move share this). */
  private follow(from: string, to: string) {
    app.openFiles = app.openFiles.map((f) => (f.path === from || f.path.startsWith(from + "/") ? { ...f, path: to + f.path.slice(from.length), name: f.path === from ? baseName(to) : f.name } : f));
    if (app.active && (app.active === from || app.active.startsWith(from + "/"))) app.active = to + app.active.slice(from.length);
  }
  /** Drag and drop (or paste after cut): move `from` into the folder `toDir`; the notice line offers Undo, which moves it back. */
  async move(from: string, toDir: string): Promise<boolean> {
    const to = join(toDir, baseName(from));
    if (to === from || dirName(from) === toDir) return false;
    if (toDir === from || toDir.startsWith(from + "/")) { this.say({ text: t("tree.intoItself") }); return false; }
    try {
      await app.api.renameEntry(from, to);
      this.follow(from, to);
      if (toDir && !app.tree[toDir]) await app.toggleDir(toDir);
      await this.refreshDir(dirName(from));
      await this.refreshDir(toDir);
      this.say({ text: t("tree.moved", { name: baseName(from) }), action: { label: t("tree.undoMove"), run: async () => {
        try { await app.api.renameEntry(to, from); this.follow(to, from); await this.refreshDir(toDir); await this.refreshDir(dirName(from)); this.say(null); } catch (e) { this.fail(e); }
      } } }, 15);
      return true;
    } catch (e) { this.fail(e); return false; }
  }
  /** Ctrl C / Ctrl X in the tree. */
  setClip(path: string, cut: boolean) {
    this.clip = { path, cut };
    this.say({ text: t(cut ? "tree.cut" : "tree.copied", { name: baseName(path) }) }, 4);
  }
  /** Ctrl V in the tree: into `toDir`. A copy of a file that is already there gets "name copy.ext". */
  async paste(toDir: string): Promise<void> {
    const c = this.clip;
    if (!c) { this.say({ text: t("tree.pasteNothing") }, 4); return; }
    if (c.cut) { if (await this.move(c.path, toDir)) this.clip = null; return; }
    const name = baseName(c.path);
    const dot = name.lastIndexOf(".");
    const stem = dot > 0 ? name.slice(0, dot) : name, ext = dot > 0 ? name.slice(dot) : "";
    const taken = new Set((app.tree[toDir] ?? []).map((n) => n.name));
    let target = name;
    for (let i = 1; taken.has(target); i++) target = i === 1 ? `${stem} copy${ext}` : `${stem} copy ${i}${ext}`;
    try {
      await app.api.copyEntry(c.path, join(toDir, target));
      if (toDir && !app.tree[toDir]) await app.toggleDir(toDir);
      await this.refreshDir(toDir);
      this.say({ text: t("tree.pasted", { name: target }) }, 4);
    } catch (e) { this.fail(e); }
  }
  async remove(path: string) {
    try {
      const token = await app.api.deleteEntry(path);
      for (const f of app.openFiles.filter((x) => x.path === path || x.path.startsWith(path + "/"))) app.closeFile(f.path);
      await this.refreshDir(dirName(path));
      this.say({ text: t("file.deleted", { name: baseName(path) }), action: { label: t("file.undo"), run: async () => {
        try { await app.api.undoDelete(token); await this.refreshDir(dirName(path)); this.say(null); } catch (e) { this.fail(e); }
      } } }, 15);
    } catch (e) { this.fail(e); }
  }

  // ---- the watcher
  async onChanged(ev: FileChanged) {
    const parent = dirName(ev.path);
    if (ev.kind !== "modified") await this.refreshDir(parent);
    const f = app.openFiles.find((x) => x.path === ev.path);
    if (!f) return;
    if (ev.kind === "removed") { this.say({ text: t("file.goneOnDisk", { name: f.name }) }); return; }
    let fresh;
    try { fresh = await app.api.readFile(f.path); } catch { return; }
    if (fresh.text === f.content.text && fresh.encoding === f.content.encoding && fresh.line_ending === f.content.line_ending) return; // our own save
    if (app.isDirty(f)) this.diskChanged[f.path] = true;
    else this.reload(f, fresh);
  }
  private reload(f: OpenFile, fresh: OpenFile["content"]) {
    app.openFiles = app.openFiles.map((x) => (x.path === f.path ? { ...x, content: fresh, text: fresh.text, meta: false } : x));
    delete this.diskChanged[f.path];
  }
  async reloadFromDisk(path: string) {
    const f = app.openFiles.find((x) => x.path === path);
    if (!f) return;
    try { this.reload(f, await app.api.readFile(path)); } catch (e) { this.fail(e); }
  }
  keepMine(path: string) { delete this.diskChanged[path]; }

  async listen() {
    await app.api.onFileChanged((ev) => void this.onChanged(ev));
  }
}
export const ops = new FileOps();
