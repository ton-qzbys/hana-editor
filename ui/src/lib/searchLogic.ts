import type { TextHit } from "./contract";

/** Pure helpers of the search screens (L2), so a vitest covers them. */

/** `text` cut into pieces with the matched character positions marked (Ctrl P highlights the letters that matched). */
export function highlightParts(text: string, matched: number[], offset = 0): { text: string; hit: boolean }[] {
  const set = new Set(matched.map((m) => m - offset));
  const out: { text: string; hit: boolean }[] = [];
  let i = 0;
  for (const ch of text) {
    const hit = set.has(i);
    const last = out[out.length - 1];
    if (last && last.hit === hit) last.text += ch; else out.push({ text: ch, hit });
    i += ch.length;
  }
  return out;
}

export interface FileGroup { path: string; hits: TextHit[] }
/** Text hits grouped by file, files in the order the core sent them. */
export function groupByFile(hits: TextHit[]): FileGroup[] {
  const groups: FileGroup[] = [];
  for (const h of hits) {
    const g = groups[groups.length - 1];
    if (g && g.path === h.path) g.hits.push(h); else groups.push({ path: h.path, hits: [h] });
  }
  return groups;
}

/** A hit line without its indent, and where the match starts in what is shown (`col` counts the whole line, 1-based, UTF-16 units). */
export function trimHit(h: TextHit): { text: string; from: number } {
  const lead = h.text.length - h.text.trimStart().length;
  return { text: h.text.trimStart(), from: Math.max(0, h.col - 1 - lead) };
}

/** The directory part of a project path ("" for a file at the top). */
export const folderOf = (path: string): string => path.split("/").slice(0, -1).join("/");

/** How many characters the match at `start` (0-based, in `text`) covers: the typed text, or what the regular expression takes there. */
export function matchLength(text: string, start: number, q: { query: string; regex: boolean; matchCase: boolean }): number {
  if (!q.regex) return q.query.length;
  try {
    const re = new RegExp(q.query, q.matchCase ? "uy" : "iuy");
    re.lastIndex = start;
    return re.exec(text)?.[0].length ?? 0;
  } catch { return 0; }
}

/** A result line cut into plain and matched pieces. `from` is where the match starts in `text` (what `trimHit` gives). Long lines start a little before the match so it stays in view. */
export function hitParts(text: string, from: number, _h: TextHit, q: { query: string; regex: boolean; matchCase: boolean }): { text: string; hit: boolean }[] {
  const len = matchLength(text, from, q);
  const cut = from > 15 ? from - 12 : 0;
  const lead = cut ? "…" : "";
  const a = text.slice(cut, from), m = text.slice(from, from + len), b = text.slice(from + len);
  return [{ text: lead + a, hit: false }, ...(m ? [{ text: m, hit: true }] : []), { text: b, hit: false }].filter((p) => p.text);
}
