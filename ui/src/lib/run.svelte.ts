import type { RunLine, Service } from "./contract";
import { app } from "./state.svelte";

export interface RunView { runId: string; lines: RunLine[]; exited: number | null; next: number }

/** L4 Run: the services of the open folder, their chosen profiles and the log of each run. Output arrives as `run_output` events. */
class RunState {
  services = $state<Service[]>([]);
  runs = $state<Record<string, RunView>>({});
  selected = $state<string | null>(null);
  profileFor = $state<string | null>(null);
  /** The newest run id (published for the AI's `editor_run_log`). */
  lastRunId = $state<string | null>(null);
  error = $state<string | null>(null);
  private listening = false;

  async load() {
    if (!this.listening) {
      this.listening = true;
      await app.api.onRunOutput((p) => this.onOutput(p.run_id, p.lines, p.exited));
    }
    try { this.services = await app.api.listServices(); this.error = null; } catch (e) { this.services = []; this.error = (e as { kind?: string })?.kind ?? "internal"; }
    if (!this.selected || !(this.services.some((s) => s.id === this.selected) || this.selected in this.runs)) this.selected = this.services[0]?.id ?? null;
  }

  private onOutput(runId: string, lines: RunLine[], exited: number | null) {
    const id = Object.keys(this.runs).find((k) => this.runs[k].runId === runId);
    if (!id) return;
    const r = this.runs[id];
    this.runs[id] = { ...r, lines: [...r.lines, ...lines].slice(-5000), exited: exited ?? r.exited };
    if (exited !== null) void this.load();
    else if (lines.some((l) => /started on port/.test(l.text))) void this.refreshPorts();
  }
  private async refreshPorts() { this.services = await app.api.listServices(); }

  running(id: string): boolean { const r = this.runs[id]; return !!r && r.exited === null; }
  service(id: string | null): Service | undefined { return this.services.find((s) => s.id === id); }

  async start(id: string, profiles?: string[]) {
    const s = this.service(id);
    if (!s || this.running(id)) return;
    const chosen = profiles ?? s.chosen;
    this.error = null;
    try {
      const info = await app.api.runService(id, chosen);
      this.runs[id] = { runId: info.run_id, lines: [], exited: null, next: 0 };
      this.lastRunId = info.run_id;
      this.selected = id;
      app.bottom = "run";
      this.services = this.services.map((x) => (x.id === id ? { ...x, chosen } : x));
    } catch (e) { this.error = (e as { detail?: string })?.detail?.split(":")[0] ?? (e as { kind?: string })?.kind ?? "internal"; }
  }
  /** Runs one Gradle task of a service as its own run (`task:<service>:<task>`): its output goes to the Run tab like a service's. */
  async startTask(serviceId: string, task: string) {
    const id = `task:${serviceId}:${task}`;
    if (this.running(id)) { this.selected = id; app.bottom = "run"; return; }
    this.error = null;
    try {
      const info = await app.api.runGradleTask(serviceId, task);
      this.runs[id] = { runId: info.run_id, lines: [], exited: null, next: 0 };
      this.lastRunId = info.run_id;
      this.selected = id;
      app.bottom = "run";
    } catch (e) { this.error = (e as { detail?: string })?.detail?.split(":")[0] ?? (e as { kind?: string })?.kind ?? "internal"; }
  }
  /** `task:order-service:bootJar` → "bootJar · order-service"; a service id → null. */
  taskTitle(id: string | null): string | null {
    const m = id?.match(/^task:(.*?):([^:]+)$/);
    return m ? `${m[2]} · ${m[1] === "." ? "" : m[1]}`.replace(/ · $/, "") : null;
  }
  async stop(id: string) { const r = this.runs[id]; if (r && r.exited === null) await app.api.stopService(r.runId); }

  /** Picks or drops a profile; a running service keeps its profiles until the next start. */
  toggleProfile(id: string, profile: string) {
    this.services = this.services.map((s) => (s.id === id ? { ...s, chosen: s.chosen.includes(profile) ? s.chosen.filter((p) => p !== profile) : [...s.chosen, profile] } : s));
  }
}
export const run = new RunState();
