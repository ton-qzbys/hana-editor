import type { DiffHunk } from "./contract";

/** What the gutter of the normal editor shows for a line of the file as it is now: "add" (new), "mod" (changed) or "del" (lines were
 *  removed just above this one). Keys are 1-based line numbers. */
export type GutterMark = "add" | "mod" | "del";

export function gutterMarks(hunks: DiffHunk[]): Map<number, GutterMark> {
  const out = new Map<number, GutterMark>();
  for (const h of hunks) {
    let n = h.new_start;
    let removed = 0;
    for (const l of h.lines) {
      if (l.kind === "remove") { removed++; continue; }
      if (l.kind === "add") { out.set(n, removed > 0 ? "mod" : "add"); if (removed > 0) removed--; n++; continue; }
      // a context line ends a run: leftover removals sit just above it
      if (removed > 0) out.set(n, "del");
      removed = 0;
      n++;
    }
    if (removed > 0) out.set(Math.max(1, n - 1), "del");
  }
  return out;
}
