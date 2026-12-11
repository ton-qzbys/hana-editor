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
