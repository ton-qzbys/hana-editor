import { gutter, GutterMarker, EditorView } from "@codemirror/view";
import { StateEffect, type Extension } from "@codemirror/state";

/** Dispatched when the test results changed, so the gutter draws again. */
export const testsChanged = StateEffect.define<null>();

export interface TestSpot { line: number; cls: string; method?: string }

/** Where the run marks go in a Java test file: the class line and the line of each `@Test` method (`void name(`). */
export function findTests(text: string): TestSpot[] {
  const lines = text.split("\n");
  const pkg = /^\s*package\s+([\w.]+)\s*;/m.exec(text)?.[1] ?? "";
  const out: TestSpot[] = [];
  let cls = "";
  let pending = false;
  lines.forEach((l, i) => {
    const c = /^\s*(?:public\s+|abstract\s+|final\s+)*class\s+(\w+)/.exec(l);
    if (c && !cls) { cls = pkg ? `${pkg}.${c[1]}` : c[1]; out.push({ line: i + 1, cls }); return; }
    if (/^\s*@(?:Test|ParameterizedTest|RepeatedTest|TestFactory)\b/.test(l)) pending = true;
    const m = pending ? /\bvoid\s+(\w+)\s*\(/.exec(l) : null;
    if (m && cls) { out.push({ line: i + 1, cls, method: m[1] }); pending = false; }
  });
  return out;
}

export const isTestFile = (path: string): boolean => /(^|\/)src\/test\/.+\.java$/.test(path) || /Tests?\.java$/.test(path);

class Mark extends GutterMarker {
  constructor(readonly kind: string, readonly label: string, readonly cls = "", readonly method = "") { super(); }
  eq(o: Mark) { return o.kind === this.kind && o.label === this.label && o.cls === this.cls && o.method === this.method; }
  toDOM() {
    const el = document.createElement("span");
    el.className = `cm-test-mark ${this.kind}`;
    el.textContent = this.kind === "passed" ? "✓" : this.kind === "failed" ? "✕" : "▷";
    el.setAttribute("aria-label", this.label);
    el.dataset.testid = "test-mark";
    el.dataset.cls = this.cls; // the right-click menu (Debug this test) reads what the mark runs
    el.dataset.method = this.method;
    return el;
  }
}

/** The run gutter of a test file. `status` tells the last result, `onRun` starts a class or a method, `labels` are the words (Thai or English). */
export function testGutter(opts: { status: (cls: string, method?: string) => "passed" | "failed" | "skipped" | null; onRun: (cls: string, method?: string) => void; label: (spot: TestSpot) => string }): Extension {
  const spotsOf = (view: EditorView) => findTests(view.state.doc.toString());
  return gutter({
    class: "cm-test-gutter",
    lineMarker(view, line) {
      const n = view.state.doc.lineAt(line.from).number;
      const spot = spotsOf(view).find((s) => s.line === n);
      if (!spot) return null;
      const st = opts.status(spot.cls, spot.method);
      return new Mark(st === "passed" || st === "failed" ? st : "run", opts.label(spot), spot.cls, spot.method ?? "");
    },
    lineMarkerChange: (u) => u.transactions.some((tr) => tr.effects.some((e) => e.is(testsChanged))) || u.docChanged,
    domEventHandlers: {
      mousedown(view, line) {
        const n = view.state.doc.lineAt(line.from).number;
        const spot = spotsOf(view).find((s) => s.line === n);
        if (!spot) return false;
        opts.onRun(spot.cls, spot.method);
        return true;
      },
    },
  });
}
