import type { DiffHunk } from "./contract";

/** One document line of a diff view: what the line is, and the line number to show (null for a removed line and for a gap). */
export type DiffKind = "add" | "remove" | "context" | "gap";
export interface DiffDoc { text: string; kinds: DiffKind[]; numbers: (number | null)[] }

/** A file's diff as one document for the code area: every hunk's lines in order, a `gap` line between hunks. Removed lines stay in the
 *  text (drawn with a red background, never struck through), added ones are green; numbers are the new file's line numbers. */
export function diffDocument(hunks: DiffHunk[], gap = "· · ·"): DiffDoc {
  const lines: string[] = [];
  const kinds: DiffKind[] = [];
  const numbers: (number | null)[] = [];
  hunks.forEach((h, i) => {
    if (i > 0) { lines.push(gap); kinds.push("gap"); numbers.push(null); }
    let n = h.new_start;
    for (const l of h.lines) {
      lines.push(l.text);
      kinds.push(l.kind as DiffKind);
      if (l.kind === "remove") numbers.push(null);
      else numbers.push(n++);
    }
  });
  return { text: lines.join("\n"), kinds, numbers };
}
