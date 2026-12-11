import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ARGS, COMMANDS, DEFAULT_SETTINGS, ERROR_KINDS, EVENTS } from "./contract";

const root = (p: string) => new URL(`../../../${p}`, import.meta.url);
const rs = readFileSync(root("crates/editor-core/src/contract.rs"), "utf8");
const list = (name: string) => {
  const m = rs.match(new RegExp(`${name}: &\\[&str\\] =\\s*&\\[([^\\]]*)\\]`));
  expect(m, name).not.toBeNull();
  return [...m![1].matchAll(/"([a-z_]+)"/g)].map((x) => x[1]);
};

describe("contract mirror", () => {
  it("has the same command list as contract.rs", () => expect([...COMMANDS]).toEqual(list("COMMANDS")));
  it("has the same event list as contract.rs", () => expect([...EVENTS]).toEqual(list("EVENTS")));
  it("has the same settings fields as contract.rs", () => {
    const body = rs.match(/pub struct Settings \{([\s\S]*?)\n\}/);
    expect(body).not.toBeNull();
    const fields = [...body![1].matchAll(/^\s*pub ([a-z_]+):/gm)].map((x) => x[1]).filter((f) => f !== "extra").sort();
    expect(Object.keys(DEFAULT_SETTINGS).sort()).toEqual(fields);
  });
  it("has an argument list for every command, and no other", () => expect(Object.keys(ARGS).sort()).toEqual([...COMMANDS].sort()));
});

describe("error kinds", () => {
  it("match error.rs", () => {
    const er = readFileSync(root("crates/editor-core/src/error.rs"), "utf8");
    const body = er.match(/pub enum EditorError \{([\s\S]*?)\n\}/)![1];
    const kinds = [...body.matchAll(/^\s{4}([A-Z]\w*)/gm)].map((m) => m[1].replace(/([a-z])([A-Z])/g, "$1_$2").toLowerCase());
    expect([...ERROR_KINDS]).toEqual(kinds);
  });
});

describe("docs/contract.md", () => {
  it("has one line per command", () => {
    const md = readFileSync(root("docs/contract.md"), "utf8").split("## Events")[0];
    const listed = [...md.matchAll(/^- `([a-z_]+)[`(]/gm)].map((m) => m[1]);
    expect(listed.filter((n) => (COMMANDS as readonly string[]).includes(n)).sort()).toEqual([...COMMANDS].sort());
  });
});

describe("integration contract", () => {
  it("uses the port and key prefix of hana-ui docs/integration.md", () => {
    const md = readFileSync(root("docs/areas/integration.md"), "utf8");
    expect(md).toContain("47645");
    expect(md).toContain("hek_");
    expect(md).toContain("hanaeditor://open?v=1");
  });
});
