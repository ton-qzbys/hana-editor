import { gutter, GutterMarker, EditorView, Decoration, WidgetType, ViewPlugin, hoverTooltip, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { StateEffect, RangeSetBuilder, type Extension } from "@codemirror/state";
import type { DebugBreakpoint, DebugVariable } from "./contract";

/** Dispatched when the breakpoints or the paused spot changed, so the gutter, the line and the values draw again. */
export const debugChanged = StateEffect.define<null>();

export interface DebugSource {
  bps(): DebugBreakpoint[];
  /** The 1-based line the program is stopped at in this file, or null. */
  pausedLine(): number | null;
  /** The variables of the selected frame (for the values after a line). */
  locals(): DebugVariable[];
  toggle(line: number): void;
  /** Right click on the gutter: open the Breakpoint box at this screen spot. */
  edit(line: number, x: number, y: number): void;
  /** The value of an expression while stopped, or null. */
  hover(expr: string): Promise<string | null>;
  label(kind: "add" | "remove" | "cond" | "log" | "paused", line: number): string;
  pausedWord: string;
}

class Dot extends GutterMarker {
  constructor(readonly kind: string, readonly label: string) { super(); }
  eq(o: Dot) { return o.kind === this.kind && o.label === this.label; }
  toDOM() {
    const el = document.createElement("span");
    el.className = `cm-bp ${this.kind}`;
    el.setAttribute("aria-label", this.label);
    el.dataset.testid = this.kind === "paused" ? "debug-arrow" : "breakpoint";
    return el;
  }
}

/** Every line gets a (blank) cell, so the faint dot of a hover can be drawn on a line that has no Breakpoint yet. */
class Blank extends GutterMarker {
  eq(o: GutterMarker) { return o instanceof Blank; }
  toDOM() { return document.createElement("span"); }
}
const BLANK = new Blank();

class Inline extends WidgetType {
  constructor(readonly text: string) { super(); }
  eq(o: Inline) { return o.text === this.text; }
  toDOM() {
    const el = document.createElement("span");
    el.className = "cm-debug-inline";
    el.textContent = this.text;
    el.dataset.testid = "debug-inline";
    return el;
  }
  ignoreEvent() { return true; }
}

const short = (v: string) => (v.length > 48 ? `${v.slice(0, 47)}…` : v);
const METHOD = /^\s*(?:(?:public|private|protected|static|final|synchronized|async|export|function)\s+)+[\w<>\[\],.? ]*\(|^\s*(?:async\s+)?function\b|=>\s*\{\s*$/;

/** Where to write the value of each variable: after the last line (from the top of the method down to the stopped line) that sets it. */
export function inlineValues(lines: string[], paused: number, locals: DebugVariable[]): Map<number, string[]> {
  const out = new Map<number, string[]>();
  const known = new Map(locals.map((v) => [v.name, v.value]));
  let from = Math.max(1, paused - 40);
  for (let i = paused - 1; i >= from; i--) if (METHOD.test(lines[i - 1] ?? "")) { from = i + 1; break; }
  const last = new Map<string, number>();
  for (let i = from; i <= paused; i++) {
    const m = /^\s*(?:(?:final|var|let|const|[A-Z][\w<>\[\],.? ]*)\s+)?([A-Za-z_$][\w$]*)\s*=(?!=)/.exec(lines[i - 1] ?? "");
    if (m && known.has(m[1])) last.set(m[1], i);
  }
  for (const [name, line] of last) out.set(line, [...(out.get(line) ?? []), `${name} = ${short(known.get(name)!)}`]);
  return out;
}

/** B5: the Breakpoint gutter (click = set / remove, right click = condition or log message), the stopped line, the values after
 *  the lines, and the value of a name under the mouse while stopped. */
export function debugGutter(src: DebugSource): Extension {
  const marks = gutter({
    class: "cm-bp-gutter",
    lineMarker(view, line) {
      const n = view.state.doc.lineAt(line.from).number;
      const bp = src.bps().find((b) => b.line === n);
      if (bp) {
        const kind = bp.verified === false ? "unverified" : bp.log_message ? "log" : bp.condition ? "cond" : "set";
        return new Dot(kind, src.label(kind === "log" ? "log" : kind === "cond" ? "cond" : "remove", n));
      }
      return src.pausedLine() === n ? new Dot("paused", src.pausedWord) : BLANK;
    },
    lineMarkerChange: (u) => u.transactions.some((tr) => tr.effects.some((e) => e.is(debugChanged))),
    domEventHandlers: {
      mousedown(view, line, e) {
        if ((e as MouseEvent).button !== 0) return false;
        src.toggle(view.state.doc.lineAt(line.from).number);
        return true;
      },
      contextmenu(view, line, e) {
        const ev = e as MouseEvent;
        ev.preventDefault();
        src.edit(view.state.doc.lineAt(line.from).number, ev.clientX, ev.clientY);
        return true;
      },
    },
  });
  const paint = ViewPlugin.fromClass(class {
    decorations: DecorationSet;
    constructor(view: EditorView) { this.decorations = this.build(view); }
    update(u: ViewUpdate) { if (u.docChanged || u.transactions.some((tr) => tr.effects.some((e) => e.is(debugChanged)))) this.decorations = this.build(u.view); }
    build(view: EditorView): DecorationSet {
      const b = new RangeSetBuilder<Decoration>();
      const paused = src.pausedLine();
      const doc = view.state.doc;
      if (!paused || paused > doc.lines) return b.finish();
      const values = inlineValues(doc.toString().split("\n"), paused, src.locals());
      for (let n = 1; n <= paused; n++) {
        const line = doc.line(n);
        if (n === paused) b.add(line.from, line.from, Decoration.line({ class: "cm-debug-line", attributes: { "data-testid": "debug-line" } }));
        const v = values.get(n);
        if (v) b.add(line.to, line.to, Decoration.widget({ widget: new Inline(`  ${v.join("   ")}`), side: 1 }));
      }
      return b.finish();
    }
  }, { decorations: (v) => v.decorations });
  const hover = hoverTooltip(async (view, pos) => {
    if (src.pausedLine() == null) return null;
    const line = view.state.doc.lineAt(pos);
    const re = /[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*/g;
    let word: { from: number; to: number; text: string } | null = null;
    for (const m of line.text.matchAll(re)) {
      const from = line.from + m.index!;
      if (pos >= from && pos <= from + m[0].length) { word = { from, to: from + m[0].length, text: m[0] }; break; }
    }
    if (!word) return null;
    const value = await src.hover(word.text);
    if (value == null) return null;
    return {
      pos: word.from, end: word.to, above: true,
      create() { const dom = document.createElement("div"); dom.className = "cm-debug-hover"; dom.dataset.testid = "debug-hover"; dom.textContent = `${word!.text} = ${short(value)}`; return { dom }; },
    };
  }, { hoverTime: 250 });
  return [marks, paint, hover];
}
