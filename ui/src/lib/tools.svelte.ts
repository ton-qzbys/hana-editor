import type { EditorError, Endpoint, GradleTask, HttpFile, HttpResponse } from "./contract";
import { app } from "./state.svelte";
import { run } from "./run.svelte";
import { t, type MsgKey } from "./i18n";
import { tt, type ToolsKey } from "./toolsWords";
import { TOOLS_TH } from "../i18n/parts/tools.th";

export type ToolsTab = "endpoints" | "requests" | "gradle";

/** A failed command in plain words: the core's `engine.*` key (a `:detail` tail is the `{detail}` of the line), else the line of its kind. */
export function toolWords(e: unknown): string {
  const err = (e && typeof e === "object" && "kind" in e ? e : { kind: "internal" }) as EditorError;
  const d = err.detail ?? "";
  if (d.startsWith("engine.")) {
    const [key, ...rest] = d.split(":");
    return key in TOOLS_TH ? tt(key as ToolsKey, { detail: rest.join(":") }) : t(key as MsgKey, { detail: rest.join(":") });
  }
  return t(`error.${err.kind}` as MsgKey);
}

/** Turns an endpoint into a request the user can edit and send: `{id}` in the path becomes the variable `{{id}}` (asked for if missing),
 *  `{{baseUrl}}` is the service's address for the chosen profile, and a body method starts with a JSON body. */
export function draftFor(e: Pick<Endpoint, "method" | "path" | "handler">): string {
  const method = e.method === "ANY" ? "GET" : e.method;
  const path = e.path.replace(/\{([^}/]+)\}/g, "{{$1}}");
  const body = ["POST", "PUT", "PATCH"].includes(method);
  return `### ${e.handler || `${method} ${e.path}`}\n${method} {{baseUrl}}${path}\nAccept: application/json\n${body ? "Content-Type: application/json\n\n{\n  \n}\n" : ""}`;
}

/** B6: the project's tools: Spring endpoints, `.http` request files with a response viewer, and Gradle tasks. Everything is read when its
 *  tab is opened, never at start-up. */
class ToolsState {
  tab = $state<ToolsTab>("endpoints");
  endpoints = $state<Endpoint[]>([]);
  endpointsError = $state("");
  endpointsLoaded = $state(false);
  files = $state<HttpFile[]>([]);
  filesError = $state("");
  filesLoaded = $state(false);
  /** The service whose variables, port and Gradle tasks are used. */
  service = $state<string | null>(null);
  profile = $state("");
  tasks = $state<GradleTask[]>([]);
  tasksFor = $state<string | null>(null);
  tasksBusy = $state(false);
  tasksError = $state("");
  /** The request in the Request tab: a draft the user edits, or a saved one (`source`). */
  draft = $state("");
  source = $state<{ path: string; index: number; name: string; method: string; url: string; line: number } | null>(null);
  response = $state<HttpResponse | null>(null);
  sending = $state(false);
  sendError = $state("");
  saved = $state("");

  get services() { return run.services; }
  get current() { return run.service(this.service ?? run.selected) ?? run.services[0]; }
  get profiles(): string[] { return this.current?.profiles ?? []; }

  /** Reads what the open tab needs (once; `refresh` reads again). */
  async open(tab: ToolsTab = this.tab, refresh = false) {
    this.tab = tab;
    if (!this.service) this.service = run.selected ?? run.services[0]?.id ?? null;
    if (tab === "endpoints" && (!this.endpointsLoaded || refresh)) await this.loadEndpoints();
    if (tab === "requests" && (!this.filesLoaded || refresh)) await this.loadFiles();
    if (tab === "gradle" && (this.tasksFor !== this.current?.id || refresh)) await this.loadTasks(refresh);
  }

  async loadEndpoints() {
    this.endpointsError = "";
    try { this.endpoints = await app.api.listEndpoints(); this.endpointsLoaded = true; } catch (e) { this.endpoints = []; this.endpointsError = toolWords(e); }
  }
  async loadFiles() {
    this.filesError = "";
    try { this.files = await app.api.httpFiles(); this.filesLoaded = true; } catch (e) { this.files = []; this.filesError = toolWords(e); }
  }
  async loadTasks(refresh = false) {
    const id = this.current?.id;
    if (!id) { this.tasks = []; this.tasksFor = null; return; }
    this.tasksBusy = true;
    this.tasksError = "";
    try { this.tasks = await app.api.gradleTasks(id, refresh); this.tasksFor = id; } catch (e) { this.tasks = []; this.tasksFor = id; this.tasksError = toolWords(e); }
    this.tasksBusy = false;
  }
  async runTask(task: string) {
    const id = this.current?.id;
    if (id) await run.startTask(id, task);
  }

  /** "Try": the endpoint becomes a draft in the Request tab (nothing is sent until the user presses Send). */
  try(e: Endpoint) {
    this.service = e.service_id;
    this.draft = draftFor(e);
    this.source = null;
    this.response = null;
    this.sendError = "";
    this.saved = "";
    app.requestTab = true;
    app.bottom = "request";
  }
  /** A saved request of a `.http` file: it is sent from the file as it is (the file's own variables apply); to change it, edit the file. */
  openRequest(path: string, req: { index: number; name: string; method: string; url: string; line: number }) {
    this.draft = "";
    this.source = { path, ...req };
    this.response = null;
    this.sendError = "";
    this.saved = "";
    app.requestTab = true;
    app.bottom = "request";
  }

  async send() {
    if (this.sending || (!this.source && !this.draft.trim())) return;
    this.sending = true;
    this.sendError = "";
    try {
      this.response = await app.api.httpSend({ path: this.source?.path ?? null, index: this.source?.index ?? 0, text: this.source ? null : this.draft, profile: this.profile || null, service_id: this.current?.id ?? null });
    } catch (e) { this.response = null; this.sendError = toolWords(e); }
    this.sending = false;
  }

  /** Keeps the draft in the project: appended to `http/requests.http` (made when missing), so the team can send it too. */
  async saveDraft() {
    const path = "http/requests.http";
    let before = "";
    try { before = (await app.api.readFile(path)).text; } catch { before = ""; }
    const text = (before ? before.trimEnd() + "\n\n" : "") + (this.draft.trimStart().startsWith("###") ? "" : "###\n") + this.draft.trimEnd() + "\n";
    try {
      if (!before) await app.api.createEntry(path, false).catch(() => {});
      await app.api.saveFile(path, text, "UTF-8", "LF");
      this.saved = path;
      this.filesLoaded = false;
      if (this.tab === "requests") void this.loadFiles();
    } catch (e) { this.sendError = toolWords(e); }
  }
}
export const tools = new ToolsState();
