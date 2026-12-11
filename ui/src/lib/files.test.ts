import { describe, expect, it } from "vitest";
import { badgeOf, baseName, dirName, langOf } from "./files";

describe("files", () => {
  it("knows the languages of the first scope", () => {
    expect(langOf("OrderController.java")).toBe("java");
    expect(langOf("page.tsx")).toBe("typescript");
    expect(langOf("app.jsx")).toBe("javascript");
    expect(langOf("application-sit.properties")).toBe("properties");
    expect(langOf(".env")).toBe("env");
    expect(langOf(".env.sit")).toBe("env");
    expect(langOf("build.gradle.kts")).toBe("gradle");
    expect(langOf("README")).toBe("text");
  });
  it("splits paths", () => {
    expect(baseName("a/b/c.java")).toBe("c.java");
    expect(dirName("a/b/c.java")).toBe("a/b");
    expect(badgeOf("x.properties")).toBe("P");
  });
});
