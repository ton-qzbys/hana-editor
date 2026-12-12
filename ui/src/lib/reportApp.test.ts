import { beforeEach, describe, expect, it } from "vitest";
import { clearErrors, lastErrors, makeFacts, makeSend, noteError, scrub, type ReportSetup, type SendOutcome } from "./reportApp";

const setup: ReportSetup = {
  app: "test",
  version: () => "1.2.3",
  page: () => "Settings",
  labels: () => ({ app: "App", version: "Version", os: "OS", page: "Page", errors: "Errors" }),
};
const form = { id: "11111111-1111-4111-8111-111111111111", text: "it broke", facts: { page: "Settings" }, lang: "en", sentAt: "2026-12-12T07:00:00.000Z" };

describe("scrub", () => {
  it("takes private things out", () => {
    expect(scrub("open C:\\Users\\tonas\\work\\a.sql")).toBe("open C:\\Users\\~\\work\\a.sql");
    expect(scrub("at /Users/bunyasan/claude/x")).toBe("at /~/claude/x");
    expect(scrub("mail me a.b@example.com")).toBe("mail me ***@***");
    expect(scrub("password=hunter2 next")).toBe("password=*** next");
    expect(scrub('{"apiKey":"abc123"}')).toBe('{"apiKey":***}');
    expect(scrub("Authorization: Bearer abcdefghijklmnop")).toContain("***");
    expect(scrub("postgres://user:secret@db:5432/x")).toBe("postgres://***@db:5432/x");
    expect(scrub("token abcdefghijklmnopqrstuvwxyz0123456789ABCD")).toBe("token ***");
    expect(scrub("plain words stay")).toBe("plain words stay");
  });
});

describe("errors on screen", () => {
  beforeEach(clearErrors);
  it("keeps the last 5", () => {
    for (let i = 1; i <= 7; i++) noteError(`e${i}`);
    expect(lastErrors()).toEqual(["e3", "e4", "e5", "e6", "e7"]);
  });
});

describe("facts", () => {
  beforeEach(clearErrors);
  it("lists app, version, os, page, and the errors only when there are some, all scrubbed", () => {
    expect(makeFacts(setup)().map((f) => f.key)).toEqual(["app", "version", "os", "page"]);
    noteError("failed for me@x.com");
    const f = makeFacts(setup)();
    expect(f.at(-1)).toMatchObject({ key: "errors", label: "Errors", value: "failed for ***@***" });
    expect(f.find((x) => x.key === "version")?.value).toBe("1.2.3");
  });
});

describe("send", () => {
  it("builds the wire format v1 json and passes the picture as base64", async () => {
    let got: { r: string; p: string | null } | null = null;
    const send = makeSend(setup, async (r, p): Promise<SendOutcome> => { got = { r, p }; return { ok: true }; });
    expect(await send({ ...form, picture: new Blob([new Uint8Array([1, 2, 3])], { type: "image/png" }) })).toBe("ok");
    const j = JSON.parse(got!.r);
    expect(j).toMatchObject({ v: 1, id: form.id, app: "test", version: "1.2.3", page: "Settings", text: "it broke", facts: { page: "Settings" }, lang: "en", sentAt: form.sentAt });
    expect(typeof j.os).toBe("string");
    expect(got!.p).toBe("AQID");
  });
  it("cuts the text at 4,000 characters and sends no picture when there is none", async () => {
    let got: { r: string; p: string | null } | null = null;
    await makeSend(setup, async (r, p) => { got = { r, p }; return { ok: true }; })({ ...form, text: "x".repeat(5000) });
    expect(JSON.parse(got!.r).text).toHaveLength(4000);
    expect(got!.p).toBeNull();
  });
  it("passes on permanent and kept failures, and a thrown transport is kept", async () => {
    expect(await makeSend(setup, async () => ({ ok: false, error: "413", permanent: true }))(form)).toEqual({ error: "413", permanent: true });
    expect(await makeSend(setup, async () => ({ ok: false, error: "429" }))(form)).toEqual({ error: "429", permanent: false });
    expect(await makeSend(setup, async () => { throw new Error("offline"); })(form)).toEqual({ error: "offline" });
  });
});
