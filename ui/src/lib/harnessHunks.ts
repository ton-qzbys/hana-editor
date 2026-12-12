import { Prec, StateEffect, StateField, type EditorState, type Extension, type Range } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, keymap as cmKeymap, type DecorationSet } from "@codemirror/view";
import type { HarnessHunk } from "./contract";
import { edits } from "./harnessEdits.svelte";
import { t } from "./i18n";
import { baseName } from "./files";

/** Harness hunks drawn in the code area (lane L6, picture 6): the lines Harness added are green (a green mark in the left edge), the lines
 *  it removed sit above them as a red block (no strikethrough) with รับ / ไม่รับ / ถามว่าทำไม at the hunk's first line.
 *  Ctrl Enter / Ctrl Backspace act on the hunk under the cursor. */
export const setHunks = StateEffect.define<HarnessHunk[]>();

class HunkBlock extends WidgetType {
  constructor(readonly h: HarnessHunk, readonly label: string) { super(); }
  eq(o: HunkBlock) { return o.h.id === this.h.id && o.h.hunk.lines.length === this.h.hunk.lines.length; }
  toDOM() {
    const wrap = document.createElement("div");
    wrap.className = "cm-hunk-block";
    wrap.setAttribute("data-testid", "inline-hunk");
    for (const l of this.h.hunk.lines.filter((x) => x.kind === "remove")) {
      const row = document.createElement("div");
      row.className = "cm-hunk-removed";
      row.textContent = l.text === "" ? " " : l.text;
      wrap.appendChild(row);
    }
    const bar = document.createElement("div");
    bar.className = "cm-hunk-actions";
    const mk = (text: string, id: string, kbd: string | null, run: () => void) => {
      const b = document.createElement("button");
      b.type = "button";
      b.setAttribute("data-testid", id);
      b.textContent = text;
      if (kbd) { const k = document.createElement("kbd"); k.textContent = kbd; b.appendChild(k); }
      b.addEventListener("mousedown", (e) => e.preventDefault());
      b.addEventListener("click", run);
      bar.appendChild(b);
    };
    mk(t("edits.accept"), "inline-accept", "Ctrl Enter", () => void edits.decide(this.h, true));
    mk(t("edits.reject"), "inline-reject", "Ctrl Backspace", () => void edits.decide(this.h, false));
    mk(t("edits.why"), "inline-why", null, () => edits.askWhy(this.h, t("edits.whyDraft", { file: baseName(this.h.path) })));
    wrap.appendChild(bar);
    return wrap;
  }
  ignoreEvent() { return true; }
}

const addedLine = Decoration.line({ class: "cm-hunk-add" });

/** Where a hunk sits in this text: its first line, and how many added lines match what is there (the lines from the first that still read as Harness wrote them; 0 = none). */
export function place(state: EditorState, h: HarnessHunk): { first: number; count: number } {
  const added = h.hunk.lines.filter((l) => l.kind === "add").map((l) => l.text);
  // a real hunk starts with context lines: its new_start is the first of them, the changed lines follow
  const lead = h.hunk.lines.findIndex((l) => l.kind !== "context");
  const first = Math.min(Math.max(1, h.hunk.new_start + Math.max(0, lead)), state.doc.lines);
  let count = 0;
  for (let i = 0; i < added.length && first + i <= state.doc.lines; i++) {
    if (state.doc.line(first + i).text === added[i]) count++;
    else break;
  }
  return { first, count };
}

function build(state: EditorState, hunks: HarnessHunk[]): DecorationSet {
  const out: Range<Decoration>[] = [];
  for (const h of hunks) {
    const { first, count } = place(state, h);
    const line = state.doc.line(first);
    out.push(Decoration.widget({ widget: new HunkBlock(h, h.id), block: true, side: -1 }).range(line.from));
    for (let i = 0; i < count; i++) out.push(addedLine.range(state.doc.line(first + i).from));
  }
  return Decoration.set(out, true);
}

export const hunkField = StateField.define<{ hunks: HarnessHunk[]; deco: DecorationSet }>({
  create: () => ({ hunks: [], deco: Decoration.none }),
  update(v, tr) {
    for (const e of tr.effects) if (e.is(setHunks)) return { hunks: e.value, deco: build(tr.state, e.value) };
    return tr.docChanged ? { hunks: v.hunks, deco: build(tr.state, v.hunks) } : v;
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.deco),
});

function hunkAtCursor(state: EditorState): HarnessHunk | null {
  const line = state.doc.lineAt(state.selection.main.head).number;
  for (const h of state.field(hunkField).hunks) {
    const { first, count } = place(state, h);
    if (line >= first && line <= first + Math.max(0, count - 1)) return h;
  }
  return null;
}

const hunkKeys = Prec.highest(cmKeymap.of([
  { key: "Mod-Enter", run: (v) => { const h = hunkAtCursor(v.state); if (!h) return false; void edits.decide(h, true); return true; } },
  { key: "Mod-Backspace", run: (v) => { const h = hunkAtCursor(v.state); if (!h) return false; void edits.decide(h, false); return true; } },
]));

export function harnessHunks(): Extension { return [hunkField, hunkKeys]; }
