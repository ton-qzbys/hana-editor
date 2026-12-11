import type { Api, BlameLine, BranchInfo, ChangedFile, CommitInfo, EditorError, EventName, EventPayloads, FileContent, FileNode, ProjectInfo, Settings } from "../contract";
import { DEFAULT_SETTINGS } from "../contract";
import { FILES, GIT_MARKS, RECENT, ROOT } from "./demo";

const SETTINGS_KEY = "editor.mock.settings";

const fail = (kind: EditorError["kind"], detail?: string): Promise<never> => Promise.reject({ kind, detail } satisfies EditorError);
const notBuilt = (): Promise<never> => fail("not_built", "engine.notBuilt");

/** One level of the demo tree under `dir` (a path relative to the root), folders first. */
function listDir(dir: string): FileNode[] {
  const prefix = dir ? dir + "/" : "";
  const seen = new Map<string, FileNode>();
  for (const p of Object.keys(FILES)) {
    if (!p.startsWith(prefix)) continue;
    const rest = p.slice(prefix.length);
    const first = rest.split("/")[0];
    const isDir = rest.includes("/");
    const path = prefix + first;
    if (!seen.has(path)) seen.set(path, { name: first, path, is_dir: isDir, git: isDir ? null : GIT_MARKS[path] ?? null });
  }
  return [...seen.values()].sort((a, b) => Number(b.is_dir) - Number(a.is_dir) || a.name.localeCompare(b.name));
}

/** The browser mock: the same `Api` the Tauri shell gives, answered from the demo project. Commands of lanes that have not landed
 *  answer `not_built`, exactly like the real core. */
export function createMockApi(): Api {
  const listeners = new Map<EventName, Set<(p: never) => void>>();
  const on = <E extends EventName>(name: E) => (handler: (p: EventPayloads[E]) => void) => {
    const set = listeners.get(name) ?? new Set();
    set.add(handler as (p: never) => void);
    listeners.set(name, set);
    return Promise.resolve(() => set.delete(handler as (p: never) => void));
  };
  const saved = (): Settings => {
    try { return { ...DEFAULT_SETTINGS, ...JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "{}") }; } catch { return { ...DEFAULT_SETTINGS }; }
  };
  // the sample repository: three changed files (one already staged), one commit ahead of the remote
  let branch = "feature/ORD-412-create-order";
  let ahead = 1;
  let shells = 0;
  let changed: ChangedFile[] = [
    { path: "src/main/java/com/acme/order/api/OrderController.java", status: "M", staged: false },
    { path: "src/main/java/com/acme/order/api/CreateOrderRequest.java", status: "A", staged: true },
    { path: "src/main/resources/application.properties", status: "M", staged: false },
  ];
  const commits: CommitInfo[] = [
    { id: "7f3e9c01", author: "Somchai", when: "2026-12-09 14:32", summary: "ORD-410 add order status enum" },
    { id: "55d2b8aa", author: "Malee", when: "2026-12-08 11:05", summary: "Merge branch 'develop'" },
  ];
  const base: Partial<Api> = {
    appInfo: async () => ({ name: "Hana Editor", version: __EDITOR_VERSION__, data_dir: "(browser mock)" }),
    getSettings: async () => saved(),
    saveSettings: async (s) => { localStorage.setItem(SETTINGS_KEY, JSON.stringify(s)); return s; },
    openFolder: async (path): Promise<ProjectInfo> => ({ path: path || ROOT, name: (path || ROOT).split("/").pop()!, branch: "feature/ORD-412-create-order", java: "17" }),
    closeFolder: async () => {},
    recentProjects: async () => RECENT,
    forgetRecent: async () => {},
    listDir: async (path) => listDir(path.startsWith(ROOT) ? path.slice(ROOT.length + 1) : path),
    readFile: async (path): Promise<FileContent> => {
      const text = FILES[path.startsWith(ROOT) ? path.slice(ROOT.length + 1) : path];
      if (text === undefined) return fail("not_found", path);
      return { path, text, encoding: "UTF-8", line_ending: "LF", read_only: false, size: text.length };
    },
    saveFile: async () => {},
    listProblems: async () => [],
    harnessStatus: async () => ({ running: true, chat_model: "Claude Sonnet", completion_model: "Claude Haiku", used_today: "12,400" }),
    gitStatus: async () => ({ branch, ahead, behind: 0, files: changed.map((f) => ({ ...f })) }),
    gitDiff: async (path, staged) => ({ path, hunks: path.endsWith("OrderController.java") && !staged ? [{ old_start: 22, new_start: 22, lines: [
      { kind: "context", text: "    @PostMapping" },
      { kind: "context", text: "    public ResponseEntity<OrderDto> create(@RequestBody CreateOrderRequest req) {" },
      { kind: "remove", text: "        var order = orderService." },
      { kind: "add", text: "        var order = orderService.create(req.toCommand());" },
      { kind: "add", text: "        return ResponseEntity.ok(order);" },
      { kind: "context", text: "    }" },
    ] }] : [{ old_start: 1, new_start: 1, lines: [{ kind: "add", text: "# changed in this sample" }] }] }),
    gitStage: async (paths) => { for (const f of changed) if (paths.includes(f.path)) f.staged = true; },
    gitUnstage: async (paths) => { for (const f of changed) if (paths.includes(f.path)) f.staged = false; },
    gitCommit: async (message) => {
      if (!message.trim()) return fail("git", "engine.gitEmptyMessage");
      commits.unshift({ id: "a1b2c3d4", author: "ต้นอ่อน", when: "2026-12-11 20:10", summary: message.split("\n")[0] });
      changed = changed.filter((f) => !f.staged);
      ahead += 1;
    },
    gitPush: async () => { ahead = 0; },
    gitPull: async () => {},
    gitBranches: async (): Promise<BranchInfo[]> => [{ name: branch, current: true, remote: false }, { name: "develop", current: false, remote: false }, { name: "main", current: false, remote: false }, { name: "origin/feature/ORD-413-cancel-order", current: false, remote: true }],
    gitSwitch: async (b) => { branch = b.replace(/^origin\//, ""); },
    gitBlame: async (_path, line): Promise<BlameLine> => (line === 26 ? { author: "", when: "", summary: "engine.gitUncommitted" } : { author: "Somchai", when: "2026-12-09 14:32", summary: "ORD-410 add order status enum" }),
    gitLog: async () => commits.slice(0, 8),
    terminalProfiles: async () => [
      { id: "powershell", name: "Windows PowerShell", available: true, path: "C:/Windows/System32/WindowsPowerShell/v1.0/powershell.exe", reason: null, level: "full", rcfile: null },
      { id: "git-bash", name: "Git Bash", available: true, path: "C:/Program Files/Git/bin/bash.exe", reason: null, level: "full", rcfile: null },
      { id: "pwsh", name: "PowerShell 7", available: false, path: null, reason: "not_found", level: "full", rcfile: null },
    ],
    terminalPrestart: async () => {},
    terminalOpen: async (profile) => { shells += 1; return { id: `t${shells}`, profile: profile ?? "powershell", name: profile === "git-bash" ? "Git Bash" : "Windows PowerShell", cwd: "C:\\work\\order-service", prestarted: false }; },
    terminalAttach: async () => ({ backlog: btoa("PS C:\\work\\order-service> java -version\r\nopenjdk version \"17.0.11\" 2024-04-16\r\nPS C:\\work\\order-service> "), exitCode: null, startMs: 14 }),
    terminalWrite: async (id, data) => {
      // a tiny fake shell: echo the keys, and answer Enter with a new prompt
      const text = data === "\r" ? "\r\nPS C:\\work\\order-service> " : data;
      for (const h of listeners.get("terminal") ?? []) (h as (p: unknown) => void)({ type: "output", data: { id, data: btoa(text) } });
    },
    terminalResize: async () => {},
    terminalClose: async () => {},
    javaOverview: async () => ({ jdks: [{ path: "~/.jdks/temurin-17", version: "17", vendor: "Temurin" }, { path: "C:/Program Files/Java/jdk-11", version: "11", vendor: "Oracle" }], project_java: "17", wants: "17", uses: [
      { what: "helper", java: "17", ok: true }, { what: "run", java: "17", ok: true }, { what: "gradle", java: "17", ok: true }, { what: "terminal", java: "17", ok: true }, { what: "outside_terminal", java: "11", ok: false },
    ] }),
    checkUpdate: async () => ({ kind: "none", version: null }),
    takeOpenLinks: async () => [],
  };
  return new Proxy(base as Api, {
    get(target, prop: string) {
      if (prop in target) return (target as unknown as Record<string, unknown>)[prop];
      if (/^on[A-Z]/.test(prop)) return on(prop.slice(2).replace(/^./, (c) => c.toLowerCase()).replace(/[A-Z]/g, (c) => "_" + c.toLowerCase()) as EventName);
      return notBuilt;
    },
  });
}
