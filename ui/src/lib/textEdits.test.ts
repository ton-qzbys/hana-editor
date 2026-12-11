import { describe, expect, it } from "vitest";
import { applyEdits, changedLines, offsetOf } from "./textEdits";

const e = (line: number, col: number, end_line: number, end_col: number, new_text: string) => ({ line, col, end_line, end_col, new_text });

describe("text edits", () => {
  it("finds offsets by line and UTF-16 column, clamped to the line", () => {
    expect(offsetOf("ab\ncd", 1, 1)).toBe(4);
    expect(offsetOf("ab\ncd", 0, 99)).toBe(2);
    expect(offsetOf("ab", 5, 0)).toBe(2);
  });
  it("applies several edits of the original text, last first, across lines", () => {
    expect(applyEdits("old a\nold b", [e(0, 0, 0, 3, "new"), e(1, 0, 1, 3, "new")])).toBe("new a\nnew b");
    expect(applyEdits("a\nb\nc", [e(0, 1, 2, 0, "\n")])).toBe("a\nc");
    expect(applyEdits("กขค", [e(0, 1, 0, 2, "X")])).toBe("กXค");
  });
  it("shows before and after for the touched lines, at most `limit`", () => {
    const text = "int x = 1;\nint y = x;\nint z = x;";
    const edits = [e(0, 4, 0, 5, "n"), e(1, 8, 1, 9, "n"), e(2, 8, 2, 9, "n")];
    const c = changedLines(text, edits, 2);
    expect(c).toEqual([{ line: 1, before: "int x = 1;", after: "int n = 1;" }, { line: 2, before: "int y = x;", after: "int y = n;" }]);
  });
});
