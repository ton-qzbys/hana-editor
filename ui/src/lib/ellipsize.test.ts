import { describe, expect, it } from "vitest";
import { ellipsize } from "./ellipsize";

describe("ellipsize", () => {
  it("leaves short text alone", () => expect(ellipsize("abc", 5)).toBe("abc"));
  it("cuts long text and adds an ellipsis", () => expect(ellipsize("abcdefgh", 5)).toBe("abcd…"));
  it("never splits a Thai consonant from its vowel or tone mark", () => {
    const out = ellipsize("สร้างคำสั่งซื้อ", 4);
    expect(out.endsWith("…")).toBe(true);
    expect([...out.slice(0, -1)].some((c) => /[ัิ-ฺ็-๎]/.test(c))).toBe(true);
    expect(out.startsWith("สร้า")).toBe(true);
  });
});
