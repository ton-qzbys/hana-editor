import type { GraphCommit } from "./contract";

/** One line piece in a graph row. `y` is 0 (top edge of the row), 0.5 (the commit dot) or 1 (bottom edge); `x` is a lane number. */
export interface GraphSeg { x1: number; y1: 0 | 0.5 | 1; x2: number; y2: 0 | 0.5 | 1; color: number }
export interface GraphRow { commit: GraphCommit; lane: number; color: number; segs: GraphSeg[] }
export interface GraphLayout { rows: GraphRow[]; lanes: number }

export const GRAPH_COLORS = 6;

/** Lays the commits (newest first, children before parents: `git log --topo-order`) out in lanes. A branch keeps its lane and its
 *  colour from its tip down to where it joins; a merge draws a line from the merge commit to its second parent's lane. Pure and
 *  quick (one pass), so 10,000 commits are fine. */
export function layoutGraph(commits: GraphCommit[]): GraphLayout {
  const rows: GraphRow[] = [];
  // lane → the commit id this lane is waiting for, and the colour of the lane
  let lanes: (string | null)[] = [];
  const colors: number[] = [];
  let nextColor = 0;
  let width = 0;
  const free = (): number => {
    const i = lanes.indexOf(null);
    if (i >= 0) { colors[i] = nextColor++ % GRAPH_COLORS; return i; }
    lanes.push(null);
    colors[lanes.length - 1] = nextColor++ % GRAPH_COLORS;
    return lanes.length - 1;
  };
  for (const c of commits) {
    const before = lanes.slice();
    const beforeColors = colors.slice();
    const waiting = before.flatMap((id, i) => (id === c.id ? [i] : []));
    const lane = waiting.length ? waiting[0] : free();
    if (!waiting.length) { before[lane] = null; beforeColors[lane] = colors[lane]; }
    const color = colors[lane];
    const segs: GraphSeg[] = [];
    // lanes that were waiting for this commit end in its dot; every other open lane passes straight through
    for (const i of waiting) segs.push({ x1: i, y1: 0, x2: lane, y2: 0.5, color: beforeColors[i] });
    for (let i = 0; i < before.length; i++) if (before[i] && before[i] !== c.id) segs.push({ x1: i, y1: 0, x2: i, y2: 1, color: beforeColors[i] });
    for (const i of waiting) lanes[i] = null;
    // the first parent continues in this commit's lane (or joins the lane that already waits for it); the others get their own lane
    c.parents.forEach((p, k) => {
      const have = lanes.indexOf(p);
      if (have >= 0) { segs.push({ x1: lane, y1: 0.5, x2: have, y2: 1, color: k === 0 ? color : colors[have] }); return; }
      const target = k === 0 ? lane : free();
      lanes[target] = p;
      if (k === 0) colors[target] = color;
      segs.push({ x1: lane, y1: 0.5, x2: target, y2: 1, color: colors[target] });
    });
    while (lanes.length && lanes[lanes.length - 1] === null) lanes.pop();
    width = Math.max(width, lane + 1, before.length, lanes.length);
    rows.push({ commit: c, lane, color, segs });
  }
  return { rows, lanes: Math.max(1, width) };
}
