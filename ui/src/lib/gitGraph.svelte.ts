import type { CommitFile, ConflictState, FileDiff, GitActionName, GitActionResult, GraphPage, MergePreview, StashInfo } from "./contract";
import { errorKind } from "./api";
import { layoutGraph } from "./graphLayout";
import { app } from "./state.svelte";
import { git, gitWords } from "./git.svelte";
import { t, type MsgKey } from "./i18n";

export const GRAPH_TAB = "view:git-graph";
export type PullMode = "ff" | "merge" | "rebase";
/** What the dialogs of the graph are asking right now. */
export type GraphDialog =
  | { kind: "branch"; from: string; fromLabel: string }
  | { kind: "merge"; source: string; target: string; how: "merge" | "rebase" }
  | { kind: "stash" }
  | { kind: "reset"; id: string; short: string; mode: "soft" | "mixed" | "hard" }
  | { kind: "tag"; id: string; short: string }
  | { kind: "rename"; name: string }
  | { kind: "delete"; name: string; remote: boolean }
  | { kind: "dropStash"; index: number }
  | { kind: "pull" };

const PULL_KEY = "editor.git.pullMode";

/** The Git graph tab (lane B3): the history of every branch, the selected commit with its files, the actions of the toolbar and of the
 *  right-click menus, the undo after an action, and the merge / rebase / cherry-pick that stopped on conflicts. */
class GraphState {
  page = $state<GraphPage | null>(null);
  limit = $state(300);
  filter = $state({ branch: "", author: "", text: "" });
  loading = $state(false);
  error = $state("");
  /** The words of the last action that failed; a dialog shows it inside itself. */
  failed = $state("");
  selected = $state<string | null>(null);
  files = $state<CommitFile[]>([]);
  filesFor = $state("");
  filePath = $state<string | null>(null);
  fileDiff = $state<FileDiff | null>(null);
  stashes = $state<StashInfo[]>([]);
  dialog = $state<GraphDialog | null>(null);
  busy = $state("");
  /** The line after an action that can be taken back: what was done and where HEAD was before. */
  undo = $state<{ label: string; before: string } | null>(null);
  /** A merge, rebase, cherry-pick or revert that is not finished (conflicts, or waiting to be continued). */
  op = $state<ConflictState | null>(null);
  pullMode = $state<PullMode>((typeof localStorage !== "undefined" && (localStorage.getItem(PULL_KEY) as PullMode)) || "ff");
  preview = $state<MergePreview | null>(null);
  previewError = $state("");
  private loadN = 0;

  layout = $derived(layoutGraph(this.page?.commits ?? []));
  get commit() { return this.page?.commits.find((c) => c.id === this.selected) ?? null; }
  get current() { return git.branch; }
  /** Local branches and tags of the whole list, for the dialogs (names only). */
  get refs() {
    const seen = new Map<string, { name: string; kind: string; current: boolean }>();
    for (const c of this.page?.commits ?? []) for (const r of c.refs) if (!seen.has(r.kind + r.name)) seen.set(r.kind + r.name, r);
    return [...seen.values()];
  }

  /** Opens the graph as a tab (or brings it to the front) and loads it. */
  async open() {
    await import("../i18n/gitWords");
    if (!app.openFiles.some((f) => f.path === GRAPH_TAB)) {
      const content = { path: GRAPH_TAB, text: "", encoding: "UTF-8", line_ending: "LF", read_only: true, size: 0 };
      app.openFiles = [...app.openFiles, { view: "graph", path: GRAPH_TAB, name: t("git.g.tab"), content, text: "" }];
    }
    app.active = GRAPH_TAB;
    app.page = "editor";
    void this.load();
  }

  /** Opens one conflicted file in the three-column view (its own tab). */
  async openConflict(file: string) {
    await import("../i18n/gitWords");
    const path = `conflict:${file}`;
    if (!app.openFiles.some((f) => f.path === path)) {
      const content = { path, text: "", encoding: "UTF-8", line_ending: "LF", read_only: true, size: 0 };
      app.openFiles = [...app.openFiles, { view: "conflict", path, name: `${file.split("/").pop()} · ${t("git.c.tab")}`, content, text: "" }];
    }
    app.active = path;
    app.page = "editor";
  }

  async load() {
    if (!app.project) return;
    const n = ++this.loadN;
    this.loading = true;
    try {
      const page = await app.api.gitGraph(this.limit, { branch: this.filter.branch, author: this.filter.author, text: this.filter.text });
      if (n !== this.loadN) return;
      this.page = page;
      if (this.selected && !page.commits.some((c) => c.id === this.selected)) this.selected = null;
      if (!this.selected && page.commits.length) await this.select(page.commits.find((c) => c.refs.some((r) => r.current))?.id ?? page.commits[0].id);
    } catch (e) {
      if (n === this.loadN) { this.page = null; this.error = errorKind(e).detail === "engine.gitNoRepo" ? t("git.noRepo") : gitWords(e); }
    } finally {
      if (n === this.loadN) this.loading = false;
    }
    void this.loadOp();
    void app.api.gitStashes().then((s) => (this.stashes = s)).catch(() => {});
  }

  async more() {
    if (!this.page?.more || this.loading) return;
    this.limit += 300;
    await this.load();
  }

  setFilter(patch: Partial<{ branch: string; author: string; text: string }>) {
    this.filter = { ...this.filter, ...patch };
    this.limit = 300;
    void this.load();
  }

  async select(id: string) {
    this.selected = id;
    this.filePath = null;
    this.fileDiff = null;
    try {
      const files = await app.api.gitCommitFiles(id);
      if (this.selected !== id) return;
      this.files = files;
      this.filesFor = id;
      if (files.length) await this.selectFile(files[0].path);
    } catch (e) { this.files = []; this.error = gitWords(e); }
  }

  async selectFile(path: string) {
    const id = this.selected;
    if (!id) return;
    this.filePath = path;
    try {
      const d = await app.api.gitCommitDiff(id, path);
      if (this.selected === id && this.filePath === path) this.fileDiff = d;
    } catch { this.fileDiff = null; }
  }

  async loadOp() {
    try { this.op = await app.api.gitConflicts(); if (!this.op.operation) this.op = null; } catch { this.op = null; }
  }

  setPullMode(m: PullMode) {
    this.pullMode = m;
    try { localStorage.setItem(PULL_KEY, m); } catch { /* private mode */ }
  }

  /** Runs one action. `label` is what the Undo line says; `undoable` = it moved HEAD and `reset --keep` can take it back. */
  async run(action: GitActionName, args: Record<string, unknown> = {}, label = "", undoable = false): Promise<GitActionResult | null> {
    if (this.busy) return null;
    this.busy = action;
    this.error = "";
    this.failed = "";
    this.undo = null;
    let res: GitActionResult | null = null;
    try {
      res = await app.api.gitAction(action, args);
      if (res.conflicts) { this.error = ""; }
      else if (undoable && res.before) this.undo = { label, before: res.before };
      else if (label && res.ok) this.notice(label);
    } catch (e) {
      this.failed = this.error = gitWords(e);
    } finally {
      this.busy = "";
      await Promise.all([git.refresh(), this.load(), git.loadBranches()]);
      void app.reloadFiles(null);
    }
    return res;
  }

  private doneTimer: ReturnType<typeof setTimeout> | null = null;
  done = $state("");
  notice(text: string) {
    this.done = text;
    if (this.doneTimer) clearTimeout(this.doneTimer);
    this.doneTimer = setTimeout(() => (this.done = ""), 3500);
  }

  async takeBack() {
    const u = this.undo;
    if (!u) return;
    await this.run("undo", { to: u.before }, t("git.g.undone", { what: u.label }));
  }

  fetch() { return this.run("fetch", {}, t("git.g.fetched")); }
  /** Pull in the chosen way. Fast-forward only that cannot move forward (both sides have new commits) asks merge or rebase instead of just failing. */
  async pull() {
    const res = await this.run("pull", { mode: this.pullMode }, t("git.done.pull"), this.pullMode !== "ff");
    if (!res && this.pullMode === "ff" && this.failed === t("engine.gitDiverged" as MsgKey)) { this.error = ""; this.failed = ""; this.dialog = { kind: "pull" }; }
    return res;
  }
  /** One tab with the history of a file, or of lines `from`-`to` of it (the "History of these lines" menu row). */
  async openHistory(file: string, from?: number, to?: number) {
    await import("../i18n/gitWords");
    const range = from && to ? `#${from}-${to}` : "";
    const path = `history:${file}${range}`;
    const base = file.split("/").pop() ?? file;
    if (!app.openFiles.some((f) => f.path === path)) {
      const content = { path, text: "", encoding: "UTF-8", line_ending: "LF", read_only: true, size: 0 };
      const name = range ? t("git.h.tabLines", { name: base, from: from!, to: to! }) : t("git.h.tab", { name: base });
      app.openFiles = [...app.openFiles, { view: "history", path, name, content, text: "" }];
    }
    app.active = path;
    app.page = "editor";
  }
  /** Shows one commit in the Git graph tab. */
  async showInGraph(id: string) {
    await this.open();
    await this.select(id);
  }
  push() { return this.run("push", {}, t("git.done.push")); }
  checkout(branch: string) { return git.switchTo(branch).then(() => this.load()); }
  cherryPick(id: string, short: string) { return this.run("cherry_pick", { id }, t("git.g.did.cherryPick", { id: short }), true); }
  revert(id: string, short: string) { return this.run("revert", { id }, t("git.g.did.revert", { id: short }), true); }
  async stashPush(message: string) { return this.run("stash_push", { message }, t("git.g.did.stash")); }
  stashApply(index: number, pop: boolean) { return this.run(pop ? "stash_pop" : "stash_apply", { index }, t(pop ? "git.g.did.stashPop" : "git.g.did.stashApply")); }

  /** The first look at a merge: what comes in and what would conflict, before anything is touched. */
  async previewMerge(source: string, target: string) {
    this.preview = null;
    this.previewError = "";
    try { this.preview = await app.api.gitMergePreview(source, target); } catch (e) { this.previewError = gitWords(e); }
  }

  /** The words of an operation's name ("merge" → "Merge"). */
  opWord(op: string): string { return t(`git.g.op.${op}` as MsgKey); }
}
export const graph = new GraphState();
