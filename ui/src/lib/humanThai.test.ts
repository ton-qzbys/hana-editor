import { describe, expect, it } from "vitest";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { BANNED } from "./glossary";

// Keeps the Thai text sounding like a person wrote it (ต้นอ่อน, review 1 on 2026-12-13). Pure text rules over the UI source and the
// engine's words: runs offline and gives the same answer every time. A hit says what to write instead. To allow a line on purpose,
// put `human-ok` in a comment on the same line. Port of hana-harness `humanThai.test.ts`; the wording rules are in `docs/thai-wording.md`.

const ROOT = join(__dirname, "..");
const TH = "[\\u0E01-\\u0E3A\\u0E40-\\u0E4E]";
const thai = new RegExp(TH);

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) return n === "mock" || n === "hana-ui" || n === "mock-review1" ? [] : files(p);
    return /\.(svelte|ts)$/.test(n) && !/\.test\.ts$/.test(n) && n !== "glossary.ts" ? [p] : [];
  });
}

/** Every line that has Thai text and is not marked `human-ok`. */
function thaiLines(): { at: string; line: string }[] {
  const out: { at: string; line: string }[] = [];
  const read = (f: string, name: string) =>
    readFileSync(f, "utf8").split("\n").forEach((line, i) => {
      if (!thai.test(line) || /human-ok/i.test(line)) return;
      out.push({ at: `${name}:${i + 1}`, line: line.trim().slice(0, 110) });
    });
  for (const f of files(ROOT)) read(f, relative(ROOT, f).replaceAll("\\", "/"));
  read(join(ROOT, "../../crates/editor-core/src/words.rs"), "words.rs");
  return out;
}

/** Phrases that read like a translation from English or like a form letter, each with the plain way to say it. */
const STIFF: { re: RegExp; say: string }[] = [
  { re: /ทำการ/, say: "ใช้กริยาตรง ๆ: “ทำการบันทึก” → “บันทึก”" },
  { re: /ดังต่อไปนี้/, say: "ใส่ “:” แล้วขึ้นรายการเลย" },
  { re: /โปรดทราบ|ขอให้ทราบ/, say: "พูดสิ่งที่ต้องรู้ตรง ๆ ไม่ต้องนำ" },
  { re: /กรุณา/, say: "ใช้ประโยคบอกเลย" },
  { re: /เพื่อให้แน่ใจว่า/, say: "ตัดออก แล้วบอกสิ่งที่จะเกิด" },
  { re: /สามารถ/, say: "“ได้” พอ: “สามารถลบได้” → “ลบได้”" },
  { re: /ดำเนินการ/, say: "ใช้กริยาที่ทำจริง: ส่ง ลบ รัน บันทึก" },
  { re: /ที่เป็นการ|ซึ่งเป็นการ|เป็นการ[ก-๛]/, say: "ตัด “เป็นการ” ออก" },
  { re: /ผู้ใช้งาน/, say: "พูดกับ “คุณ” ตรง ๆ" },
  { re: /ประสิทธิภาพ|อัจฉริยะ|ครอบคลุม|ยกระดับ|ปลดล็อก|ประสบการณ์การใช้งาน/, say: "คำโฆษณา: บอกสิ่งที่ทำได้จริงแทน" },
  { re: /[ก-๎]\.\.\.|\.\.\.[ก-๎]/, say: "ใช้ … ตัวเดียว" },
  { re: / {2,}[ก-๛]|[ก-๛] {2,}/, say: "เว้นวรรคเดียว" },
];

/** A Thai letter touching a Latin word with no space ("หยุดthread"). Both sides get one space. */
const GLUED = new RegExp(`${TH}[A-Za-z]{2,}(?![A-Za-z\\-_.:/(])|(?<![A-Za-z\\-_.:/(\\u0E00-\\u0E7F])[A-Za-z]{2,}${TH}`);

describe("Thai text sounds like a person", () => {
  const lines = thaiLines();

  it("reads every catalog part under i18n/parts/ (a new lane's lazy catalog is checked without touching this test)", () => {
    const parts = readdirSync(join(ROOT, "i18n/parts")).filter((n) => n.endsWith(".th.ts"));
    expect(parts.length).toBeGreaterThan(0);
    for (const n of parts) expect(lines.some((l) => l.at === `i18n/parts/${n}:${lines.find((x) => x.at.startsWith(`i18n/parts/${n}:`))?.at.split(":")[1]}`), n).toBe(true);
  });

  it("has no stiff or translated phrases", () => {
    const hits: string[] = [];
    for (const { at, line } of lines) for (const s of STIFF) if (s.re.test(line)) hits.push(`${at} → ${s.say}: ${line}`);
    expect(hits).toEqual([]);
  });

  it("writes developer words in Latin letters (Editor, Terminal, Git, commit, branch …), never as Thai sounds", () => {
    const hits: string[] = [];
    for (const { at, line } of lines) for (const b of BANNED) if (b.re.test(line)) hits.push(`${at} → write “${b.say}”: ${line}`);
    expect(hits).toEqual([]);
  });

  it("puts one space between Thai and an English word", () => {
    const hits = lines.filter(({ line }) => !/^\s*(\/\/|\*|\/\*)/.test(line) && !/data-testid|aria-|class=|href=/.test(line) && GLUED.test(line)).map((l) => `${l.at}: ${l.line}`);
    expect(hits).toEqual([]);
  });

  it("does not chain more than three ideas with “·” in one text", () => {
    const hits = lines.filter(({ line }) => (line.match(/ · /g) ?? []).length > 3).map((l) => `${l.at}: split into two lines: ${l.line}`);
    expect(hits).toEqual([]);
  });

  it("does not repeat a long sentence on different screens (say it once)", () => {
    const seen = new Map<string, Set<string>>();
    for (const { at, line } of lines) {
      for (const m of line.matchAll(/[ก-๎][^<>{}"`]{30,}/g)) {
        const key = m[0].trim();
        const file = at.split(":")[0];
        (seen.get(key) ?? seen.set(key, new Set()).get(key)!).add(file);
      }
    }
    const dup = [...seen].filter(([, f]) => f.size > 1).map(([t, f]) => `${[...f].join(", ")}: ${t.slice(0, 70)}`);
    expect(dup).toEqual([]);
  });
});
