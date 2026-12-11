import type { ReplacePreview, ReplaceRequest, TextHit, TextSearchRequest } from "./contract";
import { errorKind } from "./api";
import { app } from "./state.svelte";

/** The text search of the Search side view and its replace (lane L2). One instance, so the search stays when another view is open. */
export const HIT_LIMIT = 1000;
const DEBOUNCE_MS = 150;

class SearchState {
  query = $state("");
  matchCase = $state(false);
  wholeWord = $state(false);
  regex = $state(false);
  include = $state("");
  exclude = $state("");
  replacement = $state("");
  hits = $state<TextHit[]>([]);
  status = $state<"idle" | "searching" | "done" | "bad" | "failed">("idle");
  /** The kind or `engine.*` key behind a `bad` / `failed` status. */
  reason = $state("");
  preview = $state<ReplacePreview | null>(null);
  /** The last project replace: its undo token and what it did (shown as one quiet line with an Undo button). */
  done = $state<{ token: string; changes: number; files: number } | null>(null);
  undone = $state(false);
  private seq = 0;
  private timer: ReturnType<typeof setTimeout> | undefined;

  get fileCount(): number { return new Set(this.hits.map((h) => h.path)).size; }
  get limited(): boolean { return this.hits.length >= HIT_LIMIT; }

  request(searchId = ""): TextSearchRequest {
    return { search_id: searchId, query: this.query, match_case: this.matchCase, whole_word: this.wholeWord, regex: this.regex, include: this.include.trim() || null, exclude: this.exclude.trim() || null, limit: HIT_LIMIT };
  }
  replaceRequest(paths: string[] | null): ReplaceRequest { return { search: this.request(), replacement: this.replacement, paths }; }

  /** Starts a search after a short pause in typing; an older one still running is cancelled. */
  schedule() {
    clearTimeout(this.timer);
    this.done = null; this.undone = false;
    if (!this.query) { this.hits = []; this.status = "idle"; return; }
    this.status = "searching";
    this.timer = setTimeout(() => void this.run(), DEBOUNCE_MS);
  }

  async run() {
    const mine = ++this.seq;
    if (!this.query) { this.hits = []; this.status = "idle"; return; }
    this.status = "searching";
    const id = `s${mine}`;
    if (mine > 1) void app.api.cancelSearch(`s${mine - 1}`).catch(() => {});
    try {
      const hits = await app.api.searchText(this.request(id));
      if (mine !== this.seq) return;
      this.hits = hits; this.status = "done";
    } catch (e) {
      if (mine !== this.seq) return;
      const err = errorKind(e);
      if (err.kind === "cancelled") return;
      this.hits = []; this.status = err.kind === "bad_pattern" ? "bad" : "failed"; this.reason = err.detail ?? err.kind;
    }
  }

  toggle(which: "matchCase" | "wholeWord" | "regex") { this[which] = !this[which]; this.schedule(); }

  /** Opens the review of every change before anything is written. */
  async review() {
    try { this.preview = await app.api.replacePreview(this.replaceRequest(null)); } catch (e) { this.status = "failed"; this.reason = errorKind(e).detail ?? errorKind(e).kind; }
  }

  async apply(paths: string[]) {
    const preview = this.preview;
    this.preview = null;
    if (!preview) return;
    const token = await app.api.replaceApply(this.replaceRequest(paths));
    const chosen = preview.files.filter((f) => paths.includes(f.path));
    this.done = { token, changes: chosen.reduce((n, f) => n + f.changes.length, 0), files: chosen.length };
    this.undone = false;
    await app.reloadFiles(paths);
    await this.run();
  }

  async undo() {
    const d = this.done;
    if (!d) return;
    await app.api.undoReplace(d.token);
    this.done = null; this.undone = true;
    await app.reloadFiles(null);
    await this.run();
  }
}
export const search = new SearchState();
