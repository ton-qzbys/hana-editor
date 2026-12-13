import type { AiChatChunk, Api, HarnessChanges, HarnessPairState, HarnessPairing, HarnessStatus, HarnessThread } from "../contract";
import { FILES, ROOT } from "./demo";

const KEY = "editor.mock.harnessKey";
const KEY_DEMO = "hhk_demo_key_for_the_mock";
const SEEN = "editor.mock.harnessSeen";
const ORDER = "src/main/java/com/acme/order/api/OrderController.java";
const THREAD = "t-ord-412";

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** The L6 part of the browser mock: Hana Harness as the proposal's pictures 5, 6 and 10 show it. The mock "Harness" is running
 *  once a key is pasted (any `hhk_...` text of 12+ characters), answers chat in Thai or English with a canned reply streamed in
 *  pieces, and has one thread (ORD-412) editing OrderController.java. */
export function harnessMock(emit: (name: string, payload: unknown) => void, scene: string | null = null): Partial<Api> {
  const cancelled = new Set<string>();
  const silent = new Set<string>();
  const seen = (): string[] => { try { return JSON.parse(localStorage.getItem(SEEN) ?? "[]"); } catch { return []; } };
  // the mock starts with a key saved (so every screen shows Harness running); `?scene=no-key` starts without one, `?scene=no-harness`
  // has a key but Harness is not running
  // `?scene=pair-allow|pair-deny|pair-expire|pair-wait|pair-nofile`: no key saved, and Harness answers the pairing ask that way
  // (`pair-nofile` = no harness.json, so no Harness to ask)
  const pairScene = scene?.startsWith("pair-") ? scene.slice(5) : scene === "no-key" ? "nofile" : null;
  const keyOf = () => (localStorage.getItem(KEY) ?? (scene === "no-key" || pairScene ? null : KEY_DEMO)) || null;
  let pair: HarnessPairState = "idle";
  let pairAsked = false;
  const setPair = (s: HarnessPairState): HarnessPairing => { pair = s; emit("harness_pair", { state: s }); return { state: s }; };
  const status = (): HarnessStatus => {
    const key = keyOf();
    if (key && scene === "no-harness") return { running: false, chat_model: null, models: [], completion_model: null, used_today: null, key_set: true, reason: "engine.harnessNotRunning", version: null };
    return key
      ? { running: true, chat_model: "Claude Sonnet 5.5", models: [{ id: "claude-opus-5-5", label: "Claude Opus" }, { id: "claude-sonnet-5-5", label: "Claude Sonnet" }, { id: "claude-haiku-5-5", label: "Claude Haiku" }], completion_model: "Claude Haiku 5.5", used_today: "182", key_set: true, reason: null, version: "0.1.0-dev.202612111439" }
      : { running: false, chat_model: null, models: [], completion_model: null, used_today: null, key_set: false, reason: "engine.harnessNoKey", version: null };
  };
  const needKey = () => {
    if (!keyOf()) return Promise.reject({ kind: "harness", detail: "engine.harnessNoKey" });
    return scene === "no-harness" ? Promise.reject({ kind: "harness", detail: "engine.harnessNotRunning" }) : null;
  };
  const orderLine = () => Math.max(1, (FILES[ORDER] ?? "").split("\n").findIndex((l) => l.includes("var order = ")) + 1);
  const changes = (): HarnessChanges => {
    const n = orderLine();
    const id = "hunk-order-1";
    return {
      thread_id: THREAD, thread_title: "ORD-412 สร้างคำสั่งซื้อ", worktree: `${ROOT}/.hana-worktrees/ord-412/order-service`,
      files: [{ path: ORDER, status: "M", staged: false }, { path: "src/main/java/com/acme/order/api/CreateOrderRequest.java", status: "A", staged: false }],
      hunks: [{ id, path: ORDER, decided: seen().includes(id), hunk: { old_start: n, new_start: n, lines: [
        { kind: "remove", text: "        var order = orderService.create(req);" },
        { kind: "add", text: "        var order = orderService.create(req.toCommand());" },
        { kind: "add", text: "        return ResponseEntity.status(HttpStatus.CREATED).body(order);" },
      ] } }],
    };
  };
  const failedOnce = new Set<string>();
  const chunk = (c: AiChatChunk) => emit("ai_chat_chunk", c);
  return {
    harnessStatus: async () => status(),
    harnessPairRequest: async (user) => {
      if (pair === "waiting") return { state: pair };
      if (!user && pairAsked) return { state: pair };
      if (pairScene === "nofile") return setPair("no_harness");
      pairAsked = true;
      const out = setPair("waiting");
      const answer = ({ allow: "allowed", deny: "denied", expire: "expired" } as Record<string, HarnessPairState>)[pairScene ?? ""];
      if (answer) setTimeout(() => { if (pair !== "waiting") return; if (answer === "allowed") localStorage.setItem(KEY, "hhk_demo_paired_key_1234"); setPair(answer); }, 700);
      return out;
    },
    harnessPairCancel: async () => setPair("idle"),
    harnessPairState: async () => ({ state: pair }),
    harnessSetKey: async (key) => {
      if (!/^hhk_\S{8,}$/.test(key.trim())) return Promise.reject({ kind: "harness", detail: "engine.harnessKeyShape" });
      localStorage.setItem(KEY, key.trim());
      return status();
    },
    openInHarness: async (link) => { (globalThis as unknown as Record<string, unknown>).__lastHarnessLink = link; },
    harnessForgetKey: async () => { localStorage.setItem(KEY, ""); },
    harnessThreads: async (): Promise<HarnessThread[]> => (await needKey()) ?? [{ id: THREAD, title: "ORD-412 สร้างคำสั่งซื้อ", status: "working", project: "order-service", worktree: `${ROOT}/.hana-worktrees/ord-412/order-service`, updated: "2026-12-11T18:20:00Z" }],
    aiChatSend: async (req) => {
      await needKey();
      cancelled.delete(req.session_id);
      // a question with "!พัง" fails the first time it is asked (the error row + retry); the model that answered is named in the answer when one was picked
      if (req.text.includes("!พัง") && !failedOnce.has(req.session_id)) {
        failedOnce.add(req.session_id);
        void (async () => { await wait(80); chunk({ session_id: req.session_id, text: "", done: true, error: "engine.harnessNotRunning" }); })();
        return;
      }
      const reply = req.text.includes("?") || /ทำไม|why/i.test(req.text)
        ? ["ใน CreateOrderRequest ชื่อ field คือ customerID (D ตัวใหญ่) ", "แต่ JSON ส่ง customerId มา Jackson เลยจับคู่ไม่ได้ แก้ได้สองแบบ:\n\n", "```java\n@JsonProperty(\"customerId\")\nprivate Long customerID;\n```\n\n", "หรือเปลี่ยนชื่อ field ให้ตรงกัน แบบหลังสะอาดกว่า แต่ต้องแก้ 4 ที่"]
        : ["ได้ครับ ", "ผมดูโค้ดที่เลือกแล้ว ", "ไม่เจอจุดผิดชัดเจน"];
      // test words: a Harness that never answers, one that answers with an error, one that says nothing
      if (/silent-case/.test(req.text)) { silent.add(req.session_id); return; }
      if (/error-case/.test(req.text)) { void wait(80).then(() => chunk({ session_id: req.session_id, text: "", done: true, error: "engine.harnessInternal" })); return; }
      if (/empty-case/.test(req.text)) { void wait(80).then(() => chunk({ session_id: req.session_id, text: "", done: true, error: "engine.harnessEmpty" })); return; }
      void (async () => {
        for (const t of reply) {
          await wait(60);
          if (cancelled.has(req.session_id)) break;
          chunk({ session_id: req.session_id, text: t, done: false, error: null });
        }
        chunk({ session_id: req.session_id, text: "", done: true, error: null });
      })();
    },
    aiChatCancel: async (id) => { cancelled.add(id); if (silent.delete(id)) chunk({ session_id: id, text: "", done: true, error: null }); },
    aiComplete: async (req) => {
      await needKey();
      await wait(80);
      const end = req.prefix.trimEnd();
      if (end.endsWith("orderService.")) return { text: "create(req.toCommand());" };
      if (end.endsWith("return")) return { text: " ResponseEntity.status(HttpStatus.CREATED).body(order);" };
      return null;
    },
    handOffToHarness: async () => { await needKey(); return { thread_link: `hanaharness://open?v=1&thread=${THREAD}` }; },
    harnessChanges: async () => { await needKey(); return changes(); },
    decideHunk: async (_t, hunk) => { localStorage.setItem(SEEN, JSON.stringify([...seen(), hunk])); },
  };
}
