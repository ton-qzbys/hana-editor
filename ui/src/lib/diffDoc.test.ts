import { describe, expect, it } from "vitest";
import { diffDocument } from "./diffDoc";
import { gutterMarks } from "./gitMarks";
import type { DiffHunk } from "./contract";

const hunk = (new_start: number, spec: string[]): DiffHunk => ({ old_start: new_start, new_start, lines: spec.map((s) => ({ kind: { "+": "add", "-": "remove", " ": "context" }[s[0]]!, text: s.slice(1) })) });

describe("diff document", () => {
  it("keeps removed lines, numbers the rest from the new file and puts a gap between hunks", () => {
    const d = diffDocument([hunk(10, [" a", "-old", "+new", " c"]), hunk(40, ["+x"])]);
    expect(d.text.split("\n")).toEqual(["a", "old", "new", "c", "· · ·", "x"]);
    expect(d.kinds).toEqual(["context", "remove", "add", "context", "gap", "add"]);
    expect(d.numbers).toEqual([10, null, 11, 12, null, 40]);
  });
  it("is empty for no hunks", () => expect(diffDocument([]).text).toBe(""));
});

describe("gutter marks", () => {
  it("marks added, changed and deleted lines", () => {
    const m = gutterMarks([hunk(1, [" a", "-b", "+B", " c", "+d", " e", "-f", " g"])]);
    expect([...m.entries()]).toEqual([[2, "mod"], [4, "add"], [6, "del"]]);
  });
  it("marks a deletion at the end of the file on the last line", () => {
    expect([...gutterMarks([hunk(3, [" a", "-b"])]).entries()]).toEqual([[3, "del"]]);
  });
  it("marks a whole new file as added", () => expect(gutterMarks([hunk(1, ["+a", "+b"])]).size).toBe(2));
});
