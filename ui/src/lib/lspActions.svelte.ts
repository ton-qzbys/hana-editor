import { editorRef } from "./editorView";
import { app } from "./state.svelte";
import { ops, errorWords } from "./fileOps.svelte";
import { hasHelper } from "./lsp.svelte";
import { applyEdits, changedLines, offsetOf } from "./textEdits";
import { t, type MsgKey } from "./i18n";
/** The navigation parts hold CodeMirror: they load with the first code area, not with the first paint. */
const nav = () => import("./nav/actions");
import type { FileEdit, TextEdit } from "./contract";

export interface RenameFile { path: string; count: number; lines: { line: number; before: string; after: string }[]; oldText: string; newText: string; encoding: string; lineEnding: string }
export interface RenameDraft {
  path: string; line: number; col: number; oldName: string; newName: string;
  step: "name" | "preview"; files: RenameFile[]; /** open files with typing not saved: the rename leaves the project as it is until they are saved */ blocked: string[]; error: string; busy: boolean;
}
export interface Usage { path: string; line: number; col: number; text: string }

const words = (e: unknown, fallback: MsgKey): string => {
  const d = (e as { detail?: string } | null)?.detail;
  return d?.startsWith("engine.") ? t(d as MsgKey) : errorWords(e) || t(fallback);
};

/** L3's actions on the code (go to definition, find usages, rename, format) behind the keymap's commands. */
class LspActions {
  usages = $state<{ word: string; items: Usage[] } | null>(null);
  rename = $state<RenameDraft | null>(null);
  /** The Hierarchy tab shows in the bottom panel once a hierarchy was asked for. */
  hierarchyUsed = $state(false);
  private undoRename: { path: string; text: string; encoding: string; lineEnding: string }[] | null = null;

  /** The code area's file and the cursor in it, or null when no file with a helper is in front. */
  private here(): { path: string; line: number; col: number; word: string } | null {
    const view = editorRef.view;
    const file = app.current;
    if (!view || !file) return null;
    const head = view.state.selection.main.head;
    const l = view.state.doc.lineAt(head);
    const w = view.state.wordAt(head);
    return { path: file.path, line: l.number - 1, col: head - l.from, word: w ? view.state.doc.sliceString(w.from, w.to) : "" };
  }

  private async sync(path: string) {
    const view = editorRef.view;
    if (view) await app.api.lspSync(path, view.state.doc.toString()).catch(() => {});
  }

  /** F12: the cursor's name. Every answer, empty ones too, is said at the cursor (nav/actions). */
  async goToDefinition() {
    const view = editorRef.view, file = app.current;
    if (!view || !file) return;
    await (await nav()).goToDefinitionAt(view, view.state.selection.main.head, file.path);
  }
  async goToImplementation() {
    const view = editorRef.view, file = app.current;
    if (!view || !file) return;
    await (await nav()).goToImplementationAt(view, view.state.selection.main.head, file.path);
  }
  async quickFix() {
    const view = editorRef.view, file = app.current;
    if (!view || !file) return;
    await (await import("./nav/quickfix")).openQuickFix(view, file.path);
  }
  /** Call hierarchy / type hierarchy of the name at the cursor, in the bottom panel. */
  async hierarchyAt(kind: "calls" | "types") {
    const h = this.here();
    if (!h) return;
    if (!h.word) { ops.say({ text: t("rename.noWord") }, 3); return; }
    this.hierarchyUsed = true;
    await (await import("./nav/hierarchy.svelte")).hierarchy.show(kind, h.path, h.line, h.col, h.word);
  }
  /** Shift F12: who uses the cursor's name, as a peek under the line; "Show in panel" keeps the list in the bottom tab. */
  async findUsages() {
    const view = editorRef.view, file = app.current;
    if (!view || !file) return;
    await (await nav()).findUsagesAt(view, view.state.selection.main.head, file.path);
  }

  // ---- rename
  startRename() {
    const h = this.here();
    if (!h || !hasHelper(h.path)) return;
    if (!h.word) { ops.say({ text: t("rename.noWord") }, 3); return; }
    this.rename = { path: h.path, line: h.line, col: h.col, oldName: h.word, newName: h.word, step: "name", files: [], blocked: [], error: "", busy: false };
  }
  cancelRename() { this.rename = null; }

  async previewRename() {
    const r = this.rename;
    if (!r || r.busy) return;
    if (!r.newName.trim() || r.newName === r.oldName) { r.error = t("rename.sameName"); return; }
    r.busy = true; r.error = "";
    try {
      await this.sync(r.path);
      const edits = await app.api.lspRename(r.path, r.line, r.col, r.newName.trim());
      const files: RenameFile[] = [];
      const blocked: string[] = [];
      for (const fe of edits.files as FileEdit[]) {
        const open = app.openFiles.find((f) => f.path === fe.path);
        if (open && app.isDirty(open)) { blocked.push(fe.path); continue; }
        const content = open?.content ?? (await app.api.readFile(fe.path));
        files.push({ path: fe.path, count: fe.edits.length, lines: changedLines(content.text, fe.edits as TextEdit[]), oldText: content.text, newText: applyEdits(content.text, fe.edits as TextEdit[]), encoding: content.encoding, lineEnding: content.line_ending });
      }
      if (!files.length && !blocked.length) r.error = t("rename.nothing");
      else { r.files = files; r.blocked = blocked; r.step = "preview"; }
    } catch (e) { r.error = words(e, "error.language_helper"); }
    r.busy = false;
  }

  async applyRename() {
    const r = this.rename;
    if (!r || r.busy || r.blocked.length || !r.files.length) return;
    r.busy = true;
    const done: RenameFile[] = [];
    try {
      for (const f of r.files) { await app.api.saveFile(f.path, f.newText, f.encoding, f.lineEnding); done.push(f); }
    } catch (e) {
      // half way: put the files already written back, then say why
      for (const f of done) await app.api.saveFile(f.path, f.oldText, f.encoding, f.lineEnding).catch(() => {});
      r.error = words(e, "error.file"); r.busy = false; await app.reloadFiles(done.map((f) => f.path)); return;
    }
    this.undoRename = r.files.map((f) => ({ path: f.path, text: f.oldText, encoding: f.encoding, lineEnding: f.lineEnding }));
    const places = r.files.reduce((n, f) => n + f.count, 0);
    const n = r.files.length;
    this.rename = null;
    await app.reloadFiles(r.files.map((f) => f.path));
    ops.say({ text: t("rename.done", { places, files: n }), action: { label: t("rename.undo"), run: () => this.undo() } }, 15);
  }

  /** One undo for the whole rename: every file goes back to the text it had. */
  async undo() {
    const snap = this.undoRename;
    this.undoRename = null;
    if (!snap) return;
    for (const f of snap) await app.api.saveFile(f.path, f.text, f.encoding, f.lineEnding).catch(() => {});
    await app.reloadFiles(snap.map((f) => f.path));
    ops.say({ text: t("rename.undone") }, 4);
  }

  // ---- format
  /** The helper's `source.organizeImports` action for the whole file, applied as one change (Ctrl Z takes it back). Quiet: any miss keeps the file as it is. */
  async organizeImports(): Promise<boolean> {
    const view = editorRef.view;
    const file = app.current;
    if (!view || !file || file.content.read_only || !hasHelper(file.path)) return false;
    try {
      await this.sync(file.path);
      const last = view.state.doc.lines - 1;
      const acts = await app.api.lspCodeActions(file.path, 0, 0, last, view.state.doc.line(last + 1).length, "source.organizeImports");
      const a = acts.find((x) => x.kind?.startsWith("source.organizeImports"));
      const edits = a?.edits.files.find((f) => f.path === file.path)?.edits ?? [];
      if (!edits.length) return false;
      const text = view.state.doc.toString();
      view.dispatch({ changes: edits.map((e) => ({ from: offsetOf(text, e.line, e.col), to: offsetOf(text, e.end_line, e.end_col), insert: e.new_text })) });
      return true;
    } catch { return false; }
  }

  /** Format the file in front (or only the selected lines). Returns true when the file was changed. */
  async format(quiet = false): Promise<boolean> {
    const view = editorRef.view;
    const file = app.current;
    if (!view || !file || file.content.read_only) return false;
    if (!hasHelper(file.path)) { if (!quiet) ops.say({ text: t("format.noHelper") }, 4); return false; }
    try {
      await this.sync(file.path);
      const res = await app.api.lspFormat(file.path);
      let edits = res.files.find((f) => f.path === file.path)?.edits ?? [];
      const sel = view.state.selection.main;
      if (!sel.empty && !quiet) {
        const a = view.state.doc.lineAt(sel.from).number - 1, b = view.state.doc.lineAt(sel.to).number - 1;
        edits = edits.filter((e) => e.line <= b && e.end_line >= a);
      }
      if (!edits.length) { if (!quiet) ops.say({ text: t("format.already") }, 3); return false; }
      const text = view.state.doc.toString();
      // one transaction: Ctrl Z takes the whole format back
      view.dispatch({ changes: edits.map((e) => ({ from: offsetOf(text, e.line, e.col), to: offsetOf(text, e.end_line, e.end_col), insert: e.new_text })) });
      return true;
    } catch (e) { if (!quiet) ops.say({ text: words(e, "error.language_helper") }); return false; }
  }

  register(keymap: { on: (id: string, fn: () => void) => () => void }): () => void {
    ops.beforeSave = async (path) => {
      if (path !== app.active) return;
      if (app.settings.organize_imports_on_save) await this.organizeImports();
      if (app.settings.format_on_save) await this.format(true);
    };
    const offs = [
      keymap.on("editor.goToDefinition", () => void this.goToDefinition()),
      keymap.on("editor.findUsages", () => void this.findUsages()),
      keymap.on("editor.quickFix", () => void this.quickFix()),
      keymap.on("editor.callHierarchy", () => void this.hierarchyAt("calls")),
      keymap.on("editor.typeHierarchy", () => void this.hierarchyAt("types")),
      keymap.on("editor.goToImplementation", () => void this.goToImplementation()),
      keymap.on("editor.rename", () => this.startRename()),
      keymap.on("editor.format", () => void this.format()),
    ];
    return () => { ops.beforeSave = null; offs.forEach((o) => o()); };
  }
}
export const lspActions = new LspActions();
