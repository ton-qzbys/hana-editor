import type { LspServerState, Problem } from "./contract";
import { app } from "./state.svelte";
import { t, type MsgKey } from "./i18n";

/** The helper (server family) that answers a file, or null (no helper). Mirrors `convert::helper_for` in the core. */
export function helperOf(path: string): "java" | "typescript" | "html" | "css" | null {
  const ext = (path.split("/").pop() ?? "").split(".").pop()?.toLowerCase() ?? "";
  if (ext === "java") return "java";
  if (["ts", "tsx", "js", "jsx", "mjs", "cjs"].includes(ext)) return "typescript";
  if (ext === "html" || ext === "htm") return "html";
  if (["css", "scss", "less"].includes(ext)) return "css";
  return null;
}

/** A Spring `application*.properties` file: completion comes from the metadata index, no server (core: `spring::is_spring_properties`). */
export function isSpringProperties(path: string): boolean {
  const name = path.split("/").pop() ?? "";
  return name.endsWith(".properties") && (name.startsWith("application") || name.startsWith("bootstrap"));
}

export const hasHelper = (path: string): boolean => helperOf(path) !== null || isSpringProperties(path);

/** A words key the core sends, with an optional `:percent` tail (`engine.lsp.downloading:42`), in the chosen language. */
export function detailText(detail: string | null | undefined): string {
  if (!detail) return "";
  const [key, ...rest] = detail.split(":");
  const arg = rest.join(":");
  if (key === "engine.lsp.downloading") return arg ? `${t(key)} ${arg}%` : t(key);
  // a failure names the hosts that failed (`engine.lsp.downloadFailed:hana-harness.cortexboxai.com,github.com`)
  return arg ? t(key as MsgKey, { host: arg.split(",").join(", ") }) : t(key as MsgKey, { host: "" });
}

/** L3's state: what each language helper is doing and the problems they found. The core pushes `lsp_state`; problems are asked for. */
class LspState {
  servers = $state<LspServerState[]>([]);
  problems = $state<Problem[]>([]);
  private started = false;
  private timer: ReturnType<typeof setInterval> | undefined;

  async init() {
    if (this.started) return;
    this.started = true;
    await this.refreshServers();
    void app.api.onLspState((s) => {
      this.servers = [...this.servers.filter((x) => x.language !== s.language), s].sort((a, b) => order(a.language) - order(b.language));
      app.helperReady = this.servers.some((x) => x.language === "java" && x.state === "ready");
    });
  }

  async refreshServers() {
    this.servers = await app.api.lspStatus().catch(() => []);
    app.helperReady = this.servers.some((x) => x.language === "java" && x.state === "ready");
  }

  async refreshProblems() {
    this.problems = await app.api.listProblems().catch(() => []);
  }

  /** Ask for problems every two seconds while something shows them (the Problems tab or the editor's underlines). */
  private watchers = 0;
  watch(on: boolean) {
    this.watchers = Math.max(0, this.watchers + (on ? 1 : -1));
    on = this.watchers > 0;
    if (on && !this.timer) { void this.refreshProblems(); this.timer = setInterval(() => void this.refreshProblems(), 2000); }
    if (!on && this.timer) { clearInterval(this.timer); this.timer = undefined; }
  }

  forFile(path: string): Problem[] { return this.problems.filter((p) => p.path === path); }
  get errors(): number { return this.problems.filter((p) => p.severity === "error").length; }
  get warnings(): number { return this.problems.filter((p) => p.severity === "warning").length; }
  stateOf(language: string): LspServerState | undefined { return this.servers.find((s) => s.language === language); }

  async start(language: string) { await app.api.lspStart(language).catch(() => {}); await this.refreshServers(); }
  async stop(language: string) { await app.api.lspStop(language).catch(() => {}); await this.refreshServers(); }
}
const order = (l: string) => ["java", "typescript", "html", "css"].indexOf(l);
export const lsp = new LspState();
