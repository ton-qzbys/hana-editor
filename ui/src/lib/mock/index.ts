import type { TestResult, Api, BlameLine, BranchInfo, ChangedFile, CommitInfo, EditorError, EventName, EventPayloads, FileContent, FileNode, ImportResult, OpenLink, ProjectInfo, Settings } from "../contract";
import { DEFAULT_SETTINGS } from "../contract";
import { THEME_LIST } from "../themes/list";
import { FILES, GIT_MARKS, RECENT, ROOT } from "./demo";
import { harnessMock } from "./harness";
import * as L2 from "./search";

const SETTINGS_KEY = "editor.mock.settings";

const fail = (kind: EditorError["kind"], detail?: string): Promise<never> => Promise.reject({ kind, detail } satisfies EditorError);
const notBuilt = (): Promise<never> => fail("not_built", "engine.notBuilt");

const mockText = (path: string): string => FILES[path.startsWith(ROOT) ? path.slice(ROOT.length + 1) : path] ?? "";
/** The identifier under a 0-based line / column of a demo file. */
function mockWord(path: string, line: number, col: number): string {
  const l = mockText(path).split("\n")[line] ?? "";
  return [...l.matchAll(/[A-Za-z_$][\w$]*/g)].find((m) => m.index! <= col && col <= m.index! + m[0].length)?.[0] ?? "";
}
/** Every spot (0-based line, column) of that identifier in the demo file. */
function mockWordSpots(path: string, line: number, col: number): [number, number][] {
  const w = mockWord(path, line, col);
  if (!w) return [];
  const out: [number, number][] = [];
  mockText(path).split("\n").forEach((l, i) => { for (const m of l.matchAll(new RegExp(`(?<![\\w$])${w.replace(/\$/g, "\\$")}(?![\\w$])`, "g"))) out.push([i, m.index!]); });
  return out;
}

/** Symbols of a demo Java file found by a light scan: the class, then its methods (the mock has no helper). */
function mockSymbols(path: string): import("../contract").DocSymbol[] {
  if (!path.endsWith(".java")) return [];
  const lines = mockText(path).split("\n");
  const out: import("../contract").DocSymbol[] = [];
  let cls = -1;
  lines.forEach((l, i) => {
    const c = l.match(/^(public\s+)?(final\s+)?(class|interface|enum|record)\s+(\w+)/);
    if (c) { cls = out.length; out.push({ name: c[4], kind: c[3] === "interface" ? "interface" : "class", detail: null, depth: 0, start_line: i, line: i, col: l.indexOf(c[4]), end_line: lines.length - 1, end_col: 1 }); return; }
    const m = cls >= 0 && l.match(/^\s{2,4}(public|private|protected)?\s*(static\s+)?[\w<>\[\], ?]+\s+(\w+)\s*\([^;]*$/);
    if (m && !/\b(new|return|else|if|for|while)\b/.test(l)) {
      let end = i; let depth = 0; let seen = false;
      for (let j = i; j < lines.length; j++) { for (const ch of lines[j]) { if (ch === "{") { depth++; seen = true; } else if (ch === "}") depth--; } if (seen && depth <= 0) { end = j; break; } }
      out.push({ name: m[3], kind: "method", detail: null, depth: 1, start_line: i, line: i, col: l.indexOf(m[3] + "("), end_line: end, end_col: 3 });
    }
  });
  return out;
}

/** One level of the demo tree under `dir` (a path relative to the root), folders first. */
const emptyDirs = new Set<string>();
const encodings = new Map<string, string>();
const eols = new Map<string, string>();
const trash = new Map<string, { files: Record<string, string>; dirs: string[] }>();
/** What the mock was asked to save (the e2e reads it through `window.__editorMock`). */
const saves: { path: string; encoding: string; lineEnding: string }[] = [];
const relPath = (p: string) => (p.startsWith(ROOT) ? p.slice(ROOT.length + 1) : p);
function listDir(dir: string): FileNode[] {
  const prefix = dir ? dir + "/" : "";
  const seen = new Map<string, FileNode>();
  for (const p of [...Object.keys(FILES), ...[...emptyDirs].map((d) => d + "/.")]) {
    if (!p.startsWith(prefix)) continue;
    const rest = p.slice(prefix.length);
    const first = rest.split("/")[0];
    if (first === ".") continue;
    const isDir = rest.includes("/");
    const path = prefix + first;
    if (!seen.has(path)) seen.set(path, { name: first, path, is_dir: isDir, git: isDir ? null : GIT_MARKS[path] ?? null, ignored: first === "build" || first === ".env" });
  }
  return [...seen.values()].sort((a, b) => Number(b.is_dir) - Number(a.is_dir) || a.name.localeCompare(b.name));
}

/** The browser mock: the same `Api` the Tauri shell gives, answered from the demo project. Commands of lanes that have not landed
 *  answer `not_built`, exactly like the real core. */
export function createMockApi(): Api {
  const listeners = new Map<EventName, Set<(p: never) => void>>();
  const emit = <E extends EventName>(name: E, payload: EventPayloads[E]) => listeners.get(name)?.forEach((h) => (h as (p: EventPayloads[E]) => void)(payload));
  const on = <E extends EventName>(name: E) => (handler: (p: EventPayloads[E]) => void) => {
    const set = listeners.get(name) ?? new Set();
    set.add(handler as (p: never) => void);
    listeners.set(name, set);
    return Promise.resolve(() => set.delete(handler as (p: never) => void));
  };
  // `?scene=no-jdk` / `no-harness` / `no-key` (the mock only): look at those empty states
  const scene = typeof location !== "undefined" ? new URLSearchParams(location.search).get("scene") : null;
  const pendingLinks: OpenLink[] = [];
  // the browser mock has a test hook for `hanaeditor://` links: window.__mockOpenLink({ path, line, col, error }). Like the core: a
  // link waits until the UI has called `takeOpenLinks`, after that it comes as a `link_open` event with the link as payload.
  let linkUiReady = false;
  (globalThis as unknown as Record<string, unknown>).__mockOpenLink = (l: Partial<OpenLink>) => {
    const link = { path: null, line: null, col: null, error: null, ...l };
    if (linkUiReady) emit("link_open", link as OpenLink); else pendingLinks.push(link);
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
  // the mock starts past the first run, so every other screen is one click away; `?scene=first-run` starts it
  const saved = (): Settings => {
    try { return { ...DEFAULT_SETTINGS, onboarded: scene !== "first-run", ...JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? "{}") }; } catch { return { ...DEFAULT_SETTINGS }; }
  };
  // L7: the AI server is a switch + a key in the mock; nothing listens
  let mcpOn = false;
  let mcpKey = "hek_" + "0123456789abcdef".repeat(4);
  const mcpLog = [
    { when: "2026-12-12 03:04:05", tool: "editor_state", ok: true },
    { when: "2026-12-12 03:04:41", tool: "editor_run", ok: false },
  ];
  const mcpStatus = () => ({ enabled: mcpOn, port: 47645, listening: mcpOn, key_set: true, address: mcpOn ? "http://127.0.0.1:47645/mcp" : null, key: mcpOn ? mcpKey : null, problem: null });
  let javaChoice = "~/.jdks/temurin-17.0.11";
  const javaOverview = () => {
    const jdks = [
      { path: "C:/Program Files/Java/jdk-11", version: "11.0.20", vendor: "Oracle" },
      { path: "~/.jdks/temurin-17.0.11", version: "17.0.11", vendor: "Temurin" },
      { path: "C:/Program Files/Java/jdk-21", version: "21.0.2", vendor: "Oracle" },
    ];
    const chosen = jdks.find((j) => j.path === javaChoice)!;
    const ok = parseInt(chosen.version) >= 17;
    return {
      jdks, project_java: chosen.path, wants: "17",
      uses: ["helper", "run", "gradle", "terminal"].map((what) => ({ what, java: chosen.version, ok })).concat([{ what: "outside_terminal", java: "11.0.20", ok: parseInt(chosen.version) === 11 }]),
    };
  };
  const services = ["order-service:8081", "payment-service:8082", "notification-service:8083", "gateway:8080"].map((x) => {
    const [name, port] = x.split(":");
    return { id: name, name, path: `${ROOT}/${name}`, port: Number(port), profiles: ["local", "dev", "sit", "uat"], chosen: [] as string[] };
  });
  const live = new Map<string, { id: string; timers: number[] }>();
  let runCount = 0;
  let lastTests: TestResult[] = [];
  let graphMock: Promise<Partial<Api>> | null = null;
  const base: Partial<Api> = {
    listServices: async () => services.map((s) => ({ ...s })),
    runService: async (serviceId, profiles) => {
      const s = services.find((x) => x.id === serviceId);
      if (!s) return fail("not_found", serviceId);
      s.chosen = profiles;
      const run_id = `run-${++runCount}`;
      const script: [string, string][] = [
        ["plain", `> Task :${s.name}:bootRun`], ["info", `2026-12-11 14:02:03.101  INFO 1 --- [main] Starting ${s.name} using Java 17.0.11`],
        ["info", `The following ${profiles.length || "no"} profile(s) active: "${profiles.join(",")}"`], ["info", "HikariPool-1 - Start completed."],
        ["warn", "spring.jpa.open-in-view is enabled by default"], ["info", `Tomcat started on port ${s.port} (http)`],
      ];
      const timers = script.map(([level, text], i) => window.setTimeout(() => emit("run_output", { run_id, lines: [{ level, text }], exited: null }), 30 * (i + 1)));
      live.set(run_id, { id: serviceId, timers });
      return { run_id };
    },
    stopService: async (runId) => {
      const r = live.get(runId);
      if (!r) return fail("not_found", runId);
      r.timers.forEach((t) => clearTimeout(t));
      live.delete(runId);
      emit("run_output", { run_id: runId, lines: [], exited: 143 });
    },
    runTests: async ({ service_id, filter }) => {
      const run_id = `run-${++runCount}`;
      const all = [
        { class: "com.acme.order.api.OrderControllerTest", name: "create_returns201", status: "failed", millis: 300, expected: "201 Created", actual: "200 OK", path: "src/test/java/com/acme/order/api/OrderControllerTest.java", line: 21 },
        { class: "com.acme.order.api.OrderControllerTest", name: "create_withoutCustomer_returns400", status: "passed", millis: 200, expected: null, actual: null, path: "src/test/java/com/acme/order/api/OrderControllerTest.java", line: null },
        { class: "com.acme.order.api.OrderControllerTest", name: "getOrder_returns200", status: "passed", millis: 400, expected: null, actual: null, path: "src/test/java/com/acme/order/api/OrderControllerTest.java", line: null },
      ];
      const picked = filter ? all.filter((r) => `${r.class}.${r.name}`.startsWith(filter) || r.class === filter) : all;
      lastTests = picked;
      void service_id;
      picked.forEach((result, i) => window.setTimeout(() => emit("test_result", { run_id, result, finished: i === picked.length - 1 }), 40 * (i + 1)));
      return { run_id };
    },
    testResults: async () => lastTests,
    rerunFailed: async () => {
      const run_id = `run-${++runCount}`;
      const failed = lastTests.filter((r) => r.status === "failed");
      window.setTimeout(() => emit("test_result", { run_id, result: { ...failed[0], status: "passed", expected: null, actual: null }, finished: true }), 40);
      lastTests = [{ ...failed[0], status: "passed", expected: null, actual: null }];
      return { run_id };
    },
    runLog: async () => ({ lines: [], next: 0 }),
    appInfo: async () => ({ name: "Hana Editor", version: __EDITOR_VERSION__, data_dir: "(browser mock)" }),
    getSettings: async () => saved(),
    saveSettings: async (s) => { localStorage.setItem(SETTINGS_KEY, JSON.stringify(s)); return s; },
    openFolder: async (path): Promise<ProjectInfo> => ({ path: path || ROOT, name: (path || ROOT).split("/").pop()!, branch: "feature/ORD-412-create-order", java: "17" }),
    closeFolder: async () => {},
    recentProjects: async () => RECENT,
    forgetRecent: async () => {},
    listDir: async (path) => listDir(path.startsWith(ROOT) ? path.slice(ROOT.length + 1) : path),
    readFile: async (path): Promise<FileContent> => {
      const text = FILES[relPath(path)];
      if (text === undefined) return fail("not_found", path);
      return { path, text, encoding: encodings.get(relPath(path)) ?? "UTF-8", line_ending: eols.get(relPath(path)) ?? "LF", read_only: relPath(path).endsWith(".log"), size: text.length };
    },
    saveFile: async (path, text, encoding, lineEnding) => {
      FILES[relPath(path)] = text;
      encodings.set(relPath(path), encoding);
      eols.set(relPath(path), lineEnding);
      saves.push({ path: relPath(path), encoding, lineEnding });
    },
    createEntry: async (path, isDir) => {
      const p = relPath(path);
      if (FILES[p] !== undefined || emptyDirs.has(p)) return fail("file", "engine.alreadyExists");
      if (isDir) emptyDirs.add(p); else FILES[p] = "";
    },
    renameEntry: async (from, to) => {
      const a = relPath(from), b = relPath(to);
      if (FILES[b] !== undefined) return fail("file", "engine.alreadyExists");
      for (const k of Object.keys(FILES)) if (k === a || k.startsWith(a + "/")) { FILES[b + k.slice(a.length)] = FILES[k]; delete FILES[k]; }
      for (const d of [...emptyDirs]) if (d === a || d.startsWith(a + "/")) { emptyDirs.delete(d); emptyDirs.add(b + d.slice(a.length)); }
    },
    deleteEntry: async (path) => {
      const a = relPath(path);
      const taken: Record<string, string> = {};
      for (const k of Object.keys(FILES)) if (k === a || k.startsWith(a + "/")) { taken[k] = FILES[k]; delete FILES[k]; }
      const dirs = [...emptyDirs].filter((d) => d === a || d.startsWith(a + "/"));
      dirs.forEach((d) => emptyDirs.delete(d));
      const token = `trash-${trash.size + 1}`;
      trash.set(token, { files: taken, dirs });
      return token;
    },
    undoDelete: async (token) => {
      const t = trash.get(token);
      if (!t) return fail("not_found", token);
      Object.assign(FILES, t.files);
      t.dirs.forEach((d) => emptyDirs.add(d));
      trash.delete(token);
    },
    lspSync: async () => {},
    lspStatus: async () => {
      const blocked = new URLSearchParams(location.search).get("scene") === "java-blocked";
      return [
        blocked
          ? { language: "java", state: "failed", detail: "engine.lsp.downloadFailed:hana-harness.cortexboxai.com,github.com", ram_mb: null, idle_seconds: null }
          : { language: "java", state: "ready", detail: null, ram_mb: 612, idle_seconds: 40 },
        { language: "typescript", state: "off", detail: null, ram_mb: null, idle_seconds: null },
        { language: "html", state: "starting", detail: "engine.lsp.downloading:40", ram_mb: null, idle_seconds: null },
        { language: "css", state: "off", detail: null, ram_mb: null, idle_seconds: null },
      ];
    },
    lspComplete: async (path) => path.endsWith(".java") ? [
      { label: "findById", kind: "method", detail: "Optional<OrderDto>", doc: "Finds one order by its id.", insert: "findById" },
      { label: "findAll", kind: "method", detail: "List<OrderDto>", doc: null, insert: "findAll" },
      { label: "create", kind: "method", detail: "OrderDto", doc: null, insert: "create" },
    ] : [],
    lspHover: async (path) => path.endsWith(".java") ? { text: "OrderService orderService\n\nHandles creating and finding orders." } : null,
    lspDefinition: async (path) => path.endsWith(".java") ? [{ path: "src/main/java/com/acme/order/service/OrderService.java", line: 0, col: 0 }] : [],
    lspReferences: async (path, line, col) => mockWordSpots(path, line, col).map(([l, c]) => ({ path, line: l, col: c })),
    lspRename: async (path, line, col, newName) => {
      const spots = mockWordSpots(path, line, col);
      const len = mockWord(path, line, col).length;
      return { files: [{ path, edits: spots.map(([l, c]) => ({ line: l, col: c, end_line: l, end_col: c + len, new_text: newName })) }] };
    },
    lspSymbols: async (path) => mockSymbols(path),
    lspImplementation: async (path, line, col) => path.endsWith(".java") && mockWord(path, line, col) ? [{ path: "src/main/java/com/acme/order/service/OrderService.java", line: 12, col: 13 }] : [],
    lspCodeActions: async (path, line) => path.endsWith(".java") && mockText(path).split("\n")[line]?.includes("List<") ? [{ title: "Import java.util.List", kind: "quickfix", preferred: true, edits: { files: [{ path, edits: [{ line: 1, col: 0, end_line: 1, end_col: 0, new_text: "import java.util.List;\n" }] }] } }] : [],
    lspHierarchy: async (path, line, col, direction) => (direction === "incoming" || direction === "subtypes") && mockWord(path, line, col) ? [{ name: "OrderController.create", detail: "OrderController", kind: "method", path: "src/main/java/com/acme/order/api/OrderController.java", line: 30, col: 14 }] : [],
    lspFormat: async (path) => ({ files: [{ path, edits: [{ line: 10, col: 0, end_line: 11, end_col: 0, new_text: "" }] }] }),
    lspInstall: async (_l, archive, accept) => {
      if (archive.includes("wrong")) return fail("language_helper", "engine.lsp.badArchive");
      if (archive.includes("other") && !accept) return fail("language_helper", "engine.lsp.hashDiffers");
    },
    searchFiles: L2.searchFiles, searchText: L2.searchText, cancelSearch: async () => {}, replacePreview: L2.replacePreview, replaceApply: L2.replaceApply,
    undoReplace: L2.undoReplace, searchSymbols: L2.searchSymbols, listCommands: L2.listCommands,
    listProblems: async () => [
      { path: "src/main/java/com/acme/order/api/OrderController.java", line: 24, col: 8, severity: "error", message: "Cannot find symbol: method toCommand() in CreateOrderRequest", source: "Java" },
      { path: "src/main/java/com/acme/order/api/OrderController.java", line: 2, col: 0, severity: "warning", message: "The import org.springframework.http.ResponseEntity is never used", source: "Java" },
    ],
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
    javaOverview: async () => scene === "no-jdk" ? { jdks: [], project_java: null, wants: "17", uses: [] } : javaOverview(),
    setProjectJava: async (path) => { javaChoice = path; return javaOverview(); },
    listThemes: async () => THEME_LIST.map(({ id, name, dark }) => ({ id, name, dark })),
    importVscode: async (): Promise<ImportResult> => ({
      found: true, keymap: "vscode", font_size: 14, font_family: "JetBrains Mono", tab_size: 4, theme_name: "One Dark Pro", editor_theme: "one-dark",
      recent: ["c:/work/order-service", "c:/work/payment-service", "c:/work/gateway", "c:/work/web-shop", "c:/work/notify", "c:/work/docs"],
      keys: [{ command: "file.quickOpen", key: "Mod+Alt+P" }, { command: "editor.duplicateLine", key: "Mod+Shift+D" }], keys_skipped: 12, extensions: 23,
    }),
    ...harnessMock((name, payload) => emit(name as EventName, payload as never), scene),
    takeOpenLinks: async () => { linkUiReady = true; return pendingLinks.splice(0); },
    mcpStatus: async () => mcpStatus(),
    mcpSetEnabled: async (enabled) => { mcpOn = enabled; localStorage.setItem(SETTINGS_KEY, JSON.stringify({ ...saved(), mcp_enabled: enabled })); return mcpStatus(); },
    mcpNewKey: async () => { mcpKey = "hek_" + Math.random().toString(16).slice(2).padEnd(64, "0").slice(0, 64); return mcpKey; },
    mcpReadLog: async () => mcpLog,
    publishState: async () => {},
    // ?update=offer: a newer build on the site; ?update=failed: the last quiet install did not take
    checkUpdate: async () => {
      await new Promise((r) => setTimeout(r, 200));
      return new URLSearchParams(location.search).get("update") === "offer"
        ? { available: true, version: "0.1.1", notes: "- เปิดโปรเจกต์ใหญ่ได้เร็วขึ้น\n- แก้ปุ่มลัดที่ชนกันตอนย้ายมาจาก IntelliJ" }
        : { available: false, version: null, notes: null };
    },
    installUpdate: async () => {
      for (let d = 0; d <= 4; d++) { await new Promise((r) => setTimeout(r, 60)); emit("update_progress", { downloaded: d * 2_500_000, total: 10_000_000 }); }
    },
    updateLastFailure: async () => (new URLSearchParams(location.search).get("update") === "failed" ? "0.1.1" : null),
  };
  if (typeof window !== "undefined") {
    (window as unknown as { __editorMock: unknown }).__editorMock = {
      /** Another program changed a file: the text on "disk" changes and the watcher event arrives. */
      touch: (path: string, text: string) => { FILES[path] = text; emit("file_changed", { path, kind: "modified" }); },
      saves: () => saves,
      read: (path: string) => FILES[path],
    };
  }
  return new Proxy(base as Api, {
    get(target, prop: string) {
      if (prop in target) return (target as unknown as Record<string, unknown>)[prop];
      // the Git graph's sample history is its own chunk: it loads the first time the graph asks (first paint stays small)
      if (/^git(Graph|Commit[FD]|Hist|Stash|Merge|Confl|Action)/.test(prop)) return (...a: unknown[]) => (graphMock ??= import("./gitGraph").then((m) => m.gitGraphMock({ get: () => branch, set: (b) => { branch = b; } })).then((m) => m))!.then((m) => (m as never as Record<string, (...x: unknown[]) => unknown>)[prop](...a));
      if (/^on[A-Z]/.test(prop)) return on(prop.slice(2).replace(/^./, (c) => c.toLowerCase()).replace(/[A-Z]/g, (c) => "_" + c.toLowerCase()) as EventName);
      return notBuilt;
    },
  });
}
