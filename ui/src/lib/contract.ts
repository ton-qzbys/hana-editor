// The command contract between the UI and the core. Mirrors crates/editor-core/src/contract.rs (+ error.rs): a vitest checks the
// command list, the event list, the settings fields and the error kinds. Change both in the same PR.

import type { TerminalAttach, TerminalInfo, TerminalProfile } from "../hana-ui/lib/terminalTypes";

export const COMMANDS = [
  "app_info",
  "get_settings",
  "save_settings",
  "open_folder",
  "close_folder",
  "recent_projects",
  "forget_recent",
  "list_dir",
  "read_file",
  "save_file",
  "create_entry",
  "rename_entry",
  "copy_entry",
  "delete_entry",
  "undo_delete",
  "search_files",
  "search_text",
  "cancel_search",
  "replace_preview",
  "replace_apply",
  "undo_replace",
  "search_symbols",
  "list_commands",
  "lsp_install",
  "lsp_status",
  "lsp_start",
  "lsp_stop",
  "lsp_complete",
  "lsp_hover",
  "lsp_definition",
  "lsp_references",
  "lsp_rename",
  "lsp_format",
  "lsp_sync",
  "lsp_symbols",
  "lsp_implementation",
  "lsp_code_actions",
  "lsp_hierarchy",
  "list_problems",
  "java_overview",
  "set_project_java",
  "list_services",
  "run_service",
  "stop_service",
  "run_log",
  "run_tests",
  "test_results",
  "rerun_failed",
  "git_status",
  "git_diff",
  "git_stage",
  "git_unstage",
  "git_commit",
  "git_push",
  "git_pull",
  "git_branches",
  "git_switch",
  "git_blame",
  "git_log",
  "git_graph",
  "git_commit_files",
  "git_commit_diff",
  "git_action",
  "git_stashes",
  "git_merge_preview",
  "git_conflicts",
  "git_conflict_file",
  "git_resolve",
  "git_history",
  "terminal_profiles",
  "terminal_prestart",
  "terminal_open",
  "terminal_attach",
  "terminal_write",
  "terminal_resize",
  "terminal_close",
  "harness_status",
  "harness_pair_request",
  "harness_pair_cancel",
  "harness_pair_state",
  "ai_chat_send",
  "ai_chat_cancel",
  "ai_complete",
  "hand_off_to_harness",
  "harness_changes",
  "decide_hunk",
  "take_open_links",
  "harness_set_key",
  "harness_forget_key",
  "harness_threads",
  "open_in_harness",
  "mcp_status",
  "mcp_set_enabled",
  "mcp_new_key",
  "mcp_read_log",
  "publish_state",
  "import_vscode",
  "list_themes",
  "check_update",
  "install_update",
  "update_last_failure",
  // B5
  "debug_start",
  "debug_control",
  "debug_state",
  "debug_set_breakpoints",
  "debug_breakpoints",
  "debug_variables",
  "debug_select_frame",
  "debug_evaluate",
  "list_endpoints",
  "http_files",
  "http_send",
  "gradle_tasks",
  "run_gradle_task",
] as const;
export type Command = (typeof COMMANDS)[number];

export const EVENTS = [
  "file_changed",
  "index_progress",
  "lsp_state",
  "run_output",
  "test_result",
  "terminal",
  "harness_changes",
  "harness_pair",
  "link_open",
  "ai_chat_chunk",
  "update_progress",
  "debug_state",
  "debug_output",
] as const;
export type EventName = (typeof EVENTS)[number];

export const ERROR_KINDS = ["not_built", "not_found", "file", "settings", "language_helper", "java", "git", "harness", "bad_pattern", "cancelled", "internal"] as const;
export type ErrorKind = (typeof ERROR_KINDS)[number];
/** What a rejected command carries: `{ kind, detail }`. A `not_built` or `internal` detail may be a `words` key (`engine.*`). */
export interface EditorError { kind: ErrorKind; detail?: string }

/** The argument names of every command, in the order the `Api` method takes them. */
export const ARGS: Record<Command, readonly string[]> = {
  app_info: [],
  get_settings: [],
  save_settings: ["settings"],
  open_folder: ["path"],
  close_folder: [],
  recent_projects: [],
  forget_recent: ["path"],
  list_dir: ["path"],
  read_file: ["path"],
  save_file: ["path", "text", "encoding", "lineEnding"],
  create_entry: ["path", "isDir"],
  rename_entry: ["from", "to"],
  copy_entry: ["from", "to"],
  delete_entry: ["path"],
  undo_delete: ["token"],
  search_files: ["query", "limit"],
  search_text: ["request"],
  cancel_search: ["searchId"],
  replace_preview: ["request"],
  replace_apply: ["request"],
  undo_replace: ["token"],
  search_symbols: ["query", "limit"],
  list_commands: [],
  lsp_install: ["language", "archive", "acceptDifferent"],
  lsp_status: [],
  lsp_start: ["language"],
  lsp_stop: ["language"],
  lsp_complete: ["path", "line", "col"],
  lsp_hover: ["path", "line", "col"],
  lsp_definition: ["path", "line", "col"],
  lsp_references: ["path", "line", "col"],
  lsp_rename: ["path", "line", "col", "newName"],
  lsp_format: ["path"],
  lsp_sync: ["path", "text"],
  lsp_symbols: ["path"],
  lsp_implementation: ["path", "line", "col"],
  lsp_code_actions: ["path", "line", "col", "endLine", "endCol", "only"],
  lsp_hierarchy: ["path", "line", "col", "direction"],
  list_problems: [],
  java_overview: [],
  set_project_java: ["jdkPath"],
  list_services: [],
  list_endpoints: [],
  http_files: [],
  http_send: ["request"],
  gradle_tasks: ["serviceId", "refresh"],
  run_gradle_task: ["serviceId", "task"],
  run_service: ["serviceId", "profiles"],
  stop_service: ["runId"],
  run_log: ["runId", "from"],
  run_tests: ["request"],
  test_results: ["runId"],
  rerun_failed: ["runId"],
  debug_start: ["request"],
  debug_control: ["action"],
  debug_state: [],
  debug_set_breakpoints: ["path", "breakpoints"],
  debug_breakpoints: [],
  debug_variables: ["reference"],
  debug_select_frame: ["frameId"],
  debug_evaluate: ["expression", "context"],
  git_status: [],
  git_diff: ["path", "staged"],
  git_stage: ["paths"],
  git_unstage: ["paths"],
  git_commit: ["message"],
  git_push: [],
  git_pull: [],
  git_branches: [],
  git_switch: ["branch"],
  git_blame: ["path", "line"],
  git_log: ["limit"],
  git_graph: ["limit", "filter"],
  git_commit_files: ["id"],
  git_commit_diff: ["id", "path"],
  git_action: ["action", "args"],
  git_stashes: [],
  git_merge_preview: ["source", "target"],
  git_conflicts: [],
  git_conflict_file: ["path"],
  git_resolve: ["path", "text"],
  git_history: ["path", "startLine", "endLine", "limit"],
  terminal_profiles: [],
  terminal_prestart: ["cwd", "cols", "rows"],
  terminal_open: ["profile", "cwd", "cols", "rows"],
  terminal_attach: ["terminalId"],
  terminal_write: ["terminalId", "data"],
  terminal_resize: ["terminalId", "cols", "rows"],
  terminal_close: ["terminalId"],
  harness_status: [],
  harness_pair_request: ["user"],
  harness_pair_cancel: [],
  harness_pair_state: [],
  ai_chat_send: ["request"],
  ai_chat_cancel: ["sessionId"],
  ai_complete: ["request"],
  hand_off_to_harness: ["request"],
  harness_changes: ["threadId"],
  decide_hunk: ["threadId", "hunkId", "accept"],
  take_open_links: [],
  harness_set_key: ["key"],
  harness_forget_key: [],
  harness_threads: ["path"],
  open_in_harness: ["link"],
  mcp_status: [],
  mcp_set_enabled: ["enabled"],
  mcp_new_key: [],
  mcp_read_log: ["days"],
  publish_state: ["state"],
  import_vscode: ["what"],
  list_themes: [],
  check_update: [],
  install_update: [],
  update_last_failure: [],
};

export interface AppInfo {
  name: string;
  version: string;
  data_dir: string;
}

/** `settings.json`. Every field has a default; unknown fields are kept on save (`extra`). */
/** `ui/src/lib/contract.ts` `DEFAULT_SETTINGS` has the same field names (a vitest checks). */
export interface Settings {
  language: string;
  theme: string;
  editor_theme: string;
  keymap: string;
  /** Own keys on top of the preset: command id → combo; "" = no key. */
  keys: Record<string, string>;
  /** "" = the app's own code font. */
  font_family: string;
  font_size: number;
  tab_size: number;
  format_on_save: boolean;
  organize_imports_on_save: boolean;
  ai_completion: boolean;
  ai_completion_off_languages: string[];
  language_helper_mode: string;
  mcp_enabled: boolean;
  mcp_port: number;
  mcp_allow_actions: boolean;
  onboarded: boolean;
  /** Recent folders brought over from VS Code in the first run. */
  imported_recent: string[];
}

export interface ProjectInfo {
  path: string;
  name: string;
  branch: string | null;
  java: string | null;
}

export interface RecentProject {
  path: string;
  name: string;
  opened_at: string;
}

/** `git` is the one-letter mark: "M" changed, "A" added, "?" untracked, "D" deleted. */
export interface FileNode {
  name: string;
  path: string;
  is_dir: boolean;
  git: string | null;
  /** Matched by a `.gitignore`: shown dimmed, never hidden. */
  ignored?: boolean;
}

export interface FileContent {
  path: string;
  text: string;
  encoding: string;
  line_ending: string;
  read_only: boolean;
  size: number;
}

export type UndoToken = string;

export interface FileHit {
  path: string;
  score: number;
  /** Character positions in `path` that matched the query (for the highlight). */
  matched: number[];
}

export interface TextSearchRequest {
  search_id: string;
  query: string;
  match_case: boolean;
  whole_word: boolean;
  regex: boolean;
  include: string | null;
  exclude: string | null;
  limit: number;
}

export interface TextHit {
  path: string;
  line: number;
  col: number;
  text: string;
}

export interface ReplaceRequest {
  search: TextSearchRequest;
  replacement: string;
  paths: string[] | null;
}

export interface ReplaceChange {
  line: number;
  before: string;
  after: string;
}

export interface ReplaceFile {
  path: string;
  changes: ReplaceChange[];
}

export interface ReplacePreview {
  files: ReplaceFile[];
}

export interface SymbolHit {
  name: string;
  kind: string;
  path: string;
  line: number;
}

export interface CommandInfo {
  id: string;
  label: string;
  keys: string[];
}

/** `state`: "off" | "starting" | "ready" | "failed" | "missing" (the reason is a `words` key in `detail`). */
export interface LspServerState {
  language: string;
  state: string;
  detail: string | null;
  ram_mb: number | null;
  idle_seconds: number | null;
}

export interface CompletionItem {
  label: string;
  kind: string;
  detail: string | null;
  doc: string | null;
  insert: string;
}

export interface HoverInfo {
  text: string;
}

export interface Location {
  path: string;
  line: number;
  col: number;
}

/** One symbol of a file in reading order (`depth` 0 = top level); `kind` uses the completion kind names. `start_line` is where the
 *  whole symbol begins, `line`/`col` its name, `end_line`/`end_col` its end. */
export interface DocSymbol {
  name: string;
  kind: string;
  detail: string | null;
  depth: number;
  start_line: number;
  line: number;
  col: number;
  end_line: number;
  end_col: number;
}

/** A quick fix the helper offers; `edits` is what it would change (nothing is written until the UI applies it). */
export interface CodeAction {
  title: string;
  kind: string | null;
  preferred: boolean;
  edits: TextEdits;
}

export type HierarchyDirection = "incoming" | "outgoing" | "supertypes" | "subtypes";

/** A class or method of a call or type hierarchy; ask `lsp_hierarchy` again at its place for the next level. */
export interface HierarchyItem {
  name: string;
  detail: string | null;
  kind: string;
  path: string;
  line: number;
  col: number;
}

export interface TextEdit {
  line: number;
  col: number;
  end_line: number;
  end_col: number;
  new_text: string;
}

export interface FileEdit {
  path: string;
  edits: TextEdit[];
}

export interface TextEdits {
  files: FileEdit[];
}

/** `severity`: "error" | "warning" | "info". */
export interface Problem {
  path: string;
  line: number;
  col: number;
  severity: string;
  message: string;
  source: string | null;
}

export interface Jdk {
  path: string;
  version: string;
  vendor: string;
}

/** One place that uses a Java: `what` = "helper" | "run" | "gradle" | "terminal" | "outside_terminal". */
export interface JavaUse {
  what: string;
  java: string;
  ok: boolean;
}

export interface JavaOverview {
  jdks: Jdk[];
  project_java: string | null;
  wants: string | null;
  uses: JavaUse[];
}

export interface Service {
  id: string;
  name: string;
  path: string;
  port: number | null;
  profiles: string[];
  chosen: string[];
}

/** A Spring endpoint found in the source: `method` is GET | POST | PUT | DELETE | PATCH | ... | ANY; `file` is project-relative, `line` 1-based. */
export interface Endpoint {
  service_id: string;
  service_name: string;
  method: string;
  path: string;
  file: string;
  line: number;
  handler: string;
}

export interface HttpRequestInfo {
  index: number;
  name: string;
  method: string;
  url: string;
  line: number;
}

export interface HttpFile {
  path: string;
  requests: HttpRequestInfo[];
}

/** A saved file's request (`path` + `index`) or a draft (`text`); `service_id` + `profile` choose the variables. */
export interface HttpSend {
  path: string | null;
  index: number | null;
  text: string | null;
  profile: string | null;
  service_id: string | null;
}

export interface HttpHeader {
  name: string;
  value: string;
}

export interface HttpResponse {
  method: string;
  url: string;
  status: number;
  status_text: string;
  headers: HttpHeader[];
  body: string;
  size: number;
  truncated: boolean;
  millis: number;
}

export interface GradleTask {
  name: string;
  group: string;
  description: string;
}

export interface RunInfo {
  run_id: string;
}

/** `level`: "error" | "warn" | "info" | "debug" | "plain". */
export interface RunLine {
  level: string;
  text: string;
}

export interface RunLogChunk {
  lines: RunLine[];
  next: number;
}

export interface TestRequest {
  service_id: string;
  filter: string | null;
}

export interface TestRunInfo {
  run_id: string;
}

/** `status`: "passed" | "failed" | "skipped". */
export interface TestResult {
  class: string;
  name: string;
  status: string;
  millis: number;
  expected: string | null;
  actual: string | null;
  path: string | null;
  line: number | null;
}

/** `status`: "M" | "A" | "D" | "?" | "R". */
export interface ChangedFile {
  path: string;
  status: string;
  staged: boolean;
}

export interface GitStatus {
  branch: string;
  ahead: number;
  behind: number;
  files: ChangedFile[];
}

/** `kind`: "add" | "remove" | "context". Removed lines are drawn with a red background, never struck through. */
export interface DiffLine {
  kind: string;
  text: string;
}

export interface DiffHunk {
  old_start: number;
  new_start: number;
  lines: DiffLine[];
}

export interface FileDiff {
  path: string;
  hunks: DiffHunk[];
}

export interface BranchInfo {
  name: string;
  current: boolean;
  remote: boolean;
}

export interface BlameLine {
  author: string;
  when: string;
  summary: string;
}

export interface CommitInfo {
  id: string;
  author: string;
  when: string;
  summary: string;
}

// ---- B3 Git graph, actions, merge preview, conflicts
export interface GraphRef { name: string; kind: "branch" | "remote" | "tag"; current: boolean }
export interface GraphCommit {
  id: string;
  short: string;
  parents: string[];
  refs: GraphRef[];
  author: string;
  /** Unix seconds. */
  at: number;
  /** The same moment as "2026-12-11 20:04" in Bangkok time. */
  when: string;
  summary: string;
}
export interface GraphPage { commits: GraphCommit[]; more: boolean }
export interface GraphFilter { branch?: string; author?: string; text?: string }
export interface CommitFile { path: string; status: "A" | "M" | "D"; added: number; removed: number }
export interface StashInfo { index: number; message: string; when: string }
export interface GitActionResult { ok: boolean; conflicts: boolean; before: string; output: string }
export interface MergePreview {
  source: string;
  target: string;
  up_to_date: boolean;
  fast_forward: boolean;
  commits: GraphCommit[];
  files: CommitFile[];
  conflicts: string[];
}
export interface ConflictState { operation: "" | "merge" | "rebase" | "cherry-pick" | "revert"; label: string; files: string[] }
export interface ConflictBlock { kind: "same" | "conflict"; lines: string[]; ours: string[]; theirs: string[]; base: string[] }
export interface ConflictFile { path: string; ours_label: string; theirs_label: string; blocks: ConflictBlock[] }
/** Every `git_action`: the action name and its arguments (see docs/areas/git-terminal.md). */
export type GitActionName =
  | "fetch" | "pull" | "push"
  | "branch_create" | "branch_rename" | "branch_delete"
  | "merge" | "merge_abort" | "merge_continue"
  | "rebase" | "rebase_continue" | "rebase_abort" | "rebase_skip"
  | "cherry_pick" | "cherry_pick_continue" | "cherry_pick_abort"
  | "revert" | "revert_continue" | "revert_abort"
  | "stash_push" | "stash_apply" | "stash_pop" | "stash_drop"
  | "reset" | "tag" | "tag_delete" | "resolve_side" | "undo";

// The terminal's shapes are the shared engine's (crates/hana-term, camelCase JSON; hana-ui lib/terminalTypes.ts).
export type { TerminalAttach, TerminalEvent, TerminalInfo, TerminalProfile } from "../hana-ui/lib/terminalTypes";

/** Pairing v1: where the Editor's ask to Harness stands (`engine.pairing`). */
export type HarnessPairState = "idle" | "waiting" | "allowed" | "denied" | "expired" | "unreachable" | "no_harness";
export interface HarnessPairing { state: HarnessPairState }
/** One model Harness offers for a chat: `id` goes back in `AiChatRequest.model`, `label` is what the person reads. */
export interface HarnessModel { id: string; label: string }
export interface HarnessStatus {
  running: boolean;
  chat_model: string | null;
  /** Models the person may pick for a chat (Harness `/v1/status` `chat.models`); empty on an older Harness. */
  models: HarnessModel[];
  completion_model: string | null;
  used_today: string | null;
  /** A Harness key (`hhk_`) is saved in the credential store. */
  key_set: boolean;
  /** When not running: the words key why (`engine.harnessNoKey`, `...NotRunning`, `...Unauthorized`, `...Off`). */
  reason: string | null;
  version: string | null;
}

/** A Harness thread whose project folder or worktree holds the open folder. `status`: working | waiting | done | failed | stopped. */
export interface HarnessThread {
  id: string;
  title: string;
  status: string;
  project: string;
  worktree: string | null;
  updated: string;
}

/** `kind`: "file" | "selection". */
export interface ContextChip {
  kind: string;
  path: string;
  from_line: number | null;
  to_line: number | null;
  /** The text as it is in the editor now (a file with unsaved typing is not the file on disk). `null` = the core reads the file. */
  text: string | null;
}

export interface AiChatRequest {
  session_id: string;
  text: string;
  context: ContextChip[];
  /** The model chosen for this chat session (one of `HarnessStatus.models`); null = Harness's main-chat model. */
  model: string | null;
}

export interface AiCompleteRequest {
  request_id: string;
  path: string;
  prefix: string;
  suffix: string;
}

export interface AiCompletion {
  text: string;
}

export interface HandOffRequest {
  file: string;
  from_line: number | null;
  to_line: number | null;
  text: string;
  problems: Problem[];
}

export interface HandOffResult {
  thread_link: string | null;
}

export interface HarnessHunk {
  id: string;
  path: string;
  hunk: DiffHunk;
  decided: boolean;
}

export interface HarnessChanges {
  thread_id: string;
  thread_title: string;
  worktree: string;
  files: ChangedFile[];
  hunks: HarnessHunk[];
}

export interface OpenLink {
  path: string | null;
  line: number | null;
  col: number | null;
  /** A words key (`engine.linkBad`, `engine.linkNewer`, `engine.linkUnknownFolder`) when the link cannot be opened. */
  error: string | null;
}

export interface McpStatus {
  enabled: boolean;
  port: number;
  listening: boolean;
  key_set: boolean;
  address: string | null;
  key: string | null;
  problem: string | null;
}

export interface McpLogLine {
  when: string;
  tool: string;
  ok: boolean;
}

export interface KeyBinding {
  command: string;
  key: string;
}

export interface ImportResult {
  /** A VS Code user folder was found (false = nothing to import). */
  found: boolean;
  keymap: string | null;
  font_size: number | null;
  font_family: string | null;
  tab_size: number | null;
  theme_name: string | null;
  editor_theme: string | null;
  recent: string[];
  keys: KeyBinding[];
  keys_skipped: number;
  extensions: number;
}

export interface ThemeInfo {
  id: string;
  name: string;
  dark: boolean;
}

export interface UpdateInfo {
  available: boolean;
  version: string | null;
  notes: string | null;
}
/** Payload of `update_progress`. */
export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}


// ---- B5 debug
export interface DebugBreakpoint { line: number; condition?: string | null; log_message?: string | null; verified?: boolean; message?: string | null }
export interface DebugFileBreakpoints { path: string; breakpoints: DebugBreakpoint[] }
/** `kind`: "service" | "test" | "attach_java" | "node" | "attach_node". */
export interface DebugStartRequest { kind: string; service_id?: string | null; profiles?: string[]; filter?: string | null; port?: number | null; script?: string | null }
export interface DebugFrame { id: number; name: string; path: string | null; line: number; col: number; hidden: boolean }
export interface DebugScope { name: string; reference: number; expensive: boolean }
export interface DebugVariable { name: string; value: string; type?: string | null; reference: number }
export type DebugStatus = "off" | "starting" | "running" | "paused" | "ended";
export interface DebugState {
  status: DebugStatus;
  session_id: string | null;
  name: string;
  kind: string;
  /** A words key with `:argument` (`engine.debug.*`), or `raw:<adapter text>`. */
  detail: string | null;
  reason: string | null;
  frames: DebugFrame[];
  frame_id: number | null;
  scopes: DebugScope[];
  exit_code: number | null;
  run_id: string | null;
}
export interface DebugEvaluation { value: string; type?: string | null; reference: number; error: string | null }
export interface DebugOutput { category: "console" | "stdout" | "stderr" | "result" | "error"; text: string }

export interface FileChanged {
  path: string;
  kind: string;
}

export interface IndexProgress {
  search_id: string | null;
  done: number;
  total: number;
  finished: boolean;
}

export interface RunOutput {
  run_id: string;
  lines: RunLine[];
  exited: number | null;
}

export interface TestResultEvent {
  run_id: string;
  result: TestResult;
  finished: boolean;
}

export interface HarnessChangesEvent {
  thread_id: string;
}

export interface AiChatChunk {
  session_id: string;
  text: string;
  done: boolean;
  /** A words key when the answer ended with an error. */
  error: string | null;
  /** The answer starts again: drop the text so far (Harness's `reset`). */
  reset?: boolean;
}

export const DEFAULT_SETTINGS: Settings = {
  language: "th",
  theme: "dark",
  editor_theme: "hana-dark",
  keymap: "vscode",
  keys: {},
  font_family: "",
  font_size: 14,
  tab_size: 4,
  format_on_save: false,
  organize_imports_on_save: false,
  ai_completion: true,
  ai_completion_off_languages: [],
  language_helper_mode: "on_open",
  mcp_enabled: false,
  mcp_port: 0,
  mcp_allow_actions: false,
  onboarded: false,
  imported_recent: [],
};

export const DEFAULT_MCP_PORT = 47645;

/** The events the core sends and what they carry. */
export interface EventPayloads {
  file_changed: FileChanged;
  index_progress: IndexProgress;
  lsp_state: LspServerState;
  run_output: RunOutput;
  test_result: TestResultEvent;
  terminal: import("../hana-ui/lib/terminalTypes").TerminalEvent;
  harness_changes: HarnessChangesEvent;
  harness_pair: HarnessPairing;
  link_open: OpenLink;
  ai_chat_chunk: AiChatChunk;
  update_progress: UpdateProgress;
  debug_state: DebugState;
  debug_output: DebugOutput;
}

/** Every command as a method (`lib/api.ts` `methodOf`: `save_settings` is `saveSettings`) and every event as a listener. */
export interface Api {
  appInfo(): Promise<AppInfo>;
  getSettings(): Promise<Settings>;
  saveSettings(settings: Settings): Promise<Settings>;
  openFolder(path: string): Promise<ProjectInfo>;
  closeFolder(): Promise<void>;
  recentProjects(): Promise<RecentProject[]>;
  forgetRecent(path: string): Promise<void>;
  listDir(path: string): Promise<FileNode[]>;
  readFile(path: string): Promise<FileContent>;
  saveFile(path: string, text: string, encoding: string, lineEnding: string): Promise<void>;
  createEntry(path: string, isDir: boolean): Promise<void>;
  renameEntry(from: string, to: string): Promise<void>;
  copyEntry(from: string, to: string): Promise<void>;
  deleteEntry(path: string): Promise<UndoToken>;
  undoDelete(token: UndoToken): Promise<void>;
  searchFiles(query: string, limit: number): Promise<FileHit[]>;
  searchText(request: TextSearchRequest): Promise<TextHit[]>;
  cancelSearch(searchId: string): Promise<void>;
  replacePreview(request: ReplaceRequest): Promise<ReplacePreview>;
  replaceApply(request: ReplaceRequest): Promise<UndoToken>;
  undoReplace(token: UndoToken): Promise<void>;
  searchSymbols(query: string, limit: number): Promise<SymbolHit[]>;
  listCommands(): Promise<CommandInfo[]>;
  lspInstall(language: string, archive: string, acceptDifferent: boolean): Promise<void>;
  lspStatus(): Promise<LspServerState[]>;
  lspStart(language: string): Promise<void>;
  lspStop(language: string): Promise<void>;
  lspComplete(path: string, line: number, col: number): Promise<CompletionItem[]>;
  lspHover(path: string, line: number, col: number): Promise<HoverInfo | null>;
  lspDefinition(path: string, line: number, col: number): Promise<Location[]>;
  lspReferences(path: string, line: number, col: number): Promise<Location[]>;
  lspRename(path: string, line: number, col: number, newName: string): Promise<TextEdits>;
  lspFormat(path: string): Promise<TextEdits>;
  lspSync(path: string, text: string): Promise<void>;
  lspSymbols(path: string): Promise<DocSymbol[]>;
  lspImplementation(path: string, line: number, col: number): Promise<Location[]>;
  lspCodeActions(path: string, line: number, col: number, endLine: number, endCol: number, only?: string): Promise<CodeAction[]>;
  lspHierarchy(path: string, line: number, col: number, direction: HierarchyDirection): Promise<HierarchyItem[]>;
  listProblems(): Promise<Problem[]>;
  javaOverview(): Promise<JavaOverview>;
  setProjectJava(jdkPath: string): Promise<JavaOverview>;
  listEndpoints(): Promise<Endpoint[]>;
  httpFiles(): Promise<HttpFile[]>;
  httpSend(request: HttpSend): Promise<HttpResponse>;
  gradleTasks(serviceId: string, refresh: boolean): Promise<GradleTask[]>;
  runGradleTask(serviceId: string, task: string): Promise<RunInfo>;
  listServices(): Promise<Service[]>;
  runService(serviceId: string, profiles: string[]): Promise<RunInfo>;
  stopService(runId: string): Promise<void>;
  runLog(runId: string, from: number): Promise<RunLogChunk>;
  runTests(request: TestRequest): Promise<TestRunInfo>;
  testResults(runId: string): Promise<TestResult[]>;
  rerunFailed(runId: string): Promise<TestRunInfo>;
  debugStart(request: DebugStartRequest): Promise<DebugState>;
  /** "continue" | "next" | "step_in" | "step_out" | "pause" | "stop" | "restart". */
  debugControl(action: string): Promise<DebugState>;
  debugState(): Promise<DebugState>;
  debugSetBreakpoints(path: string, breakpoints: DebugBreakpoint[]): Promise<DebugBreakpoint[]>;
  debugBreakpoints(): Promise<DebugFileBreakpoints[]>;
  debugVariables(reference: number): Promise<DebugVariable[]>;
  debugSelectFrame(frameId: number): Promise<DebugState>;
  /** `context`: "watch" | "hover" | "repl". */
  debugEvaluate(expression: string, context: string): Promise<DebugEvaluation>;
  gitStatus(): Promise<GitStatus>;
  gitDiff(path: string, staged: boolean): Promise<FileDiff>;
  gitStage(paths: string[]): Promise<void>;
  gitUnstage(paths: string[]): Promise<void>;
  gitCommit(message: string): Promise<void>;
  gitPush(): Promise<void>;
  gitPull(): Promise<void>;
  gitBranches(): Promise<BranchInfo[]>;
  gitSwitch(branch: string): Promise<void>;
  gitBlame(path: string, line: number): Promise<BlameLine>;
  gitLog(limit: number): Promise<CommitInfo[]>;
  gitGraph(limit: number, filter: GraphFilter | null): Promise<GraphPage>;
  gitCommitFiles(id: string): Promise<CommitFile[]>;
  gitCommitDiff(id: string, path: string): Promise<FileDiff>;
  gitAction(action: GitActionName, args: Record<string, unknown>): Promise<GitActionResult>;
  gitStashes(): Promise<StashInfo[]>;
  gitMergePreview(source: string, target: string): Promise<MergePreview>;
  gitConflicts(): Promise<ConflictState>;
  gitConflictFile(path: string): Promise<ConflictFile>;
  gitResolve(path: string, text: string): Promise<void>;
  gitHistory(path: string, startLine: number | null, endLine: number | null, limit: number): Promise<GraphCommit[]>;
  terminalProfiles(): Promise<TerminalProfile[]>;
  terminalPrestart(cwd: string|null, cols: number, rows: number): Promise<void>;
  terminalOpen(profile: string|null, cwd: string|null, cols: number, rows: number): Promise<TerminalInfo>;
  terminalAttach(terminalId: string): Promise<TerminalAttach>;
  terminalWrite(terminalId: string, data: string): Promise<void>;
  terminalResize(terminalId: string, cols: number, rows: number): Promise<void>;
  terminalClose(terminalId: string): Promise<void>;
  harnessStatus(): Promise<HarnessStatus>;
  /** Pairing v1: ask Hana Harness for its key (the user clicks Allow in Harness). `user: false` asks only the first time in a run. */
  harnessPairRequest(user: boolean): Promise<HarnessPairing>;
  harnessPairCancel(): Promise<HarnessPairing>;
  harnessPairState(): Promise<HarnessPairing>;
  aiChatSend(request: AiChatRequest): Promise<void>;
  aiChatCancel(sessionId: string): Promise<void>;
  aiComplete(request: AiCompleteRequest): Promise<AiCompletion | null>;
  handOffToHarness(request: HandOffRequest): Promise<HandOffResult>;
  harnessChanges(threadId: string): Promise<HarnessChanges>;
  decideHunk(threadId: string, hunkId: string, accept: boolean): Promise<void>;
  takeOpenLinks(): Promise<OpenLink[]>;
  harnessSetKey(key: string): Promise<HarnessStatus>;
  harnessForgetKey(): Promise<void>;
  harnessThreads(path: string): Promise<HarnessThread[]>;
  openInHarness(link: string): Promise<void>;
  mcpStatus(): Promise<McpStatus>;
  mcpSetEnabled(enabled: boolean): Promise<McpStatus>;
  mcpNewKey(): Promise<string>;
  mcpReadLog(days: number): Promise<McpLogLine[]>;
  publishState(state: Record<string, unknown>): Promise<void>;
  importVscode(what: string): Promise<ImportResult>;
  listThemes(): Promise<ThemeInfo[]>;
  checkUpdate(): Promise<UpdateInfo>;
  installUpdate(): Promise<void>;
  updateLastFailure(): Promise<string | null>;
  onFileChanged(handler: (payload: EventPayloads['file_changed']) => void): Promise<() => void>;
  onIndexProgress(handler: (payload: EventPayloads['index_progress']) => void): Promise<() => void>;
  onLspState(handler: (payload: EventPayloads['lsp_state']) => void): Promise<() => void>;
  onRunOutput(handler: (payload: EventPayloads['run_output']) => void): Promise<() => void>;
  onTestResult(handler: (payload: EventPayloads['test_result']) => void): Promise<() => void>;
  onTerminal(handler: (payload: EventPayloads['terminal']) => void): Promise<() => void>;
  onHarnessPair(handler: (payload: EventPayloads['harness_pair']) => void): Promise<() => void>;
  onHarnessChanges(handler: (payload: EventPayloads['harness_changes']) => void): Promise<() => void>;
  onLinkOpen(handler: (payload: EventPayloads['link_open']) => void): Promise<() => void>;
  onAiChatChunk(handler: (payload: EventPayloads['ai_chat_chunk']) => void): Promise<() => void>;
  onUpdateProgress(handler: (payload: EventPayloads['update_progress']) => void): Promise<() => void>;
  onDebugState(handler: (payload: EventPayloads['debug_state']) => void): Promise<() => void>;
  onDebugOutput(handler: (payload: EventPayloads['debug_output']) => void): Promise<() => void>;
}
