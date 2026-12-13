import { StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { app } from "../state.svelte";
import { blockedWords } from "./reason";
import { lineCol } from "./actions";

const setLink = StateEffect.define<{ from: number; to: number } | null>();
const linkField = StateField.define<{ from: number; to: number } | null>({
  create: () => null,
  update(v, tr) {
    for (const e of tr.effects) if (e.is(setLink)) return e.value;
    return v && tr.docChanged ? null : v;
  },
  provide: (f) => EditorView.decorations.from(f, (v) => (v ? Decoration.set([Decoration.mark({ class: "cm-nav-link" }).range(v.from, v.to)]) : Decoration.none)),
});

/** While Ctrl (⌘ on a Mac) is held, the name under the pointer is underlined as a link when the helper knows where it comes from, and
 *  a click goes there. The helper is asked only for a name the pointer rests on (80 ms), once per name and text version. */
export function ctrlLink(path: string): Extension {
  const plugin = ViewPlugin.fromClass(class {
    held = false;
    version = 0;
    cache = new Map<string, boolean>();
    timer: ReturnType<typeof setTimeout> | undefined;
    seq = 0;
    last: { x: number; y: number } | null = null;
    onKey = (e: KeyboardEvent) => this.set(e.ctrlKey || e.metaKey);
    onBlur = () => this.set(false);
    constructor(readonly view: EditorView) {
      document.addEventListener("keydown", this.onKey);
      document.addEventListener("keyup", this.onKey);
      window.addEventListener("blur", this.onBlur);
    }
    set(on: boolean) {
      if (on === this.held) return;
      this.held = on;
      this.view.dom.classList.toggle("cm-ctrl-held", on);
      if (!on) { this.clear(); return; }
      if (this.last) this.probe(this.last.x, this.last.y);
    }
    clear() {
      clearTimeout(this.timer);
      this.seq++;
      if (this.view.state.field(linkField)) this.view.dispatch({ effects: setLink.of(null) });
    }
    probe(x: number, y: number) {
      clearTimeout(this.timer);
      this.timer = setTimeout(() => void this.ask(x, y), 80);
    }
    async ask(x: number, y: number) {
      const v = this.view;
      const pos = v.posAtCoords({ x, y }, false);
      const w = pos == null ? null : v.state.wordAt(pos);
      const cur = v.state.field(linkField);
      if (!w || pos == null || blockedWords(path)) { if (cur) v.dispatch({ effects: setLink.of(null) }); return; }
      if (cur && cur.from === w.from && cur.to === w.to) return;
      const key = `${this.version}:${w.from}`;
      let ok = this.cache.get(key);
      if (ok === undefined) {
        const seq = ++this.seq;
        const { line, col } = lineCol(v, pos);
        try {
          await app.api.lspSync(path, v.state.doc.toString());
          ok = (await app.api.lspDefinition(path, line, col)).length > 0;
        } catch { ok = false; }
        this.cache.set(key, ok);
        if (seq !== this.seq || !this.held) return;
      }
      v.dispatch({ effects: setLink.of(ok ? { from: w.from, to: w.to } : null) });
    }
    update(u: ViewUpdate) { if (u.docChanged) { this.version++; this.cache.clear(); } }
    destroy() {
      document.removeEventListener("keydown", this.onKey);
      document.removeEventListener("keyup", this.onKey);
      window.removeEventListener("blur", this.onBlur);
      clearTimeout(this.timer);
    }
  }, {
    eventHandlers: {
      mousemove(e) { this.last = { x: e.clientX, y: e.clientY }; if (e.ctrlKey || e.metaKey) { this.held = true; this.view.dom.classList.add("cm-ctrl-held"); this.probe(e.clientX, e.clientY); } },
      mouseleave() { this.last = null; this.clear(); },
    },
  });
  return [linkField, plugin];
}
