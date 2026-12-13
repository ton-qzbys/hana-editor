import type { Api, DebugBreakpoint, DebugFrame, DebugState, DebugVariable, EventName, EventPayloads } from "../contract";
import { FILES } from "./demo";

type Emit = <E extends EventName>(name: E, payload: EventPayloads[E]) => void;

const SERVICE = "src/main/java/com/acme/order/service/OrderService.java";
const CONTROLLER = "src/main/java/com/acme/order/api/OrderController.java";
const OFF: DebugState = { status: "off", session_id: null, name: "", kind: "", detail: null, reason: null, frames: [], frame_id: null, scopes: [], exit_code: null, run_id: null };

/** The browser mock of Debug (B5): a pretend program stopped inside `OrderService.create`, with variables that appear as the lines run.
 *  Stepping walks the statements of the method; Continue runs to the next Breakpoint or to the end. */
export function debugMock(emit: Emit): Partial<Api> {
  let state: DebugState = { ...OFF };
  let bps: Record<string, DebugBreakpoint[]> = {};
  let last: Parameters<Api["debugStart"]>[0] | null = null;
  let n = 0;
  const timers: number[] = [];
  const later = (ms: number, fn: () => void) => timers.push(window.setTimeout(fn, ms));
  const set = (s: Partial<DebugState>) => { state = { ...state, ...s }; emit("debug_state", state); return state; };
  const text = (path: string) => (FILES[path] ?? "").split("\n");
  const lineOf = (path: string, needle: string) => text(path).findIndex((l) => l.includes(needle)) + 1;
  /** The statements a Step walks through, in order: the first line of each. */
  const steps = () => ["var lines =", "var total =", "var order =", "orderRepository.save", "return OrderDto"].map((s) => lineOf(SERVICE, s));
  const defs: Record<string, number> = { lines: lineOf(SERVICE, "var lines ="), total: lineOf(SERVICE, "var total ="), order: lineOf(SERVICE, "var order =") };

  const frames = (path: string, line: number): DebugFrame[] => [
    { id: 1, name: "OrderService.create", path, line, col: 1, hidden: false },
    { id: 2, name: "OrderController.create", path: CONTROLLER, line: Math.max(1, lineOf(CONTROLLER, "orderService.create")), col: 1, hidden: false },
    ...["NativeMethodAccessorImpl.invoke0", "DelegatingMethodAccessorImpl.invoke", "InvocableHandlerMethod.doInvoke", "DispatcherServlet.doDispatch", "ApplicationFilterChain.doFilter"].map((name, i) => ({ id: 3 + i, name, path: null, line: 0, col: 0, hidden: true })),
  ];
  const paused = (path: string, line: number, reason: string) => {
    set({ status: "paused", reason, frames: frames(path, line), frame_id: 1, scopes: [{ name: "Local", reference: 1, expensive: false }], detail: null });
  };
  const here = () => state.frames[0]?.line ?? 0;
  const valuesAt = (line: number): DebugVariable[] => [
    { name: "this", value: "OrderService@4f2c1a", type: "OrderService", reference: 10 },
    { name: "cmd", value: "CreateOrderCommand[customerId=7, productIds=[1, 2]]", type: "CreateOrderCommand", reference: 11 },
    ...(line > defs.lines ? [{ name: "lines", value: "ArrayList size=2", type: "ArrayList", reference: 13 }] : []),
    ...(line > defs.total ? [{ name: "total", value: "59.80", type: "BigDecimal", reference: 0 }] : []),
    ...(line > defs.order ? [{ name: "order", value: "Order@71b3", type: "Order", reference: 14 }] : []),
  ];
  const kids: Record<number, DebugVariable[]> = {
    10: [{ name: "orderRepository", value: "OrderRepository$Proxy@2a9", type: "OrderRepository", reference: 0 }, { name: "pricing", value: "PricingService@9c1", type: "PricingService", reference: 0 }],
    11: [{ name: "customerId", value: "7", type: "long", reference: 0 }, { name: "productIds", value: "ArrayList size=2", type: "List", reference: 12 }],
    12: [{ name: "0", value: "1", type: "Long", reference: 0 }, { name: "1", value: "2", type: "Long", reference: 0 }],
    13: [{ name: "0", value: "OrderLine[productId=1, quantity=1]", type: "OrderLine", reference: 0 }, { name: "1", value: "OrderLine[productId=2, quantity=1]", type: "OrderLine", reference: 0 }],
    14: [{ name: "customerId", value: "7", type: "long", reference: 0 }, { name: "total", value: "59.80", type: "BigDecimal", reference: 0 }],
  };
  const out = (category: "stdout" | "console", s: string) => emit("debug_output", { category, text: s });
  const end = (code = 0) => { timers.forEach(clearTimeout); timers.length = 0; set({ ...OFF, status: "ended", session_id: state.session_id, name: state.name, kind: state.kind, exit_code: code }); };
  const firstBreakpoint = (): { path: string; line: number } | null => {
    const list = Object.entries(bps).flatMap(([path, l]) => l.map((b) => ({ path, line: b.line })));
    return list.find((b) => b.path === SERVICE) ?? list[0] ?? null;
  };

  const api: Partial<Api> = {
    debugState: async () => state,
    debugBreakpoints: async () => Object.entries(bps).map(([path, breakpoints]) => ({ path, breakpoints })),
    debugSetBreakpoints: async (path, list) => {
      bps = list.length ? { ...bps, [path]: list.map((b) => ({ ...b, verified: true })) } : Object.fromEntries(Object.entries(bps).filter(([p]) => p !== path));
      return bps[path] ?? [];
    },
    debugStart: async (req) => {
      if (state.status === "starting" || state.status === "running" || state.status === "paused") return Promise.reject({ kind: "internal", detail: "engine.debug.alreadyRunning" });
      last = req;
      const name = req.service_id ?? (req.script ? req.script.split("/").pop()! : `:${req.port}`);
      set({ ...OFF, status: "starting", session_id: `dbg-${++n}`, name, kind: req.kind, detail: "engine.debug.building" });
      later(250, () => { set({ status: "running", detail: null }); out("stdout", `Started ${name} in 3.1 seconds`); });
      later(700, () => { const b = firstBreakpoint(); if (b) paused(b.path, b.line, "breakpoint"); });
      return state;
    },
    debugControl: async (action) => {
      if (action === "stop") { end(143); return state; }
      if (action === "restart") { const r = last; end(143); if (r) await api.debugStart!(r).catch(() => undefined); return state; }
      if (state.status === "running" && action === "pause") { const b = firstBreakpoint(); if (b) paused(b.path, b.line, "pause"); return state; }
      if (state.status !== "paused") return Promise.reject({ kind: "internal", detail: "engine.debug.notPaused" });
      const path = state.frames[0].path ?? SERVICE;
      if (action === "continue") {
        const from = here();
        set({ status: "running", frames: [], scopes: [], frame_id: null, reason: null });
        const next = Object.entries(bps).flatMap(([p, l]) => l.map((b) => ({ path: p, line: b.line }))).find((b) => b.path === path && b.line > from);
        later(300, () => { out("stdout", "Order 42 created for customer 7"); if (next) paused(next.path, next.line, "breakpoint"); else set({ status: "running" }); });
        return state;
      }
      const order = steps();
      const after = order.find((l) => l > here());
      if (after) paused(path, after, "step"); else { out("stdout", "Order 42 created for customer 7"); end(0); }
      return state;
    },
    debugVariables: async (reference) => (reference === 1 ? valuesAt(here()) : kids[reference] ?? []),
    debugSelectFrame: async (frameId) => { state = { ...state, frame_id: frameId }; emit("debug_state", state); return state; },
    debugEvaluate: async (expression) => {
      const e = expression.trim();
      const v = valuesAt(here()).find((x) => x.name === e);
      if (v) return { value: v.value, type: v.type, reference: v.reference, error: null };
      if (e === "cmd.customerId()" || e === "cmd.customerId") return { value: "7", type: "long", reference: 0, error: null };
      if (e === "total > 50") return { value: "true", type: "boolean", reference: 0, error: null };
      if (/^[\d\s+*\-/().]+$/.test(e)) { try { return { value: String(Function(`"use strict";return (${e})`)()), type: "int", reference: 0, error: null }; } catch { /* below */ } }
      return { value: "", reference: 0, error: `cannot find symbol: ${e}` };
    },
  };
  return api;
}
