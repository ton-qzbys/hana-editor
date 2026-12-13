import type { DebugBreakpoint, DebugOutput, DebugState, DebugStartRequest, DebugVariable } from "./contract";
import { app } from "./state.svelte";
import { run } from "./run.svelte";
import { debugLite } from "./debugLite.svelte";
import { baseName } from "./files";
import { dt, type DebugKey } from "./debugWords";

const OFF: DebugState = { status: "off", session_id: null, name: "", kind: "", detail: null, reason: null, frames: [], frame_id: null, scopes: [], exit_code: null, run_id: null };
const WATCH_KEY = "editor.debug.watches";

export interface Watch { expr: string; value?: string; type?: string | null; reference?: number; error?: string | null }
export interface ConsoleLine { kind: "console" | "stdout" | "stderr" | "input" | "result" | "error"; text: string }

/** A words key the core sent in a debug state (`engine.debug.downloading:42`, `raw:text from the adapter`) in the chosen language. */
export function debugWords(detail: string | null | undefined): string {
  if (!detail) return "";
  if (detail.startsWith("raw:")) return detail.slice(4);
  const [key, ...rest] = detail.split(":");
  const arg = rest.join(":");
  return dt(key as DebugKey, { text: arg, percent: arg, host: arg.split(",").join(", ") });
}

/** B5 Debug: the one session (starting, running, paused, ended), the breakpoints of the open folder, the variables of the selected
 *  frame, the Watch list and the Debug console. The core pushes `debug_state` and `debug_output`; everything else is asked for. */
class DebugStore {
  private current = $state<DebugState>({ ...OFF });
  get state(): DebugState { return this.current; }
  set state(v: DebugState) { this.current = v; debugLite.status = v.status; debugLite.headline = this.headline(); debugLite.consoleLabel = dt("debug.console"); }
  /** Project-relative path → breakpoints (kept by the core per folder). */
  breakpoints = $state<Record<string, DebugBreakpoint[]>>({});
  /** Bumped when breakpoints or the paused spot changed: the editors draw their gutter again. */
  version = $state(0);
  /** The variables of the first scope of the selected frame, and the children of the ones opened. */
  locals = $state<DebugVariable[]>([]);
  children = $state<Record<number, DebugVariable[]>>({});
  watches = $state<Watch[]>([]);
  console = $state<ConsoleLine[]>([]);
  /** The breakpoint box (condition / log message) is open for this line, at this spot. */
  get editing() { return debugLite.editing; }
  set editing(v: { path: string; line: number; x: number; y: number } | null) { debugLite.editing = v; }
  error = $state<string | null>(null);
  private started = false;
  private sessionId: string | null = null;

  get active(): boolean { return this.state.status === "starting" || this.state.status === "running" || this.state.status === "paused"; }
  get paused(): boolean { return this.state.status === "paused"; }
  get top() { return this.state.frames.find((f) => f.id === this.state.frame_id) ?? this.state.frames[0] ?? null; }
  get count(): number { return Object.values(this.breakpoints).reduce((n, l) => n + l.length, 0); }

  private folder: string | undefined;
  /** Starts listening the first time and reads the Breakpoints again when another folder is open. */
  async init() {
    const folder = app.project?.path;
    if (this.started) {
      if (folder !== this.folder) { this.folder = folder; await this.loadBreakpoints(); }
      return;
    }
    this.started = true;
    this.folder = folder;
    try { this.watches = JSON.parse(localStorage.getItem(WATCH_KEY) ?? "[]").map((e: string) => ({ expr: e })); } catch { this.watches = []; }
    await app.api.onDebugState((s) => void this.onState(s));
    await app.api.onDebugOutput((o) => this.onOutput(o));
    await this.loadBreakpoints();
    this.state = await app.api.debugState().catch(() => ({ ...OFF }));
  }

  async loadBreakpoints() {
    const all = await app.api.debugBreakpoints().catch(() => []);
    this.breakpoints = Object.fromEntries(all.map((f) => [f.path, f.breakpoints]));
    this.version++;
  }

  private async onState(s: DebugState) {
    if (s.session_id !== this.sessionId) {
      this.sessionId = s.session_id;
      this.console = [];
    }
    const before = this.state;
    this.state = s;
    this.version++;
    if (s.status === "paused") {
      await this.refreshFrame();
      const top = this.top;
      // the program stopped: show the line (a frame with no source of ours is not a place to go to)
      if (before.status !== "paused" && top && !top.hidden && top.path) void app.openAt(top.path, top.line, Math.max(top.col, 1));
    } else {
      this.locals = [];
      this.children = {};
      if (s.status === "ended") this.watches = this.watches.map((w) => ({ expr: w.expr }));
    }
  }

  private onOutput(o: DebugOutput) {
    const kind: ConsoleLine["kind"] = o.category === "stdout" || o.category === "stderr" || o.category === "error" || o.category === "result" ? o.category : "console";
    this.console = [...this.console, { kind, text: o.text }].slice(-3000);
  }

  /** Variables of the selected frame and every Watch expression, again. */
  async refreshFrame() {
    this.children = {};
    const scope = this.state.scopes.find((s) => !s.expensive);
    this.locals = scope ? await app.api.debugVariables(scope.reference).catch(() => []) : [];
    await Promise.all(this.watches.map((_, i) => this.evalWatch(i)));
    this.version++;
  }

  async expand(v: DebugVariable) {
    if (v.reference <= 0 || this.children[v.reference]) return;
    this.children = { ...this.children, [v.reference]: await app.api.debugVariables(v.reference).catch(() => []) };
  }

  async selectFrame(id: number) {
    this.state = await app.api.debugSelectFrame(id);
    await this.refreshFrame();
    const f = this.state.frames.find((x) => x.id === id);
    if (f && !f.hidden && f.path) void app.openAt(f.path, f.line, Math.max(f.col, 1));
  }

  // ---- breakpoints
  bpsOf(path: string): DebugBreakpoint[] { return this.breakpoints[path] ?? []; }

  private async save(path: string, list: DebugBreakpoint[]) {
    const placed = await app.api.debugSetBreakpoints(path, list);
    this.breakpoints = placed.length ? { ...this.breakpoints, [path]: placed } : Object.fromEntries(Object.entries(this.breakpoints).filter(([p]) => p !== path));
    this.version++;
  }

  async toggleBreakpoint(path: string, line: number) {
    const list = this.bpsOf(path);
    await this.save(path, list.some((b) => b.line === line) ? list.filter((b) => b.line !== line) : [...list, { line }]);
  }

  async setBreakpoint(path: string, bp: DebugBreakpoint) {
    await this.save(path, [...this.bpsOf(path).filter((b) => b.line !== bp.line), bp]);
  }

  async removeBreakpoint(path: string, line: number) { await this.save(path, this.bpsOf(path).filter((b) => b.line !== line)); }
  async clearBreakpoints() { for (const p of Object.keys(this.breakpoints)) await this.save(p, []); }

  // ---- session
  async start(req: DebugStartRequest) {
    this.error = null;
    try {
      app.side = "run";
      this.state = await app.api.debugStart(req);
      if (!app.bottom || app.bottom === "problems") app.bottom = "debug";
    } catch (e) { this.error = (e as { detail?: string })?.detail ?? "engine.debug.badRequest"; }
  }

  /** F5: continue when stopped; else start the selected service under the debugger, or the JavaScript file in front; else show where Debug starts. */
  async startOrContinue() {
    if (this.paused) { await this.control("continue"); return; }
    if (this.active) return;
    const svc = run.selected && !run.running(run.selected) ? run.service(run.selected) : undefined;
    if (svc) { await this.start({ kind: "service", service_id: svc.id, profiles: svc.chosen }); return; }
    const f = app.current;
    if (f && !f.diff && /\.(?:c|m)?js$/.test(f.path)) { await this.start({ kind: "node", script: f.path }); return; }
    app.side = "run";
  }

  async control(action: string) {
    this.error = null;
    try { this.state = await app.api.debugControl(action); } catch (e) { this.error = (e as { detail?: string })?.detail ?? "engine.debug.noSession"; }
  }

  // ---- watch + console
  private persistWatches() { try { localStorage.setItem(WATCH_KEY, JSON.stringify(this.watches.map((w) => w.expr))); } catch { /* private mode: the list lives for this run */ } }
  async addWatch(expr: string) {
    const e = expr.trim();
    if (!e || this.watches.some((w) => w.expr === e)) return;
    this.watches = [...this.watches, { expr: e }];
    this.persistWatches();
    if (this.paused) await this.evalWatch(this.watches.length - 1);
  }
  removeWatch(i: number) { this.watches = this.watches.filter((_, j) => j !== i); this.persistWatches(); }
  private async evalWatch(i: number) {
    const w = this.watches[i];
    if (!w || !this.paused) return;
    const r = await app.api.debugEvaluate(w.expr, "watch").catch(() => null);
    if (!r || !this.watches[i] || this.watches[i].expr !== w.expr) return;
    this.watches[i] = { expr: w.expr, value: r.value, type: r.type, reference: r.reference, error: r.error };
  }

  async evaluate(expr: string) {
    const e = expr.trim();
    if (!e) return;
    this.console = [...this.console, { kind: "input", text: e }];
    const r = await app.api.debugEvaluate(e, "repl").catch((x) => ({ value: "", error: (x as { detail?: string })?.detail ?? "error", reference: 0 }));
    this.console = [...this.console, r.error ? { kind: "error", text: r.error.startsWith("engine.") ? debugWords(r.error) : r.error } : { kind: "result", text: r.value }];
  }

  /** The value of an expression for a hover tooltip, or null. */
  async hover(expr: string): Promise<string | null> {
    if (!this.paused) return null;
    const r = await app.api.debugEvaluate(expr, "hover").catch(() => null);
    return r && !r.error ? r.value : null;
  }

  /** The last failure to start or control, in words. */
  errorWords(): string { return this.error ? debugWords(this.error) : ""; }

  /** The words for the status bar and the panel header. */
  headline(): string {
    const s = this.state;
    const top = this.top;
    if (s.status === "paused" && top) return dt("debug.status.paused", { name: `${baseName(top.path ?? "") || top.name}:${top.line}` });
    if (s.status === "running") return dt("debug.status.running");
    if (s.status === "starting") return s.detail ? debugWords(s.detail) : dt("debug.status.starting");
    if (s.status === "ended") return s.detail ? debugWords(s.detail) : dt("debug.status.ended");
    return "";
  }
}
export const debug = new DebugStore();
