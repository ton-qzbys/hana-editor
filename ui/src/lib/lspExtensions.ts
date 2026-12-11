import type { EditorState, Extension } from "@codemirror/state";
import { EditorView, hoverTooltip, keymap } from "@codemirror/view";
import { autocompletion, type Completion, type CompletionContext, type CompletionResult } from "@codemirror/autocomplete";
import { linter, type Diagnostic } from "@codemirror/lint";
import type { CompletionItem } from "./contract";
import { app } from "./state.svelte";
import { lsp, hasHelper } from "./lsp.svelte";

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

async function goToDefinition(view: EditorView, pos: number, path: string): Promise<boolean> {
  const { line, col } = lineCol(view.state, pos);
  const spots = await app.api.lspDefinition(path, line, col).catch(() => []);
  const spot = spots[0];
  if (!spot) return false;
  await app.openAt(spot.path, spot.line + 1, spot.col + 1);
  return true;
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
      return { pos, above: true, create: () => { const dom = document.createElement("div"); dom.className = "cm-lsp-hover"; dom.textContent = h.text; return { dom }; } };
    }, { hideOnChange: true }),
    keymap.of([{ key: "F12", run: (view) => { void goToDefinition(view, view.state.selection.main.head, path); return true; } }]),
    EditorView.domEventHandlers({
      mousedown(e, view) {
        if (!(e.ctrlKey || e.metaKey) || e.button !== 0) return false;
        const pos = view.posAtCoords({ x: e.clientX, y: e.clientY });
        if (pos == null) return false;
        void goToDefinition(view, pos, path).then((ok) => { if (!ok) view.focus(); });
        e.preventDefault();
        return true;
      },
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
