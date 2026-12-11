import { EditorView, gutter, GutterMarker } from "@codemirror/view";
import { StateEffect, StateField, type Extension } from "@codemirror/state";
import type { GutterMark } from "./gitMarks";

/** The git marks beside the line numbers of the normal editor: a green bar for added lines, a blue one for changed lines and a red
 *  stub where lines were removed (read from `git_diff` against HEAD by lib/git.svelte.ts). Plain bars, no words: the meaning is in the
 *  tooltip text the caller gives (`labels`). */
export const setGitMarks = StateEffect.define<Map<number, GutterMark>>();

const marksField = StateField.define<Map<number, GutterMark>>({
  create: () => new Map(),
  update(value, tr) {
    for (const e of tr.effects) if (e.is(setGitMarks)) return e.value;
    return value;
  },
});

class Bar extends GutterMarker {
  constructor(readonly kind: GutterMark, readonly label: string) { super(); }
  eq(o: Bar) { return o.kind === this.kind; }
  toDOM() {
    const d = document.createElement("span");
    d.className = `cm-git-bar cm-git-${this.kind}`;
    d.setAttribute("role", "img");
    d.setAttribute("aria-label", this.label);
    return d;
  }
}

export function gitGutter(labels: Record<GutterMark, string>): Extension {
  const bars: Record<GutterMark, Bar> = { add: new Bar("add", labels.add), mod: new Bar("mod", labels.mod), del: new Bar("del", labels.del) };
  return [
    marksField,
    gutter({
      class: "cm-git-gutter",
      lineMarker(view, line) {
        const mark = view.state.field(marksField).get(view.state.doc.lineAt(line.from).number);
        return mark ? bars[mark] : null;
      },
      lineMarkerChange: (u) => u.transactions.some((tr) => tr.effects.some((e) => e.is(setGitMarks))),
    }),
    EditorView.baseTheme({
      ".cm-git-gutter": { width: "var(--space-2)", marginLeft: "var(--space-1)" },
      ".cm-git-bar": { display: "block", width: "var(--space-1)", height: "100%", borderRadius: "var(--radius-sm)" },
      ".cm-git-add": { backgroundColor: "var(--c-gutter-add)" },
      ".cm-git-mod": { backgroundColor: "var(--c-gutter-change)" },
      ".cm-git-del": { height: "var(--space-1)", backgroundColor: "var(--c-gutter-remove)" },
    }),
  ];
}
