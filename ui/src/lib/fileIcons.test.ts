import { describe, expect, it } from "vitest";
import { folderRole, iconKind, isTestFile, MARK, TONE } from "./fileIcons";

describe("file icons", () => {
  it("knows the files of the daily work", () => {
    const cases: Record<string, string> = {
      "OrderService.java": "java", "a.ts": "ts", "a.tsx": "tsx", "a.js": "js", "a.json": "json", "a.yml": "yaml", "README.md": "md", "build.gradle": "gradle",
      "build.gradle.kts": "gradle", "application.properties": "properties", ".env": "env", ".env.local": "env", Dockerfile: "docker", "pom.xml": "xml", "a.sql": "sql",
      "index.html": "html", "a.css": "css", "logo.svg": "svg", "a.png": "image", "notes.txt": "text", LICENSE: "text",
    };
    for (const [name, kind] of Object.entries(cases)) expect(iconKind(name), name).toBe(kind);
  });
  it("every kind has a mark and a colour; marks are two characters at most", () => {
    for (const k of Object.keys(MARK)) { expect(TONE[k as keyof typeof TONE]).toBeTruthy(); expect(MARK[k as keyof typeof MARK].length).toBeLessThanOrEqual(2); }
  });
  it("tells test files by their usual names", () => {
    for (const p of ["src/test/java/OrderServiceTest.java", "a/foo.test.ts", "a/foo.spec.tsx", "x/__tests__/a.ts", "OrderIT.java"]) expect(isTestFile(p), p).toBe(true);
    for (const p of ["src/main/java/Order.java", "a/contest.ts", "latest.json"]) expect(isTestFile(p), p).toBe(false);
  });
  it("folders with a meaning get a role; build output is dimmed", () => {
    expect(folderRole("src")).toBe("source");
    expect(folderRole("test")).toBe("test");
    expect(folderRole("resources")).toBe("resources");
    for (const n of ["build", "out", "node_modules", "target", ".gradle"]) expect(folderRole(n)).toBe("output");
    expect(folderRole("order")).toBe("plain");
  });
});
