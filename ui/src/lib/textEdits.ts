import type { TextEdit } from "./contract";

/** Offset of a 0-based line / UTF-16 column in `text` (lines end with `\n`; a `\r` stays part of its line). A position past the end is clamped. */
export function offsetOf(text: string, line: number, col: number): number {
  let at = 0;
  for (let i = 0; i < line; i++) {
    const nl = text.indexOf("\n", at);
    if (nl < 0) return text.length;
    at = nl + 1;
  }
  const end = text.indexOf("\n", at);
  const lineEnd = end < 0 ? text.length : end;
  return Math.min(at + col, lineEnd);
}

/** Apply helper edits (positions are of the ORIGINAL text, none overlapping) to `text`. */
export function applyEdits(text: string, edits: TextEdit[]): string {
  const spans = edits.map((e) => ({ from: offsetOf(text, e.line, e.col), to: offsetOf(text, e.end_line, e.end_col), insert: e.new_text }));
  spans.sort((a, b) => b.from - a.from);
  let out = text;
  for (const s of spans) out = out.slice(0, s.from) + s.insert + out.slice(s.to);
  return out;
}

/** The changed lines of an edited file for a preview: `[line number (1-based), before, after]` of every original line an edit touches. */
export function changedLines(text: string, edits: TextEdit[], limit = 4): { line: number; before: string; after: string }[] {
  const lines = text.split("\n");
  const seen = new Set<number>();
  const out: { line: number; before: string; after: string }[] = [];
  for (const e of [...edits].sort((a, b) => a.line - b.line || a.col - b.col)) {
    if (seen.has(e.line) || out.length >= limit) continue;
    seen.add(e.line);
    const mine = edits.filter((x) => x.line === e.line && x.end_line === e.line);
    const before = lines[e.line] ?? "";
    const after = applyEdits(before, mine.map((x) => ({ ...x, line: 0, end_line: 0 })));
    out.push({ line: e.line + 1, before: before.replace(/\r$/, ""), after: after.replace(/\r$/, "") });
  }
  return out;
}
