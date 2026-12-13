import type { DocSymbol } from "../contract";
import { app } from "../state.svelte";
import { helperOf } from "../lsp.svelte";
import { blockedWords } from "./reason";

/** The symbols of the file in front (classes, methods…): behind the breadcrumbs, the sticky headers and the code lens. Asked from the
 *  helper 0.7 s after typing stops, and only when the helper can answer (it is never started just for this). */
class Symbols {
  path = $state("");
  list = $state<DocSymbol[]>([]);
  private timer: ReturnType<typeof setTimeout> | undefined;
  private seq = 0;
  private text = "";

  clear() { clearTimeout(this.timer); this.seq++; this.path = ""; this.list = []; this.text = ""; }

  /** Ask again soon for `path` with its text as typed. */
  schedule(path: string, text: string) {
    clearTimeout(this.timer);
    if (!helperOf(path) || blockedWords(path)) { if (this.path !== path) this.list = []; this.path = path; return; }
    if (path === this.path && text === this.text && this.list.length) return;
    this.timer = setTimeout(() => void this.ask(path, text), this.path === path ? 700 : 150);
  }

  private async ask(path: string, text: string) {
    const seq = ++this.seq;
    try {
      await app.api.lspSync(path, text);
      const list = await app.api.lspSymbols(path);
      if (seq !== this.seq) return;
      this.path = path; this.text = text; this.list = list;
    } catch { if (seq === this.seq) { this.path = path; this.list = []; } }
  }

  /** The symbols that hold a 0-based line, outermost first. */
  chainAt(line: number): DocSymbol[] {
    return this.list.filter((s) => s.start_line <= line && line <= s.end_line).sort((a, b) => a.depth - b.depth);
  }
  /** The symbols next to `s`: same depth inside the same parent. */
  siblings(s: DocSymbol): DocSymbol[] {
    const i = this.list.indexOf(s);
    let from = 0, to = this.list.length;
    for (let j = i - 1; j >= 0; j--) if (this.list[j].depth < s.depth) { from = j + 1; break; }
    for (let j = i + 1; j < this.list.length; j++) if (this.list[j].depth < s.depth) { to = j; break; }
    return this.list.slice(from, to).filter((x) => x.depth === s.depth);
  }
}
export const symbols = new Symbols();
