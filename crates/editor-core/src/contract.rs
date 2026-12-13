//! The command contract between the UI and the core.
//! Mirrored by `ui/src/lib/contract.ts`; a vitest checks the command list, the event list, the settings fields and the error
//! kinds. Change both in the same PR. `docs/contract.md` has one line per command.
//!
//! T0 (scaffold): every command, event and type the lanes L1-L8 need is here, so UI and core lanes run in parallel. Until a lane
//! lands its handler (`handlers.rs`), the command answers `EditorError::NotBuilt` and only the browser mock answers it.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use crate::error::EditorError;

/// Every command the UI may call, grouped by the lane that implements it.
pub const COMMANDS: &[&str] = &[
    // app
    "app_info",
    "get_settings",
    "save_settings",
    // L1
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
    // L2
    "search_files",
    "search_text",
    "cancel_search",
    "replace_preview",
    "replace_apply",
    "undo_replace",
    "search_symbols",
    "list_commands",
    // L3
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
    // L4
    "java_overview",
    "set_project_java",
    "list_services",
    "run_service",
    "stop_service",
    "run_log",
    "run_tests",
    "test_results",
    "rerun_failed",
    // L5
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
    // L6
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
    // L7
    "mcp_status",
    "mcp_set_enabled",
    "mcp_new_key",
    "mcp_read_log",
    "publish_state",
    // L8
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
    // B6
    "list_endpoints",
    "http_files",
    "http_send",
    "gradle_tasks",
    "run_gradle_task",
];

/// Every event the core may send to the UI.
pub const EVENTS: &[&str] = &[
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
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub data_dir: String,
}

/// `settings.json`. Every field has a default; unknown fields are kept on save (`extra`).
/// `ui/src/lib/contract.ts` `DEFAULT_SETTINGS` has the same field names (a vitest checks).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// "th" | "en" | "system"
    pub language: String,
    /// "dark" | "light" | "system"
    pub theme: String,
    /// Editor theme id (colours only the code area); default "hana-dark".
    pub editor_theme: String,
    /// "vscode" | "intellij" | "custom"
    pub keymap: String,
    /// Own keys on top of the preset: command id → combo ("Mod+Shift+P"); "" = the command has no key.
    pub keys: BTreeMap<String, String>,
    /// "" = the app's own code font.
    pub font_family: String,
    pub font_size: u32,
    pub tab_size: u32,
    pub format_on_save: bool,
    /// Organize imports (the helper's `source.organizeImports` action) when a file is saved.
    pub organize_imports_on_save: bool,
    /// AI ghost text through Hana Harness.
    pub ai_completion: bool,
    /// Languages where ghost text is off.
    pub ai_completion_off_languages: Vec<String>,
    /// "on_open" (default) | "always" | "light"
    pub language_helper_mode: String,
    pub mcp_enabled: bool,
    /// 0 = the default 47645.
    pub mcp_port: u16,
    /// Lets MCP `editor_run` / `editor_test` act (off by default).
    pub mcp_allow_actions: bool,
    pub onboarded: bool,
    /// Recent folders brought over from VS Code in the first run (shown beside the real recent list).
    pub imported_recent: Vec<String>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "th".into(),
            theme: "dark".into(),
            editor_theme: "hana-dark".into(),
            keymap: "vscode".into(),
            keys: BTreeMap::new(),
            font_family: String::new(),
            font_size: 14,
            tab_size: 4,
            format_on_save: false,
            organize_imports_on_save: false,
            ai_completion: true,
            ai_completion_off_languages: vec![],
            language_helper_mode: "on_open".into(),
            mcp_enabled: false,
            mcp_port: 0,
            mcp_allow_actions: false,
            onboarded: false,
            imported_recent: vec![],
            extra: BTreeMap::new(),
        }
    }
}

// ---- L1 editor core
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectInfo {
    pub path: String,
    pub name: String,
    pub branch: Option<String>,
    pub java: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecentProject {
    pub path: String,
    pub name: String,
    pub opened_at: String,
}
/// `git` is the one-letter mark: "M" changed, "A" added, "?" untracked, "D" deleted.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileNode {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub git: Option<String>,
    /// Matched by a `.gitignore`: shown dimmed, never hidden (a `.env` is usually ignored and still opened).
    #[serde(default)]
    pub ignored: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileContent {
    pub path: String,
    pub text: String,
    pub encoding: String,
    pub line_ending: String,
    pub read_only: bool,
    pub size: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UndoToken(pub String);

// ---- L2 search
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileHit {
    pub path: String,
    pub score: f64,
    /// Character positions in `path` that matched the query (for the highlight).
    pub matched: Vec<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct TextSearchRequest {
    pub search_id: String,
    pub query: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub include: Option<String>,
    pub exclude: Option<String>,
    pub limit: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TextHit {
    pub path: String,
    pub line: u32,
    pub col: u32,
    pub text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct ReplaceRequest {
    pub search: TextSearchRequest,
    pub replacement: String,
    pub paths: Option<Vec<String>>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReplaceChange {
    pub line: u32,
    pub before: String,
    pub after: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReplaceFile {
    pub path: String,
    pub changes: Vec<ReplaceChange>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReplacePreview {
    pub files: Vec<ReplaceFile>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SymbolHit {
    pub name: String,
    pub kind: String,
    pub path: String,
    pub line: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommandInfo {
    pub id: String,
    pub label: String,
    pub keys: Vec<String>,
}

// ---- L3 language helpers
/// `state`: "off" | "starting" | "ready" | "failed" | "missing" (the reason is a `words` key in `detail`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LspServerState {
    pub language: String,
    pub state: String,
    pub detail: Option<String>,
    pub ram_mb: Option<f64>,
    pub idle_seconds: Option<u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompletionItem {
    pub label: String,
    pub kind: String,
    pub detail: Option<String>,
    pub doc: Option<String>,
    pub insert: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HoverInfo {
    pub text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Location {
    pub path: String,
    pub line: u32,
    pub col: u32,
}
/// One symbol of a file in reading order (`depth` 0 = top level). `start_line` is where the whole symbol begins (its annotations
/// and Javadoc included), `line`/`col` the name, `end_line`/`end_col` where it ends. `kind` uses the completion kind names.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocSymbol {
    pub name: String,
    pub kind: String,
    pub detail: Option<String>,
    pub depth: u32,
    pub start_line: u32,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}
/// A quick fix or refactoring the helper offers at a place; `edits` is what it would change (nothing is written by the core).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CodeAction {
    pub title: String,
    pub kind: Option<String>,
    pub preferred: bool,
    pub edits: TextEdits,
}
/// A class or method in a call or type hierarchy; ask `lsp_hierarchy` again at its place to open the next level.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HierarchyItem {
    pub name: String,
    pub detail: Option<String>,
    pub kind: String,
    pub path: String,
    pub line: u32,
    pub col: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TextEdit {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub new_text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEdit {
    pub path: String,
    pub edits: Vec<TextEdit>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TextEdits {
    pub files: Vec<FileEdit>,
}
/// `severity`: "error" | "warning" | "info".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Problem {
    pub path: String,
    pub line: u32,
    pub col: u32,
    pub severity: String,
    pub message: String,
    pub source: Option<String>,
}

// ---- L4 Java, Run, Test
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Jdk {
    pub path: String,
    pub version: String,
    pub vendor: String,
}
/// One place that uses a Java: `what` = "helper" | "run" | "gradle" | "terminal" | "outside_terminal".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JavaUse {
    pub what: String,
    pub java: String,
    pub ok: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JavaOverview {
    pub jdks: Vec<Jdk>,
    pub project_java: Option<String>,
    pub wants: Option<String>,
    pub uses: Vec<JavaUse>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Service {
    pub id: String,
    pub name: String,
    pub path: String,
    pub port: Option<u16>,
    pub profiles: Vec<String>,
    pub chosen: Vec<String>,
}
/// One Spring endpoint found in the source of a service. `method` is `GET` | `POST` | `PUT` | `DELETE` | `PATCH` | ... | `ANY`;
/// `file` is project-relative and `line` is 1-based (the mapping annotation).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Endpoint {
    pub service_id: String,
    pub service_name: String,
    pub method: String,
    pub path: String,
    pub file: String,
    pub line: u32,
    pub handler: String,
}
/// One request of a `.http` file (`index` counts from 0 inside the file; `line` is 1-based).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HttpRequestInfo {
    pub index: u32,
    pub name: String,
    pub method: String,
    pub url: String,
    pub line: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HttpFile {
    pub path: String,
    pub requests: Vec<HttpRequestInfo>,
}
/// What to send: a saved file's request (`path` + `index`) or a draft (`text`, its first request). `service_id` + `profile` choose
/// the variables (`baseUrl`, the profile's `.env` and properties).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HttpSend {
    pub path: Option<String>,
    pub index: Option<u32>,
    pub text: Option<String>,
    pub profile: Option<String>,
    pub service_id: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HttpHeader {
    pub name: String,
    pub value: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HttpResponse {
    pub method: String,
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<HttpHeader>,
    pub body: String,
    pub size: u64,
    pub truncated: bool,
    pub millis: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GradleTask {
    pub name: String,
    pub group: String,
    pub description: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunInfo {
    pub run_id: String,
}
/// `level`: "error" | "warn" | "info" | "debug" | "plain".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunLine {
    pub level: String,
    pub text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunLogChunk {
    pub lines: Vec<RunLine>,
    pub next: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestRequest {
    pub service_id: String,
    pub filter: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestRunInfo {
    pub run_id: String,
}
/// `status`: "passed" | "failed" | "skipped".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestResult {
    pub class: String,
    pub name: String,
    pub status: String,
    pub millis: u64,
    pub expected: Option<String>,
    pub actual: Option<String>,
    pub path: Option<String>,
    pub line: Option<u32>,
}

// ---- L5 git + terminal
/// `status`: "M" | "A" | "D" | "?" | "R".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChangedFile {
    pub path: String,
    pub status: String,
    pub staged: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GitStatus {
    pub branch: String,
    pub ahead: u32,
    pub behind: u32,
    pub files: Vec<ChangedFile>,
}
/// `kind`: "add" | "remove" | "context". Removed lines are drawn with a red background, never struck through.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiffLine {
    pub kind: String,
    pub text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DiffHunk {
    pub old_start: u32,
    pub new_start: u32,
    pub lines: Vec<DiffLine>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileDiff {
    pub path: String,
    pub hunks: Vec<DiffHunk>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BranchInfo {
    pub name: String,
    pub current: bool,
    pub remote: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlameLine {
    pub author: String,
    pub when: String,
    pub summary: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitInfo {
    pub id: String,
    pub author: String,
    pub when: String,
    pub summary: String,
}
// ---- B3 Git graph, actions, merge preview, conflicts
/// A label on a commit in the graph. `kind`: "branch" | "remote" | "tag"; `current` = the checked-out branch (HEAD points at it).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphRef {
    pub name: String,
    pub kind: String,
    pub current: bool,
}
/// One commit of `git_graph` / `git_history`. `parents` are full ids (the UI lays out the lanes); `at` is unix seconds, `when` the
/// same moment as "2026-12-11 20:04" in Bangkok time.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphCommit {
    pub id: String,
    pub short: String,
    pub parents: Vec<String>,
    pub refs: Vec<GraphRef>,
    pub author: String,
    pub at: i64,
    pub when: String,
    pub summary: String,
}
/// What `git_graph` shows: the commits, and whether the history goes on past `limit`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GraphPage {
    pub commits: Vec<GraphCommit>,
    pub more: bool,
}
/// A file changed by a commit or a merge. `status`: "A" | "M" | "D"; counts are 0 for a binary file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommitFile {
    pub path: String,
    pub status: String,
    pub added: u32,
    pub removed: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StashInfo {
    pub index: u32,
    pub message: String,
    pub when: String,
}
/// The answer of `git_action`. `conflicts` = the action stopped on conflicts (not an error: open them with `git_conflicts`).
/// `before` = the commit HEAD was on before, so the UI can offer Undo (`git_action("undo", {to})`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GitActionResult {
    pub ok: bool,
    pub conflicts: bool,
    pub before: String,
    pub output: String,
}
/// What merging `source` into `target` would do, without touching anything.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MergePreview {
    pub source: String,
    pub target: String,
    pub up_to_date: bool,
    pub fast_forward: bool,
    pub commits: Vec<GraphCommit>,
    pub files: Vec<CommitFile>,
    pub conflicts: Vec<String>,
}
/// A merge, rebase, cherry-pick or revert in progress. `operation`: "" | "merge" | "rebase" | "cherry-pick" | "revert".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConflictState {
    pub operation: String,
    pub label: String,
    pub files: Vec<String>,
}
/// One part of a conflicted file: `kind` "same" (`lines`) or "conflict" (`ours`, `theirs`, `base` when git wrote it).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConflictBlock {
    pub kind: String,
    pub lines: Vec<String>,
    pub ours: Vec<String>,
    pub theirs: Vec<String>,
    pub base: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConflictFile {
    pub path: String,
    pub ours_label: String,
    pub theirs_label: String,
    pub blocks: Vec<ConflictBlock>,
}
/// The terminal's shapes are the shared engine's (`crates/hana-term/src/types.rs`, camelCase JSON, mirrored by hana-ui
/// `lib/terminalTypes.ts`): a shell profile, an opened session, what `terminal_attach` returns, and the event pushed on `terminal`.
pub use hana_term::{TerminalAttach, TerminalEvent, TerminalInfo, TerminalProfile};

// ---- L6 AI + Harness link
/// One model Harness offers for a chat: the id goes back in `AiChatRequest.model`, the label is what the person reads.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessModel {
    pub id: String,
    pub label: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessStatus {
    pub running: bool,
    pub chat_model: Option<String>,
    /// Models the person may pick for a chat (from Harness `/v1/status` `chat.models`); empty on an older Harness.
    #[serde(default)]
    pub models: Vec<HarnessModel>,
    pub completion_model: Option<String>,
    pub used_today: Option<String>,
    /// A Harness key (`hhk_`) is saved in the credential store.
    pub key_set: bool,
    /// When not running: the words key why (`engine.harnessNoKey`, `...NotRunning`, `...Unauthorized`, `...Off`).
    pub reason: Option<String>,
    /// Harness's app version, from its `hello` event.
    pub version: Option<String>,
}
/// Pairing v1 (hana-ui `docs/integration.md` 4d): where the Editor's ask to Harness stands.
/// `state`: `idle` | `waiting` (the user has not answered in Harness yet) | `allowed` (the key is saved) | `denied` | `expired` |
/// `unreachable` (Harness did not answer) | `no_harness` (no `harness.json` with a port: Harness is not running or is off).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessPairing {
    pub state: String,
}
impl HarnessPairing {
    pub fn idle() -> Self {
        HarnessPairing { state: "idle".into() }
    }
    pub fn of(state: &str) -> Self {
        HarnessPairing { state: state.into() }
    }
}
/// A Harness thread whose project folder or worktree holds the open folder (`threads_for_folder`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessThread {
    pub id: String,
    pub title: String,
    /// `working` | `waiting` | `done` | `failed` | `stopped`
    pub status: String,
    pub project: String,
    pub worktree: Option<String>,
    pub updated: String,
}
/// `kind`: "file" | "selection".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContextChip {
    pub kind: String,
    pub path: String,
    pub from_line: Option<u32>,
    pub to_line: Option<u32>,
    /// The text as it is in the editor now (a file with unsaved typing is not the file on disk). `None` = the core reads the file.
    pub text: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiChatRequest {
    pub session_id: String,
    pub text: String,
    pub context: Vec<ContextChip>,
    /// The model chosen for this chat session (one of `HarnessStatus.models`); `None` = Harness's main-chat model.
    #[serde(default)]
    pub model: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiCompleteRequest {
    pub request_id: String,
    pub path: String,
    pub prefix: String,
    pub suffix: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiCompletion {
    pub text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HandOffRequest {
    pub file: String,
    pub from_line: Option<u32>,
    pub to_line: Option<u32>,
    pub text: String,
    pub problems: Vec<Problem>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HandOffResult {
    pub thread_link: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessHunk {
    pub id: String,
    pub path: String,
    pub hunk: DiffHunk,
    pub decided: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessChanges {
    pub thread_id: String,
    pub thread_title: String,
    pub worktree: String,
    pub files: Vec<ChangedFile>,
    pub hunks: Vec<HarnessHunk>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OpenLink {
    pub path: Option<String>,
    pub line: Option<u32>,
    pub col: Option<u32>,
    /// A words key (`engine.linkBad`, `engine.linkNewer`, `engine.linkUnknownFolder`) when the link cannot be opened.
    pub error: Option<String>,
}

// ---- L7 MCP
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpStatus {
    pub enabled: bool,
    pub port: u16,
    pub listening: bool,
    pub key_set: bool,
    /// `http://127.0.0.1:<port>/mcp` while listening.
    pub address: Option<String>,
    /// The key, only while listening (the card's "Copy settings for Claude"); lives in the credential store, never in a file.
    pub key: Option<String>,
    /// `port_busy:<port>`, `key_store:<detail>` or `other:<detail>`: the UI words it.
    pub problem: Option<String>,
}
/// The local MCP server's default port and key prefix (Draw 47635 `hdk_`, Base 47625 `hbk_`, Lens 47615 `hlk_`).
pub const MCP_DEFAULT_PORT: u16 = 47645;
pub const MCP_KEY_PREFIX: &str = "hek_";
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpLogLine {
    pub when: String,
    pub tool: String,
    pub ok: bool,
}

// ---- L8 first run, themes, update
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportResult {
    /// A VS Code user folder was found (false = nothing to import, every other field empty).
    pub found: bool,
    pub keymap: Option<String>,
    pub font_size: Option<u32>,
    pub font_family: Option<String>,
    pub tab_size: Option<u32>,
    /// The VS Code theme's own name, as written in settings.json.
    pub theme_name: Option<String>,
    /// The Hana Editor theme that looks closest.
    pub editor_theme: Option<String>,
    pub recent: Vec<String>,
    /// Own keybindings that map to a Hana Editor command.
    pub keys: Vec<KeyBinding>,
    /// Own keybindings left out (chords, commands Hana Editor does not have).
    pub keys_skipped: u32,
    pub extensions: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyBinding {
    pub command: String,
    pub key: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThemeInfo {
    pub id: String,
    pub name: String,
    pub dark: bool,
}
/// `kind`: "none" | "offer" | "installing" | "failed".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpdateInfo {
    pub available: bool,
    pub version: Option<String>,
    pub notes: Option<String>,
}
/// Payload of `update_progress`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

// ---- B5 debug
/// One breakpoint in a file. `line` is 1-based. `condition` stops only when the expression is true; `log_message` makes a logpoint
/// (prints the text, `{expression}` parts are evaluated, and does not stop). `verified` / `message` come back from the adapter.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugBreakpoint {
    pub line: u32,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub log_message: Option<String>,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub message: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugFileBreakpoints {
    pub path: String,
    pub breakpoints: Vec<DebugBreakpoint>,
}
/// What to debug. `kind`: "service" (Gradle `bootRun` of `service_id`), "test" (Gradle test of `service_id`, `filter` = class or
/// method), "attach_java" (a JVM that already listens on `port`), "node" (a script, project-relative `script`) or "attach_node"
/// (a Node process started with `--inspect` on `port`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct DebugStartRequest {
    pub kind: String,
    #[serde(default)]
    pub service_id: Option<String>,
    #[serde(default)]
    pub profiles: Vec<String>,
    #[serde(default)]
    pub filter: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub script: Option<String>,
}
/// A stack frame. `path` is project-relative when the file is inside the folder, else absolute or `None` (no source: a framework
/// or JDK class); such frames are `hidden` (the UI folds them into one line).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugFrame {
    pub id: i64,
    pub name: String,
    pub path: Option<String>,
    pub line: u32,
    pub col: u32,
    pub hidden: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugScope {
    pub name: String,
    pub reference: i64,
    pub expensive: bool,
}
/// `reference` > 0 means the value has children (`debug_variables(reference)`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugVariable {
    pub name: String,
    pub value: String,
    #[serde(rename = "type", default)]
    pub type_name: Option<String>,
    pub reference: i64,
}
/// `status`: "off" | "starting" | "running" | "paused" | "ended". `detail` is a words key (`engine.debug.*`, with `:argument`) while
/// starting or after a failure. `reason`: "breakpoint" | "step" | "exception" | "pause" | other adapter words.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugState {
    pub status: String,
    pub session_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub detail: Option<String>,
    pub reason: Option<String>,
    pub frames: Vec<DebugFrame>,
    pub frame_id: Option<i64>,
    pub scopes: Vec<DebugScope>,
    pub exit_code: Option<i32>,
    /// The Run-tab run that holds the program's own output (Gradle), when there is one.
    pub run_id: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugEvaluation {
    pub value: String,
    #[serde(rename = "type", default)]
    pub type_name: Option<String>,
    pub reference: i64,
    /// The adapter's own error text (an expression that does not compile), shown as it is.
    pub error: Option<String>,
}
/// `category`: "console" | "stdout" | "stderr" | "result" | "error".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DebugOutput {
    pub category: String,
    pub text: String,
}

// ---- events (payloads)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileChanged {
    pub path: String,
    pub kind: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IndexProgress {
    pub search_id: Option<String>,
    pub done: u64,
    pub total: u64,
    pub finished: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunOutput {
    pub run_id: String,
    pub lines: Vec<RunLine>,
    pub exited: Option<i32>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestResultEvent {
    pub run_id: String,
    pub result: TestResult,
    pub finished: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HarnessChangesEvent {
    pub thread_id: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiChatChunk {
    pub session_id: String,
    pub text: String,
    pub done: bool,
    /// A words key when the answer ended with an error.
    pub error: Option<String>,
    /// Harness's `reset`: a route failed half way and the answer starts again, so the text so far is dropped.
    #[serde(default)]
    pub reset: bool,
}

/// The one command that answers without a lane: the app's own name and version.
pub fn app_info(data_dir: &str) -> AppInfo {
    AppInfo { name: "Hana Editor".into(), version: env!("CARGO_PKG_VERSION").into(), data_dir: data_dir.into() }
}

/// The lane a command belongs to (for the `not_built` words and the docs).
pub fn lane_of(command: &str) -> Option<&'static str> {
    const LANES: &[(&str, &[&str])] = &[
        ("app", &["app_info", "get_settings", "save_settings"]),
        (
            "L1",
            &[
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
            ],
        ),
        (
            "L2",
            &[
                "search_files",
                "search_text",
                "cancel_search",
                "replace_preview",
                "replace_apply",
                "undo_replace",
                "search_symbols",
                "list_commands",
            ],
        ),
        (
            "L3",
            &[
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
            ],
        ),
        (
            "L4",
            &[
                "java_overview",
                "set_project_java",
                "list_services",
                "run_service",
                "stop_service",
                "run_log",
                "run_tests",
                "test_results",
                "rerun_failed",
            ],
        ),
        (
            "L5",
            &[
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
            ],
        ),
        (
            "L6",
            &[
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
            ],
        ),
        (
            "B5",
            &[
                "debug_start",
                "debug_control",
                "debug_state",
                "debug_set_breakpoints",
                "debug_breakpoints",
                "debug_variables",
                "debug_select_frame",
                "debug_evaluate",
            ],
        ),
        ("L7", &["mcp_status", "mcp_set_enabled", "mcp_new_key", "mcp_read_log", "publish_state"]),
        ("L8", &["import_vscode", "list_themes", "check_update", "install_update", "update_last_failure"]),
        ("B6", &["list_endpoints", "http_files", "http_send", "gradle_tasks", "run_gradle_task"]),
    ];
    LANES.iter().find(|(_, names)| names.contains(&command)).map(|(l, _)| *l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_a_lane_and_none_repeats() {
        let mut seen = std::collections::BTreeSet::new();
        for c in COMMANDS {
            assert!(lane_of(c).is_some(), "{c} has no lane");
            assert!(seen.insert(*c), "{c} twice");
        }
    }

    #[test]
    fn settings_keep_unknown_fields() {
        let s: Settings = serde_json::from_str(r#"{"language":"en","from_vscode":{"x":1}}"#).unwrap();
        assert_eq!(s.language, "en");
        assert_eq!(s.tab_size, 4);
        let back = serde_json::to_value(&s).unwrap();
        assert_eq!(back["from_vscode"]["x"], 1);
    }
}
