import { Prec, StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, WidgetType, keymap } from "@codemirror/view";
import { t } from "../i18n";

/** One place in the list of a peek. `line` and `col` are 1-based (like `app.openAt`). */
export interface PeekItem { path: string; line: number; col: number; text: string }
export interface PeekState {
  /** The offset in the open file (end of the line) the box hangs under. */
  pos: number;
  title: string;
  items: PeekItem[];
  sel: number;
}
export interface PeekHost {
  /** Text of a file as lines (an open file with its typing, else the disk), cached by the caller. */
  lines(path: string): string[] | null;
  /** Ask for the text of a file; call `refresh` when it is ready. */
  load(path: string): void;
  open(item: PeekItem): void;
  toPanel(state: PeekState): void;
}

export const openPeek = StateEffect.define<PeekState>();
export const closePeek = StateEffect.define<null>();
const selectPeek = StateEffect.define<number>();
/** A preview text arrived: draw the box again. */
export const refreshPeek = StateEffect.define<null>();

export const peekField = StateField.define<PeekState | null>({
  create: () => null,
  update(v, tr) {
    for (const e of tr.effects) {
      if (e.is(openPeek)) return e.value;
      if (e.is(closePeek)) return null;
      if (e.is(selectPeek) && v) return { ...v, sel: Math.max(0, Math.min(v.items.length - 1, e.value)) };
      if (e.is(refreshPeek) && v) return { ...v };
    }
    if (v && tr.docChanged) return null; // the lines moved: the box would hang under the wrong line
    return v;
  },
});

const PREVIEW_BEFORE = 3;
const PREVIEW_AFTER = 8;

class PeekWidget extends WidgetType {
  constructor(private s: PeekState, private host: PeekHost) { super(); }
  eq(o: PeekWidget) { return o.s.items === this.s.items && o.s.sel === this.s.sel && o.s.title === this.s.title && o.host.lines(o.s.items[o.s.sel]?.path ?? "") === this.host.lines(this.s.items[this.s.sel]?.path ?? ""); }
  ignoreEvent() { return true; }

  toDOM() {
    const { s, host } = this;
    const root = document.createElement("div");
    root.className = "cm-peek";
    root.dataset.testid = "peek";
    root.setAttribute("role", "region");
    root.setAttribute("aria-label", s.title);
    const head = document.createElement("div");
    head.className = "cm-peek-head";
    const title = document.createElement("span");
    title.className = "cm-peek-title";
    title.textContent = s.title;
    const hint = document.createElement("span");
    hint.className = "cm-peek-hint";
    hint.textContent = t("peek.keys");
    const toPanel = document.createElement("button");
    toPanel.type = "button";
    toPanel.textContent = t("peek.toPanel");
    toPanel.dataset.testid = "peek-panel";
    toPanel.onmousedown = (e) => e.preventDefault();
    toPanel.onclick = () => host.toPanel(s);
    const close = document.createElement("button");
    close.type = "button";
    close.textContent = t("peek.close");
    close.dataset.testid = "peek-close";
    close.onmousedown = (e) => e.preventDefault();
    close.onclick = () => EditorView.findFromDOM(root)?.dispatch({ effects: closePeek.of(null) });
    head.append(title, hint, toPanel, close);

    const body = document.createElement("div");
    body.className = "cm-peek-body";
    const list = document.createElement("div");
    list.className = "cm-peek-list";
    let lastPath = "";
    s.items.forEach((it, i) => {
      if (it.path !== lastPath) {
        const f = document.createElement("div");
        f.className = "cm-peek-file";
        f.textContent = it.path;
        list.append(f);
        lastPath = it.path;
      }
      const row = document.createElement("button");
      row.type = "button";
      row.className = "cm-peek-row" + (i === s.sel ? " sel" : "");
      row.dataset.testid = "peek-row";
      row.onmousedown = (e) => e.preventDefault();
      row.onclick = () => EditorView.findFromDOM(root)?.dispatch({ effects: selectPeek.of(i) });
      row.ondblclick = () => host.open(it);
      const no = document.createElement("span");
      no.className = "no";
      no.textContent = String(it.line);
      const tx = document.createElement("span");
      tx.className = "text";
      tx.textContent = it.text;
      row.append(no, tx);
      list.append(row);
    });

    const prev = document.createElement("div");
    prev.className = "cm-peek-preview";
    const cur = s.items[s.sel];
    if (cur) {
      const lines = host.lines(cur.path);
      if (!lines) { host.load(cur.path); prev.textContent = t("peek.loading"); }
      else {
        const a = Math.max(0, cur.line - 1 - PREVIEW_BEFORE);
        const b = Math.min(lines.length, cur.line + PREVIEW_AFTER);
        for (let i = a; i < b; i++) {
          const l = document.createElement("div");
          l.className = "cm-peek-line" + (i === cur.line - 1 ? " hit" : "");
          const n = document.createElement("span");
          n.className = "no";
          n.textContent = String(i + 1);
          const tx = document.createElement("span");
          tx.textContent = lines[i] || " ";
          l.append(n, tx);
          prev.append(l);
        }
      }
    }
    body.append(list, prev);
    root.append(head, body);
    queueMicrotask(() => root.querySelector(".sel")?.scrollIntoView({ block: "nearest" }));
    return root;
  }
}

/** The peek: a box under the line that holds a list of places (usages, definitions, implementations) on the left and the code of the
 *  chosen one on the right. Arrow keys choose, Enter opens, Esc closes; the cursor stays in the code. */
export function peekExtension(host: PeekHost): Extension {
  return [
    peekField,
    EditorView.decorations.from(peekField, (s) => (s ? Decoration.set([Decoration.widget({ widget: new PeekWidget(s, host), block: true, side: 1 }).range(s.pos)]) : Decoration.none)),
    Prec.highest(keymap.of([
      { key: "Escape", run: (v) => { if (!v.state.field(peekField)) return false; v.dispatch({ effects: closePeek.of(null) }); return true; } },
      { key: "ArrowDown", run: (v) => { const s = v.state.field(peekField); if (!s) return false; v.dispatch({ effects: selectPeek.of(s.sel + 1) }); return true; } },
      { key: "ArrowUp", run: (v) => { const s = v.state.field(peekField); if (!s) return false; v.dispatch({ effects: selectPeek.of(s.sel - 1) }); return true; } },
      { key: "Enter", run: (v) => { const s = v.state.field(peekField); if (!s || !s.items[s.sel]) return false; host.open(s.items[s.sel]); v.dispatch({ effects: closePeek.of(null) }); return true; } },
    ])),
  ];
}
