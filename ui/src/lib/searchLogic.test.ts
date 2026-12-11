import { describe, expect, it } from "vitest";
import { folderOf, groupByFile, highlightParts, trimHit } from "./searchLogic";

describe("search helpers", () => {
  it("marks the matched letters", () => {
    expect(highlightParts("OrderController", [0, 1, 5])).toEqual([{ text: "Or", hit: true }, { text: "der", hit: false }, { text: "C", hit: true }, { text: "ontroller", hit: false }]);
    expect(highlightParts("b.java", [4, 5], 2)).toEqual([{ text: "b.", hit: false }, { text: "ja", hit: true }, { text: "va", hit: false }]);
    expect(highlightParts("ไทย", [1])).toEqual([{ text: "ไ", hit: false }, { text: "ท", hit: true }, { text: "ย", hit: false }]);
  });
  it("groups hits by file in order", () => {
    const h = (path: string, line: number) => ({ path, line, col: 1, text: "x" });
    expect(groupByFile([h("a", 1), h("a", 4), h("b", 2)]).map((g) => [g.path, g.hits.length])).toEqual([["a", 2], ["b", 1]]);
  });
  it("trims the indent and moves the match start with it", () => {
    expect(trimHit({ path: "a", line: 1, col: 9, text: "    return foo;" })).toEqual({ text: "return foo;", from: 4 });
  });
  it("names the folder of a path", () => {
    expect(folderOf("src/main/A.java")).toBe("src/main");
    expect(folderOf("A.java")).toBe("");
  });
});
