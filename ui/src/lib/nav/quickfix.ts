import { RangeSet, StateEffect, StateField, type Extension } from "@codemirror/state";
import { EditorView, ViewPlugin, gutter, GutterMarker, type ViewUpdate } from "@codemirror/view";
import type { CodeAction, TextEdit } from "../contract";
import { app } from "../state.svelte";
import { lsp } from "../lsp.svelte";
import { applyEdits, offsetOf } from "../textEdits";
import { t } from "../i18n";
import { askHelper, sayAt } from "./actions";
import { navMenu } from "./menu.svelte";
import { blockedWords } from "./reason";

const setBulb = StateEffect.define<{ line: number; actions: CodeAction[] } | null>();
const bulbField = StateField.define<{ line: number; actions: CodeAction[] } | null>({
  create: () => null,
  update(v, tr) {
    for (const e of tr.effects) if (e.is(setBulb)) return e.value;
    return v && tr.docChanged ? null : v;
  },
});

/** Apply a quick fix: the edits of this file go in as one CodeMirror change (Ctrl Z takes it back), other files are rewritten on disk. */
export async function applyAction(view: EditorView, path: string, a: CodeAction) {
  for (const f of a.edits.files) {
    if (f.path === path) {
      const text = view.state.doc.toString();
      view.dispatch({ changes: f.edits.map((e: TextEdit) => ({ from: offsetOf(text, e.line, e.col), to: offsetOf(text, e.end_line, e.end_col), insert: e.new_text })), userEvent: "input.quickfix" });
    } else {
      const c = await app.api.readFile(f.path);
      await app.api.saveFile(f.path, applyEdits(c.text, f.edits), c.encoding, c.line_ending);
      await app.reloadFiles([f.path]);
    }
  }
}

/** Show the quick fixes at the cursor (Alt Enter / Ctrl . / the bulb): asked now, so the list is never older than the text. */
export async function openQuickFix(view: EditorView, path: string, known?: CodeAction[]) {
  const head = view.state.selection.main;
  const l = view.state.doc.lineAt(head.head);
  const actions = known ?? await askHelper(view, head.head, path, () => app.api.lspCodeActions(path, l.number - 1, head.from - view.state.doc.lineAt(head.from).from, view.state.doc.lineAt(head.to).number - 1, head.to - view.state.doc.lineAt(head.to).from));
  if (!actions) return;
  if (!actions.length) { sayAt(view, head.head, t("fix.none")); return; }
  const c = view.coordsAtPos(head.head);
  navMenu.show(c?.left ?? 80, c?.bottom ?? 80, actions.map((a) => ({ label: a.title, hint: a.preferred ? "★" : undefined, run: () => applyAction(view, path, a) })));
}

class Bulb extends GutterMarker {
  toDOM() {
    const el = document.createElement("span");
    el.className = "cm-bulb";
    el.dataset.testid = "quickfix-bulb";
    el.setAttribute("role", "button");
    el.setAttribute("aria-label", t("cmd.editor.quickFix"));
    el.innerHTML = '<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 12h4M6.5 14h3M8 2a4 4 0 0 0-2.4 7.2c.3.3.4.6.4.8V11h4v-1c0-.2.1-.5.4-.8A4 4 0 0 0 8 2Z"/></svg>';
    return el;
  }
}
const bulb = new Bulb();

/** A light bulb in the gutter on the cursor's line when the helper has a fix for a problem there. */
export function quickFix(path: string): Extension {
  const plugin = ViewPlugin.fromClass(class {
    timer: ReturnType<typeof setTimeout> | undefined;
    seq = 0;
    constructor(readonly view: EditorView) {}
    update(u: ViewUpdate) {
      if (!u.selectionSet && !u.docChanged) return;
      clearTimeout(this.timer);
      this.timer = setTimeout(() => void this.look(), 450);
    }
    async look() {
      const v = this.view;
      const l = v.state.doc.lineAt(v.state.selection.main.head);
      const here = lsp.forFile(path).some((p) => p.line === l.number - 1);
      if (!here || blockedWords(path)) { if (v.state.field(bulbField)) v.dispatch({ effects: setBulb.of(null) }); return; }
      const seq = ++this.seq;
      try {
        await app.api.lspSync(path, v.state.doc.toString());
        const actions = await app.api.lspCodeActions(path, l.number - 1, 0, l.number - 1, l.length);
        if (seq !== this.seq) return;
        v.dispatch({ effects: setBulb.of(actions.length ? { line: l.number, actions } : null) });
      } catch { /* the bulb is a hint: no answer, no bulb */ }
    }
    destroy() { clearTimeout(this.timer); }
  });
  return [
    bulbField, plugin,
    gutter({
      class: "cm-bulb-gutter",
      markers: (v) => {
        const b = v.state.field(bulbField);
        return b && b.line <= v.state.doc.lines ? RangeSet.of([bulb.range(v.state.doc.line(b.line).from)]) : RangeSet.empty;
      },
      initialSpacer: () => bulb,
      domEventHandlers: { mousedown: (view, block, e) => { e.preventDefault(); const b = view.state.field(bulbField); void openQuickFix(view, path, b?.actions); return true; } },
    }),
  ];
}
