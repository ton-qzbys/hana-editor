import { describe, expect, it } from "vitest";
import type { GraphCommit } from "./contract";
import { layoutGraph } from "./graphLayout";

const c = (id: string, parents: string[] = []): GraphCommit => ({ id, short: id, parents, refs: [], author: "a", at: 0, when: "", summary: id });

describe("graph layout", () => {
  it("keeps a straight history in one lane", () => {
    const g = layoutGraph([c("c", ["b"]), c("b", ["a"]), c("a")]);
    expect(g.rows.map((r) => r.lane)).toEqual([0, 0, 0]);
    expect(g.lanes).toBe(1);
    // the lane's colour does not change down the line
    expect(new Set(g.rows.map((r) => r.color)).size).toBe(1);
  });

  it("gives a side branch its own lane and joins it at the fork", () => {
    // f (feature) and m (main) both come from a
    const g = layoutGraph([c("f", ["a"]), c("m", ["a"]), c("a")]);
    expect(g.rows.map((r) => r.lane)).toEqual([0, 1, 0]);
    expect(g.lanes).toBe(2);
    // `m` joins the lane that already waits for `a`: its line leaves the dot and ends in lane 0 at the bottom of its row
    expect(g.rows[1].segs.some((s) => s.x1 === 1 && s.y1 === 0.5 && s.x2 === 0 && s.y2 === 1)).toBe(true);
    // lane 0 passes through the row of `m`
    expect(g.rows[1].segs.some((s) => s.x1 === 0 && s.x2 === 0 && s.y1 === 0 && s.y2 === 1)).toBe(true);
    expect(g.rows[0].color).not.toBe(g.rows[1].color);
  });

  it("draws a merge to its second parent's lane", () => {
    // M merges b (main side) and f (feature side), both from a
    const g = layoutGraph([c("M", ["b", "f"]), c("f", ["a"]), c("b", ["a"]), c("a")]);
    const out = g.rows[0].segs.filter((s) => s.y1 === 0.5);
    expect(out.map((s) => s.x2).sort()).toEqual([0, 1]);
    expect(g.rows.map((r) => r.lane)).toEqual([0, 1, 0, 1]);
  });

  it("reuses a lane that ended", () => {
    const g = layoutGraph([c("f", ["a"]), c("m", ["a"]), c("a", ["z"]), c("z")]);
    expect(g.lanes).toBe(2);
    expect(g.rows[3].lane).toBe(0);
  });

  it("is quick for 10,000 commits", () => {
    const list: GraphCommit[] = [];
    for (let i = 0; i < 10_000; i++) list.push(c(`c${i}`, i % 7 === 0 && i + 5 < 10_000 ? [`c${i + 1}`, `c${i + 5}`] : i + 1 < 10_000 ? [`c${i + 1}`] : []));
    const t0 = performance.now();
    const g = layoutGraph(list);
    expect(g.rows.length).toBe(10_000);
    expect(performance.now() - t0).toBeLessThan(300);
  });
});
