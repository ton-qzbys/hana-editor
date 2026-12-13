import { StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, WidgetType, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import type { DocSymbol } from "../contract";
import { app } from "../state.svelte";
import { t } from "../i18n";
import { blockedWords } from "./reason";
import { findUsagesAt } from "./actions";

export interface LensExtra { label: string; run: () => void }
export interface LensHost {
  /** False in light mode: a feature that is off does no work. */
  enabled(): boolean;
  /** Run / Test links the app knows how to start for this symbol. */
  extras(sym: DocSymbol): LensExtra[];
}
interface LensItem { sym: DocSymbol; count: number | null; extras: LensExtra[]; path: string }

/** Hand the file's symbols to the code lens of this view. */
export const lensSymbols = StateEffect.define<DocSymbol[]>();
const lensItems = StateEffect.define<LensItem[]>();

const LENS_KINDS = new Set(["class", "interface", "enum", "method", "function", "constructor"]);
const FRESH_MS = 30_000;

class LensWidget extends WidgetType {
  constructor(readonly item: LensItem) { super(); }
  eq(o: LensWidget) {
    return o.item.sym.start_line === this.item.sym.start_line && o.item.sym.name === this.item.sym.name && o.item.count === this.item.count
      && o.item.extras.map((e) => e.label).join() === this.item.extras.map((e) => e.label).join();
  }
  ignoreEvent() { return true; }
  toDOM() {
    const { sym, count, extras, path } = this.item;
    const root = document.createElement("div");
    root.className = "cm-lens";
    root.dataset.testid = "code-lens";
    const use = document.createElement("button");
    use.type = "button";
    use.dataset.testid = "lens-usages";
    use.textContent = count === null ? "…" : count === 0 ? t("lens.none") : t("lens.usages", { n: count });
    use.onmousedown = (e) => e.preventDefault();
    use.onclick = () => {
      const view = EditorView.findFromDOM(root);
      if (!view) return;
      const l = view.state.doc.line(Math.min(view.state.doc.lines, sym.line + 1));
      void findUsagesAt(view, l.from + sym.col, path);
    };
    root.append(use);
    for (const x of extras) {
      const b = document.createElement("button");
      b.type = "button";
      b.dataset.testid = "lens-extra";
      b.textContent = x.label;
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = x.run;
      root.append(" · ", b);
    }
    return root;
  }
}

const lensField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(v, tr) {
    v = v.map(tr.changes);
    for (const e of tr.effects) {
      if (e.is(lensItems)) {
        const doc = tr.state.doc;
        v = Decoration.set(e.value.filter((i) => i.sym.start_line < doc.lines).map((i) => Decoration.widget({ widget: new LensWidget(i), block: true, side: -1 }).range(doc.line(i.sym.start_line + 1).from)), true);
      }
    }
    return v;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/** "3 usages · Run · Test" above each class and method: the count is asked from the helper only for a symbol that is on screen (one at a
 *  time, kept 30 s), and nothing is asked in light mode or while the helper cannot answer. */
export function codeLens(path: string, host: LensHost): Extension {
  const plugin = ViewPlugin.fromClass(class {
    syms: DocSymbol[] = [];
    counts = new Map<string, { n: number; at: number }>();
    busy = false;
    timer: ReturnType<typeof setTimeout> | undefined;
    constructor(readonly view: EditorView) {}
    key(s: DocSymbol) { return `${s.depth}:${s.name}:${s.col}`; }
    update(u: ViewUpdate) {
      for (const tr of u.transactions) for (const e of tr.effects) if (e.is(lensSymbols)) { this.syms = e.value.filter((s) => LENS_KINDS.has(s.kind) && s.depth <= 2); this.later(); }
      if (u.viewportChanged) this.later();
    }
    later() { clearTimeout(this.timer); this.timer = setTimeout(() => { this.render(); void this.fetch(); }, 120); }
    render() {
      const items: LensItem[] = host.enabled() ? this.syms.map((sym) => ({ sym, count: this.counts.get(this.key(sym))?.n ?? null, extras: host.extras(sym), path })) : [];
      this.view.dispatch({ effects: lensItems.of(items) });
    }
    visible(s: DocSymbol): boolean {
      const doc = this.view.state.doc;
      if (s.start_line >= doc.lines) return false;
      const from = doc.line(s.start_line + 1).from;
      return this.view.visibleRanges.some((r) => from >= r.from && from <= r.to);
    }
    async fetch() {
      if (this.busy || !host.enabled() || blockedWords(path)) return;
      const now = Date.now();
      const todo = this.syms.filter((s) => this.visible(s) && (this.counts.get(this.key(s))?.at ?? 0) + FRESH_MS < now);
      if (!todo.length) return;
      this.busy = true;
      try {
        await app.api.lspSync(path, this.view.state.doc.toString()).catch(() => {});
        for (const s of todo.slice(0, 8)) {
          const r = await app.api.lspReferences(path, s.line, s.col).catch(() => null);
          if (r) this.counts.set(this.key(s), { n: r.length, at: Date.now() });
          this.render();
        }
      } finally { this.busy = false; }
    }
    destroy() { clearTimeout(this.timer); }
  });
  return [lensField, plugin];
}
