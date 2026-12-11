import { Prec, StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, WidgetType, keymap as cmKeymap } from "@codemirror/view";
import { app } from "./state.svelte";
import { langOf } from "./files";

/** AI ghost text (lane L6): faint text after the cursor, asked from Hana Harness 300 ms after typing stops. Tab accepts, Esc dismisses,
 *  any other change drops it. The list popup does not stop it: Enter takes the list, Tab takes the faint text. Nothing runs when the setting is off, for a language switched off, or while Harness is not running. */
const DEBOUNCE_MS = 300;

type Ghost = { pos: number; text: string } | null;
const setGhost = StateEffect.define<Ghost>();

class GhostWidget extends WidgetType {
  constructor(readonly text: string) { super(); }
  eq(o: GhostWidget) { return o.text === this.text; }
  toDOM() { const s = document.createElement("span"); s.className = "cm-ghost"; s.textContent = this.text; s.setAttribute("data-testid", "ghost-text"); return s; }
  ignoreEvent() { return true; }
}

export const ghostField = StateField.define<Ghost>({
  create: () => null,
  update(v, tr) {
    for (const e of tr.effects) if (e.is(setGhost)) return e.value;
    return tr.docChanged || tr.selection ? null : v;
  },
  provide: (f) => EditorView.decorations.from(f, (g) => (g ? Decoration.set([Decoration.widget({ widget: new GhostWidget(g.text), side: 1 }).range(g.pos)]) : Decoration.none)),
});

function enabled(path: string): boolean {
  const s = app.settings;
  return !!s.ai_completion && app.harnessRunning && !s.ai_completion_off_languages.includes(langOf(path));
}

let counter = 0;

function asker(path: string) {
  return ViewPlugin.fromClass(class {
    timer: ReturnType<typeof setTimeout> | undefined;
    current: string | null = null;
    update(u: import("@codemirror/view").ViewUpdate) {
      if (!u.docChanged) return;
      this.cancel();
      const typed = u.transactions.some((tr) => tr.isUserEvent("input.type"));
      if (!typed || !enabled(path)) return;
      const view = u.view;
      this.timer = setTimeout(() => void this.ask(view), DEBOUNCE_MS);
    }
    cancel() {
      if (this.timer) clearTimeout(this.timer);
      this.timer = undefined;
      if (this.current) { void app.api.aiChatCancel(this.current).catch(() => {}); this.current = null; }
    }
    async ask(view: EditorView) {
      const sel = view.state.selection.main;
      if (!sel.empty) return;
      const doc = view.state.doc;
      const pos = sel.head;
      const id = `ghost-${++counter}`;
      this.current = id;
      const version = doc;
      try {
        const r = await app.api.aiComplete({ request_id: id, path, prefix: doc.sliceString(0, pos), suffix: doc.sliceString(pos) });
        if (this.current !== id) return;
        this.current = null;
        if (!r?.text || view.state.doc !== version || view.state.selection.main.head !== pos) return;
        view.dispatch({ effects: setGhost.of({ pos, text: r.text }) });
      } catch { if (this.current === id) this.current = null; }
    }
    destroy() { this.cancel(); }
  });
}

const ghostKeys = Prec.highest(cmKeymap.of([
  { key: "Tab", run: (v) => { const g = v.state.field(ghostField); if (!g) return false; v.dispatch({ changes: { from: g.pos, insert: g.text }, selection: { anchor: g.pos + g.text.length }, userEvent: "input.complete" }); return true; } },
  { key: "Escape", run: (v) => { if (!v.state.field(ghostField)) return false; v.dispatch({ effects: setGhost.of(null) }); return true; } },
]));

export function ghostText(path: string): Extension {
  return [ghostField, asker(path), ghostKeys];
}
