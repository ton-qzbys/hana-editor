import type { TestResult } from "./contract";
import { app } from "./state.svelte";
import { run } from "./run.svelte";

/** L4 tests: the last test run of the open project, its results by class, and what the gutter shows. Results arrive as `test_result` events. */
class TestState {
  runId = $state<string | null>(null);
  serviceId = $state<string | null>(null);
  running = $state(false);
  results = $state<TestResult[]>([]);
  selected = $state<string | null>(null);
  error = $state<string | null>(null);
  startedAt = $state(0);
  seconds = $state<number | null>(null);
  private listening = false;

  async init() {
    if (this.listening) return;
    this.listening = true;
    await app.api.onTestResult((p) => {
      if (p.run_id !== this.runId) return;
      this.results = [...this.results, p.result];
      if (p.finished) this.finish();
    });
    await app.api.onRunOutput((p) => {
      if (p.run_id === this.runId && p.exited !== null && this.running) this.finish();
    });
  }
  private finish() { this.running = false; this.seconds = Math.max(0, Math.round((Date.now() - this.startedAt) / 100) / 10); }

  key = (r: TestResult) => `${r.class}#${r.name}`;
  get passed() { return this.results.filter((r) => r.status === "passed").length; }
  get failed() { return this.results.filter((r) => r.status === "failed").length; }
  get classes(): { name: string; short: string; tests: TestResult[]; failed: number; millis: number }[] {
    const map = new Map<string, TestResult[]>();
    for (const r of this.results) map.set(r.class, [...(map.get(r.class) ?? []), r]);
    return [...map].map(([name, tests]) => ({ name, short: name.split(".").pop() ?? name, tests, failed: tests.filter((x) => x.status === "failed").length, millis: tests.reduce((a, x) => a + x.millis, 0) }));
  }
  get current(): TestResult | null { return this.results.find((r) => this.key(r) === this.selected) ?? null; }

  /** The service a test belongs to: the one whose folder holds the file, else the chosen one, else the first. */
  serviceFor(path: string | null): string | null {
    const hit = path ? run.services.find((s) => s.id !== "." && (path.startsWith(s.id + "/") || path.includes("/" + s.id + "/"))) : undefined;
    return hit?.id ?? run.selected ?? run.services[0]?.id ?? null;
  }

  async start(serviceId: string | null, filter: string | null) {
    if (!serviceId || this.running) return;
    await this.init();
    this.error = null;
    try {
      const info = await app.api.runTests({ service_id: serviceId, filter });
      this.runId = info.run_id; this.serviceId = serviceId; this.running = true; this.results = []; this.selected = null; this.startedAt = Date.now(); this.seconds = null;
      app.bottom = "tests";
    } catch (e) { this.error = (e as { detail?: string })?.detail?.split(":")[0] ?? (e as { kind?: string })?.kind ?? "internal"; }
  }
  runAll(serviceId?: string | null) { return this.start(serviceId ?? this.serviceId ?? run.selected ?? run.services[0]?.id ?? null, null); }
  async rerunFailed() {
    if (!this.runId || this.running || !this.failed) return;
    try {
      const info = await app.api.rerunFailed(this.runId);
      this.runId = info.run_id; this.running = true; this.results = []; this.selected = null; this.startedAt = Date.now(); this.seconds = null;
    } catch (e) { this.error = (e as { detail?: string })?.detail?.split(":")[0] ?? "internal"; }
  }

  /** The state of a class or one of its methods for the gutter: "passed" | "failed" | "skipped" | null (not run). */
  statusOf(cls: string, method?: string): "passed" | "failed" | "skipped" | null {
    const rs = this.results.filter((r) => r.class === cls && (method === undefined || r.name === method));
    if (!rs.length) return null;
    return rs.some((r) => r.status === "failed") ? "failed" : rs.every((r) => r.status === "skipped") ? "skipped" : "passed";
  }
}
export const tests = new TestState();
