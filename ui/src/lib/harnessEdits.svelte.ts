import type { HarnessChanges, HarnessHunk, HarnessThread } from "./contract";
import { app } from "./state.svelte";
import { harness } from "./harness.svelte";
import { ai } from "./ai.svelte";
import { errorKind } from "./api";

/** What Hana Harness is changing in the open folder right now (lane L6, fork C): the Harness thread that works on this folder, its changed
 *  files and hunks (read from the thread's worktree through the apps API). A hunk is taken (รับ = marked seen), refused (ไม่รับ = the core
 *  writes the revert into the worktree) or the whole thread is reviewed in Harness. The Editor never merges. */
class HarnessEdits {
  threads = $state<HarnessThread[]>([]);
  changes = $state<HarnessChanges | null>(null);
  error = $state<string | null>(null);
  private off: (() => void) | undefined;

  /** The thread shown: one that is working, else the first. */
  get thread(): HarnessThread | null { return this.threads.find((x) => x.status === "working") ?? this.threads[0] ?? null; }
  get working(): HarnessThread | null { return this.threads.find((x) => x.status === "working") ?? null; }
  get open(): HarnessHunk[] { return (this.changes?.hunks ?? []).filter((h) => !h.decided); }
  get files(): { path: string; status: string; hunks: HarnessHunk[] }[] {
    const c = this.changes;
    if (!c) return [];
    return c.files
      .map((f) => ({ path: f.path, status: f.status, hunks: this.open.filter((h) => h.path === f.path) }))
      .filter((f) => f.hunks.length || f.status === "A");
  }
  hunksOf(path: string): HarnessHunk[] { return this.open.filter((h) => h.path === path); }

  async refresh() {
    if (!app.project || !harness.running) { this.threads = []; this.changes = null; return; }
    this.threads = await app.api.harnessThreads(app.project.path).catch(() => []);
    const t = this.thread;
    this.changes = t ? await app.api.harnessChanges(t.id).catch(() => null) : null;
  }

  start(): () => void {
    let gone = false;
    void app.api.onHarnessChanges(() => void this.refresh()).then((o) => { if (gone) o(); else this.off = o; });
    return () => { gone = true; this.off?.(); };
  }

  async decide(h: HarnessHunk, accept: boolean) {
    const t = this.changes?.thread_id;
    if (!t) return;
    this.error = null;
    try {
      await app.api.decideHunk(t, h.id, accept);
    } catch (e) {
      const k = errorKind(e);
      this.error = typeof k.detail === "string" ? k.detail : "error.harness";
    }
    await this.refresh();
  }

  /** "รับทั้งหมด": the review of the whole thread is Harness's; the link opens it there. */
  async review() {
    const id = this.changes?.thread_id ?? this.thread?.id;
    if (id) await app.api.openInHarness(`hanaharness://open?v=1&thread=${encodeURIComponent(id)}`).catch(() => {});
  }

  /** "ถามว่าทำไม": a question about the hunk goes into the chat box. */
  askWhy(h: HarnessHunk, text: string) {
    ai.draft = text.replace("{line}", String(h.hunk.new_start));
    ai.open();
  }
}

export const edits = new HarnessEdits();
