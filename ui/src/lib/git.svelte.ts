import type { BlameLine, BranchInfo, CommitInfo, DiffHunk, GitStatus } from "./contract";
import { errorKind } from "./api";
import { diffDocument } from "./diffDoc";
import { gutterMarks, type GutterMark } from "./gitMarks";
import { baseName } from "./files";
import { app } from "./state.svelte";
import { t, type MsgKey } from "./i18n";

/** The words of a failed git call: our own `engine.*` key in the chosen language, or git's own text as it wrote it. */
export function gitWords(e: unknown): string {
  const k = errorKind(e);
  const d = typeof k.detail === "string" ? k.detail : "";
  if (d.startsWith("engine.")) return t(d as MsgKey);
  return d || t(`error.${k.kind}` as MsgKey);
}

/** Git state of the open folder: status, branches, recent commits, the commit message being written, and the gutter marks of the
 *  files in view. Everything comes from the core (`git_*`, the machine's own `git`). */
class GitState {
  status = $state<GitStatus | null>(null);
  branches = $state<BranchInfo[]>([]);
  log = $state<CommitInfo[]>([]);
  message = $state("");
  busy = $state<"" | "commit" | "push" | "pull" | "switch">("");
  /** A failed call, in words; "" when fine. `noRepo` is the quiet case of a folder without git. */
  error = $state("");
  noRepo = $state(false);
  done = $state("");
  marks = $state<Record<string, Map<number, GutterMark>>>({});
  blame = $state<BlameLine | null>(null);
  private blameTimer: ReturnType<typeof setTimeout> | null = null;
  private doneTimer: ReturnType<typeof setTimeout> | null = null;

  get staged() { return this.status?.files.filter((f) => f.staged) ?? []; }
  get changedCount() { return new Set(this.status?.files.map((f) => f.path)).size; }
  get branch() { return this.status?.branch ?? ""; }

  async refresh() {
    if (!app.project) { this.status = null; return; }
    try {
      this.status = await app.api.gitStatus();
      this.noRepo = false;
      this.error = "";
      void app.api.gitLog(8).then((l) => (this.log = l)).catch(() => {});
    } catch (e) {
      this.status = null;
      this.noRepo = errorKind(e).detail === "engine.gitNoRepo";
      this.error = this.noRepo ? "" : gitWords(e);
    }
    await this.refreshMarks();
  }

  async loadBranches() {
    try { this.branches = await app.api.gitBranches(); } catch (e) { this.error = gitWords(e); }
  }

  private async act(kind: "commit" | "push" | "pull" | "switch", run: () => Promise<void>) {
    if (this.busy) return;
    this.busy = kind;
    this.error = "";
    try {
      await run();
      if (kind !== "switch") { this.done = t(`git.done.${kind}` as MsgKey); if (this.doneTimer) clearTimeout(this.doneTimer); this.doneTimer = setTimeout(() => (this.done = ""), 2500); }
    } catch (e) {
      this.error = gitWords(e);
    } finally {
      this.busy = "";
      await this.refresh();
    }
  }

  async setStaged(path: string, on: boolean) {
    try { await (on ? app.api.gitStage([path]) : app.api.gitUnstage([path])); } catch (e) { this.error = gitWords(e); }
    await this.refresh();
  }
  commit() { return this.act("commit", async () => { await app.api.gitCommit(this.message); this.message = ""; }); }
  push() { return this.act("push", () => app.api.gitPush()); }
  pull() { return this.act("pull", () => app.api.gitPull()); }
  switchTo(branch: string) { return this.act("switch", async () => { await app.api.gitSwitch(branch); await this.loadBranches(); }); }

  /** The gutter marks (changed lines against HEAD) of every open file, after a status change. */
  async refreshMarks() {
    const next: Record<string, Map<number, GutterMark>> = {};
    for (const f of app.openFiles) {
      if (f.diff || !this.status?.files.some((c) => c.path === f.path)) continue;
      try { next[f.path] = gutterMarks((await app.api.gitDiff(f.path, false)).hunks); } catch { /* an unreadable diff leaves the gutter plain */ }
    }
    this.marks = next;
  }

  /** The diff of `path` as a tab: "<name> ↔ HEAD" (or the staged side). */
  async openDiff(path: string, staged: boolean) {
    const id = `diff:${staged ? "staged" : "head"}:${path}`;
    if (!app.openFiles.some((f) => f.path === id)) {
      let hunks: DiffHunk[] = [];
      try { hunks = (await app.api.gitDiff(path, staged)).hunks; } catch (e) { this.error = gitWords(e); return; }
      const doc = diffDocument(hunks, t("git.diffGap"));
      const name = t(staged ? "git.diffTabStaged" : "git.diffTab", { name: baseName(path) });
      const content = { path: id, text: doc.text || t("git.diffEmpty"), encoding: "UTF-8", line_ending: "LF", read_only: true, size: doc.text.length };
      app.openFiles = [...app.openFiles, { path: id, name, content, text: content.text, diff: { source: path, staged, kinds: doc.kinds, numbers: doc.numbers } }];
    }
    app.active = id;
    app.page = "editor";
  }

  /** Who changed the line the cursor is on (quiet, after the cursor rests). */
  watchCursor(path: string | null, line: number) {
    if (this.blameTimer) clearTimeout(this.blameTimer);
    if (!path || path.startsWith("diff:") || !this.status) { this.blame = null; return; }
    this.blameTimer = setTimeout(async () => {
      try { this.blame = await app.api.gitBlame(path, line); } catch { this.blame = null; }
    }, 400);
  }
}
export const git = new GitState();
