import { describe, expect, it } from "vitest";
import { claudeConfig, masked, problemOf } from "./mcp.svelte";

describe("AI over MCP helpers", () => {
  it("builds the Claude settings entry with the address and the bearer key", () => {
    const c = JSON.parse(claudeConfig("http://127.0.0.1:47645/mcp", "hek_abc"));
    expect(c.mcpServers["hana-editor"]).toEqual({ type: "http", url: "http://127.0.0.1:47645/mcp", headers: { Authorization: "Bearer hek_abc" } });
  });
  it("splits the core's problem text", () => {
    expect(problemOf("port_busy:47645")).toEqual({ kind: "port_busy", detail: "47645" });
    expect(problemOf("key_store:locked: x")).toEqual({ kind: "key_store", detail: "locked: x" });
    expect(problemOf("weird")).toEqual({ kind: "other", detail: "" });
    expect(problemOf(null)).toBeNull();
  });
  it("hides the middle of the key", () => {
    const m = masked("hek_" + "a".repeat(60) + "wxyz");
    expect(m.startsWith("hek_")).toBe(true);
    expect(m.endsWith("wxyz")).toBe(true);
    expect(m).not.toContain("aaaa");
  });
});
