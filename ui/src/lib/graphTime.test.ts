import { describe, expect, it } from "vitest";
import { graphTime } from "./graphTime";

// 2026-12-13 17:00 UTC = 2026-12-14 00:00 in Bangkok
const NOW = Date.UTC(2026, 11, 13, 17, 0) / 1000;
describe("graph time (Bangkok)", () => {
  it("says today, yesterday, then the date", () => {
    expect(graphTime(NOW + 60, NOW, "en").day).toBe("today");
    // 22:41 Bangkok on the 13th is "yesterday" now, because Bangkok is already on the 14th
    expect(graphTime(Date.UTC(2026, 11, 13, 15, 41) / 1000, NOW, "en")).toMatchObject({ day: "yesterday", time: "22:41" });
    const old = graphTime(Date.UTC(2026, 11, 10, 9, 30) / 1000, NOW, "en");
    expect(old.day).toBe("date");
    expect(old.date).toBe("Dec 10");
    expect(old.time).toBe("16:30");
  });
  it("adds the year for another year", () => {
    expect(graphTime(Date.UTC(2025, 5, 1, 0, 0) / 1000, NOW, "en").date).toContain("2025");
  });
});
