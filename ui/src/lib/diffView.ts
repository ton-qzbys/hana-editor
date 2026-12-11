import { Decoration, EditorView, gutter, GutterMarker, type DecorationSet } from "@codemirror/view";
import { RangeSetBuilder, StateField, type Extension } from "@codemirror/state";
import type { DiffKind } from "./diffDoc";

/** The code area for a diff tab: the document is the diff itself (lib/diffDoc.ts), so each line gets its look from its kind. Removed
 *  lines have a red background, added lines a green one; neither is struck through. The gutter shows the new file's line numbers (a
 *  removed line has none). */
class Num extends GutterMarker {
  constructor(readonly n: number | null) { super(); }
  eq(o: Num) { return o.n === this.n; }
  toDOM() { return document.createTextNode(this.n === null ? "" : String(this.n)); }
}

export function diffExtensions(kinds: DiffKind[], numbers: (number | null)[]): Extension {
  const deco = (k: DiffKind) => Decoration.line({ class: `cm-diff-${k}` });
  const lines = { add: deco("add"), remove: deco("remove"), context: deco("context"), gap: deco("gap") };
  const field = StateField.define<DecorationSet>({
    create(state) {
      const b = new RangeSetBuilder<Decoration>();
      for (let i = 1; i <= state.doc.lines; i++) {
        const k = kinds[i - 1] ?? "context";
        if (k !== "context") b.add(state.doc.line(i).from, state.doc.line(i).from, lines[k]);
      }
      return b.finish();
    },
    update: (v) => v,
    provide: (f) => EditorView.decorations.from(f),
  });
  return [
    field,
    gutter({
      class: "cm-lineNumbers cm-diff-numbers",
      lineMarker: (view, line) => new Num(numbers[view.state.doc.lineAt(line.from).number - 1] ?? null),
      initialSpacer: () => new Num(99999),
    }),
    EditorView.baseTheme({
      ".cm-diff-numbers .cm-gutterElement": { padding: "0 var(--space-3) 0 var(--space-4)", minWidth: "var(--w-line-gutter)", textAlign: "right" },
      ".cm-diff-add": { backgroundColor: "var(--c-diff-add)" },
      ".cm-diff-remove": { backgroundColor: "var(--c-diff-remove)" },
      ".cm-diff-gap": { color: "var(--c-text-faint)", textAlign: "center" },
    }),
  ];
}
