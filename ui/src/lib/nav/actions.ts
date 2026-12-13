import type { EditorView } from "@codemirror/view";
import type { Location } from "../contract";
import { app } from "../state.svelte";
import { errorWords } from "../fileOps.svelte";
import { t, type MsgKey } from "../i18n";
import { navNote } from "./note.svelte";
import { blockedWords } from "./reason";
import { closePeek, openPeek, refreshPeek, type PeekHost, type PeekItem, type PeekState } from "./peek";
import { editorRef } from "../editorView";

export { lspWords } from "./reason";
import { lspWords } from "./reason";

/** Say something at the pointer (or, for a key, at the cursor): where the person was looking. */
export function sayAt(view: EditorView, pos: number, text: string, at?: { x: number; y: number }) {
  const c = view.coordsAtPos(pos);
  const x = at?.x ?? c?.left ?? 80;
  const y = at?.y ?? c?.bottom ?? 80;
  navNote.show(x, y, text);
}

/** Push the text as typed, so the helper answers about what is on screen (the core keeps the last push). */
export const syncNow = (view: EditorView, path: string) => app.api.lspSync(path, view.state.doc.toString()).catch(() => {});

/** Ask the helper `fn`; when it cannot be asked (still loading, failed, no helper) or fails, the note says why and the answer is null. */
export async function askHelper<T>(view: EditorView, pos: number, path: string, fn: () => Promise<T>, at?: { x: number; y: number }): Promise<T | null> {
  const why = blockedWords(path);
  if (why) { sayAt(view, pos, why, at); return null; }
  try {
    await syncNow(view, path);
    return await fn();
  } catch (e) {
    sayAt(view, pos, lspWords(e), at);
    return null;
  }
}

export const lineCol = (view: EditorView, pos: number) => { const l = view.state.doc.lineAt(pos); return { line: l.number - 1, col: pos - l.from }; };
const wordAt = (view: EditorView, pos: number) => { const w = view.state.wordAt(pos); return w ? view.state.doc.sliceString(w.from, w.to) : ""; };

// ---- the peek's host: file text for the preview, opening a place, moving the list to the bottom panel
const texts = new Map<string, string[]>();
export const linesOf = (path: string): string[] | null => {
  const open = app.openFiles.find((f) => f.path === path);
  return open ? open.text.split("\n") : (texts.get(path) ?? null);
};
export const peekHost: PeekHost = {
  lines: linesOf,
  load(path) {
    if (texts.has(path) || loading.has(path)) return;
    loading.add(path);
    void app.api.readFile(path).then((c) => texts.set(path, c.text.split("\n")), () => texts.set(path, [])).finally(() => { loading.delete(path); editorRef.view?.dispatch({ effects: refreshPeek.of(null) }); });
  },
  open: (it) => void app.openAt(it.path, it.line, it.col),
  toPanel: (s) => hooks.toPanel(s),
};
const loading = new Set<string>();
/** Set by `lspActions`: keep the last usages for the bottom panel, and move a peek's list there. */
export const hooks = { usages: (_word: string, _items: PeekItem[]) => {}, toPanel: (_s: PeekState) => {} };

/** Turn places into list rows (their line text read from the open file or the disk, 500 at most). */
export async function itemsOf(spots: Location[]): Promise<PeekItem[]> {
  const items: PeekItem[] = [];
  for (const s of spots.slice(0, 500)) {
    if (!linesOf(s.path)) {
      const c = await app.api.readFile(s.path).catch(() => null);
      texts.set(s.path, c ? c.text.split("\n") : []);
    }
    items.push({ path: s.path, line: s.line + 1, col: s.col + 1, text: (linesOf(s.path)?.[s.line] ?? "").trim() });
  }
  return items;
}

/** Show a list of places as a peek under the line of `pos`. */
export function showPeek(view: EditorView, pos: number, title: string, items: PeekItem[]) {
  const pos2 = view.state.doc.lineAt(pos).to;
  const s: PeekState = { pos: pos2, title, items, sel: 0 };
  view.dispatch({ effects: openPeek.of(s) });
}
export const hidePeek = (view: EditorView) => view.dispatch({ effects: closePeek.of(null) });

export async function findUsagesAt(view: EditorView, pos: number, path: string, at?: { x: number; y: number }) {
  const { line, col } = lineCol(view, pos);
  const word = wordAt(view, pos);
  const spots = await askHelper(view, pos, path, () => app.api.lspReferences(path, line, col), at);
  if (!spots) return;
  if (!spots.length) { sayAt(view, pos, t("usages.none", { name: word }), at); return; }
  const items = await itemsOf(spots);
  hooks.usages(word, items);
  showPeek(view, pos, t("usages.count", { name: word, n: items.length, f: new Set(items.map((i) => i.path)).size }), items);
}

/** Ctrl click / F12: open the definition. On the declaration itself the useful answer is who uses it, so that opens instead. */
export async function goToDefinitionAt(view: EditorView, pos: number, path: string, at?: { x: number; y: number }): Promise<void> {
  const { line, col } = lineCol(view, pos);
  const word = wordAt(view, pos);
  const spots = await askHelper(view, pos, path, () => app.api.lspDefinition(path, line, col), at);
  if (!spots) return;
  if (!spots.length) { sayAt(view, pos, word ? t("nav.noDefinitionFor", { name: word }) : t("lsp.noDefinition"), at); return; }
  const w = view.state.wordAt(pos);
  const onDeclaration = spots.some((s) => s.path === path && s.line === line && w && s.col >= w.from - view.state.doc.lineAt(pos).from && s.col <= w.to - view.state.doc.lineAt(pos).from);
  if (onDeclaration) { await findUsagesAt(view, pos, path, at); return; }
  if (spots.length === 1) { await app.openAt(spots[0].path, spots[0].line + 1, spots[0].col + 1); return; }
  const items = await itemsOf(spots);
  showPeek(view, pos, t("nav.definitions", { name: word, n: items.length }), items);
}

/** Spring: on an injected variable (`orderService`) the classes to look for are those of its declared type, so the lookup moves to the
 *  type's name in its declaration (a field, or a constructor parameter) in this file. */
function declaredTypeSpot(view: EditorView, pos: number): { line: number; col: number } | null {
  const w = view.state.wordAt(pos);
  const word = w ? view.state.doc.sliceString(w.from, w.to) : "";
  if (!word || /^[A-Z]/.test(word)) return null;
  const text = view.state.doc.toString();
  const m = new RegExp(`\\b([A-Z]\\w*)(?:<[^>]*>)?\\s+${word.replace(/\$/g, "\\$")}\\s*[;=,)]`).exec(text);
  if (!m) return null;
  return lineCol(view, m.index);
}

export async function goToImplementationAt(view: EditorView, pos: number, path: string) {
  const { line, col } = lineCol(view, pos);
  const word = wordAt(view, pos);
  let spots = await askHelper(view, pos, path, () => app.api.lspImplementation(path, line, col));
  if (!spots) return;
  if (!spots.length) {
    const type = declaredTypeSpot(view, pos);
    if (type) spots = await app.api.lspImplementation(path, type.line, type.col).catch(() => []);
  }
  if (!spots.length) { sayAt(view, pos, t("nav.noImplementation", { name: word })); return; }
  if (spots.length === 1) { await app.openAt(spots[0].path, spots[0].line + 1, spots[0].col + 1); return; }
  const items = await itemsOf(spots);
  showPeek(view, pos, t("nav.implementations", { name: word, n: items.length }), items);
}
