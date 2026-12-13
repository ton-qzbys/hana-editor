import type { EditorState, Extension } from "@codemirror/state";
import { EditorView, hoverTooltip, keymap } from "@codemirror/view";
import { autocompletion, type Completion, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { linter, type Diagnostic } from "@codemirror/lint";
import type { CompletionItem } from "./contract";
import { app } from "./state.svelte";
import { lsp, hasHelper } from "./lsp.svelte";
import { parse } from "./markdownLite";
import { keymap as appKeymap, label as keyLabel } from "./keymap/keymap.svelte";
import { t } from "./i18n";
import { findUsagesAt, goToDefinitionAt, hooks } from "./nav/actions";
import { lspActions } from "./lspActions.svelte";
import { closePeek } from "./nav/peek";
import { editorRef } from "./editorView";
import { ctrlLink } from "./nav/ctrlLink";
import { peekExtension } from "./nav/peek";
import { peekHost } from "./nav/actions";
import { navTheme } from "./nav/theme";
import { navNote } from "./nav/note.svelte";
import { codeLens, type LensExtra } from "./nav/codeLens";
import { quickFix, openQuickFix } from "./nav/quickfix";
import { tests } from "./tests.svelte";
import { run } from "./run.svelte";
import { findTests, isTestFile } from "./testGutter";
import type { DocSymbol } from "./contract";

// what a peek hands to the bottom panel (wired when the code area's chunk loads, so the first paint does not carry CodeMirror)
hooks.usages = (word, items) => { lspActions.usages = { word, items }; };
hooks.toPanel = (s) => { lspActions.usages = { word: s.title, items: s.items }; app.bottom = "usages"; editorRef.view?.dispatch({ effects: closePeek.of(null) }); };

const TYPE: Record<string, string> = { method: "method", function: "function", constructor: "class", field: "property", variable: "variable", class: "class", interface: "interface", module: "namespace", property: "property", enum: "enum", enum_member: "constant", keyword: "keyword", constant: "constant", struct: "class", type_parameter: "type", value: "text", file: "text", folder: "text" };

const lineCol = (state: EditorState, pos: number) => { const l = state.doc.lineAt(pos); return { line: l.number - 1, col: pos - l.from }; };

/** Tell the helper the text as typed, so it answers about this text and not the saved file (the core keeps the last push). */
const syncTimers = new Map<string, ReturnType<typeof setTimeout>>();
function pushText(path: string, text: string, now = false) {
  clearTimeout(syncTimers.get(path));
  if (now) return app.api.lspSync(path, text).catch(() => {});
  syncTimers.set(path, setTimeout(() => void app.api.lspSync(path, text).catch(() => {}), 300));
}

function toCompletion(i: CompletionItem): Completion {
  return { label: i.label, detail: i.detail ?? undefined, info: i.doc ?? undefined, type: TYPE[i.kind] ?? "text", apply: i.insert };
}

async function complete(path: string, ctx: CompletionContext): Promise<CompletionResult | null> {
  const word = ctx.matchBefore(/[\w$.\-]*/);
  if (!word || (word.from === word.to && !ctx.explicit)) return null;
  await pushText(path, ctx.state.doc.toString(), true);
  const { line, col } = lineCol(ctx.state, ctx.pos);
  const items = await app.api.lspComplete(path, line, col).catch(() => []);
  if (ctx.aborted || items.length === 0) return null;
  // for a dotted name (`server.po`, `order.fi`) the helper replaces the part after the last dot; a properties key replaces the whole word
  const afterDot = word.text.lastIndexOf(".");
  const isKey = path.endsWith(".properties");
  return { from: isKey || afterDot < 0 ? word.from : word.from + afterDot + 1, options: items.map(toCompletion), validFor: /^[\w$.\-]*$/ };
}

/** The card over a name: the signature, the doc as text, and the two ways on (go to the source, see who uses it). */
function hoverCard(view: EditorView, pos: number, path: string, text: string): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "cm-hover-card";
  dom.dataset.testid = "hover-card";
  for (const piece of parse(text)) {
    if (piece.kind === "code") { const pre = document.createElement("pre"); pre.textContent = piece.code; dom.append(pre); }
    else {
      const p = document.createElement("p");
      for (const part of piece.parts) { if (part.code) { const c = document.createElement("code"); c.textContent = part.text; p.append(c); } else p.append(part.text); }
      dom.append(p);
    }
  }
  const actions = document.createElement("div");
  actions.className = "cm-hover-actions";
  const mk = (label: string, id: string, run: () => void, testid: string) => {
    const b = document.createElement("button");
    b.type = "button";
    b.dataset.testid = testid;
    b.textContent = label;
    const k = keyLabel(appKeymap.keyOf(id));
    if (k) { const kb = document.createElement("kbd"); kb.textContent = k; b.append(kb); }
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = run;
    return b;
  };
  actions.append(
    mk(t("cmd.editor.goToDefinition"), "editor.goToDefinition", () => void goToDefinitionAt(view, pos, path), "hover-definition"),
    mk(t("cmd.editor.findUsages"), "editor.findUsages", () => void findUsagesAt(view, pos, path), "hover-usages"),
  );
  dom.append(actions);
  return dom;
}

/** The Run and Test links of the code lens: only where the app knows how (a test class or `@Test` method, a `main` method). */
function lensExtras(path: string, sym: DocSymbol): LensExtra[] {
  const out: LensExtra[] = [];
  const service = () => tests.serviceFor(path);
  if (isTestFile(path) && (sym.kind === "class" || sym.kind === "method")) {
    const spots = findTests(app.openFiles.find((f) => f.path === path)?.text ?? "");
    const spot = sym.kind === "class" ? spots.find((x) => !x.method) : spots.find((x) => x.method === sym.name);
    if (spot) out.push({ label: t("bottom.tests"), run: () => void tests.start(service(), spot.method ? `${spot.cls}.${spot.method}` : spot.cls) });
  }
  if (sym.kind === "method" && sym.name === "main") out.push({ label: t("bottom.run"), run: () => void run.start(service() ?? "") });
  return out;
}

/** Everything lane L3 puts into the code area of one file: completion, hover, F12 / Ctrl click, underlines, and keeping the helper's copy of the text current. */
export function lspExtensions(path: string): Extension[] {
  if (!hasHelper(path)) return [];
  return [
    autocompletion({ override: [(ctx) => complete(path, ctx)] }),
    hoverTooltip(async (view, pos) => {
      const { line, col } = lineCol(view.state, pos);
      const h = await app.api.lspHover(path, line, col).catch(() => null);
      if (!h) return null;
      return { pos, above: true, create: (view) => ({ dom: hoverCard(view, pos, path, h.text) }) };
    }, { hideOnChange: true }),
    navTheme, ctrlLink(path), peekExtension(peekHost), quickFix(path),
    codeLens(path, { enabled: () => app.settings.language_helper_mode !== "light", extras: (sym) => lensExtras(path, sym) }),
    keymap.of([{ key: "Alt-Enter", run: (view) => { void openQuickFix(view, path); return true; } }]),
    keymap.of([{ key: "F12", run: (view) => { void goToDefinitionAt(view, view.state.selection.main.head, path); return true; } }]),
    EditorView.domEventHandlers({
      mousedown(e, view) {
        navNote.hide();
        if (!(e.ctrlKey || e.metaKey) || e.button !== 0) return false;
        const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
        if (pos == null) return false;
        void goToDefinitionAt(view, pos, path, { x: e.clientX, y: e.clientY }).then(() => view.focus());
        e.preventDefault();
        return true;
      },
      keydown() { navNote.hide(); return false; },
    }),
    linter((view): Diagnostic[] => lsp.forFile(path).map((p) => {
      const doc = view.state.doc;
      const l = doc.line(Math.max(1, Math.min(doc.lines, p.line + 1)));
      const from = Math.min(l.to, l.from + p.col);
      return { from, to: Math.max(from + 1, Math.min(l.to, from + 1)), severity: p.severity as Diagnostic["severity"], message: p.message, source: p.source ?? undefined };
    }), { delay: 400 }),
    EditorView.updateListener.of((u) => { if (u.docChanged) pushText(path, u.state.doc.toString()); }),
  ];
}
