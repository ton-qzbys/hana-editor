import { EditorSelection } from "@codemirror/state";
import type { AiChatChunk, ContextChip } from "./contract";
import { app } from "./state.svelte";
import { editorRef } from "./editorView";
import { errorKind } from "./api";
import { t as tr } from "./i18n";

/** A piece of the project the next question carries. `text` is what is in the editor now (the file may have unsaved typing). */
export interface Chip { kind: "file" | "selection"; path: string; name: string; from: number | null; to: number | null; text: string }
export interface Msg { role: "user" | "assistant"; text: string; chips: Chip[]; /** a words key when the answer ended with an error */ error: string | null; done: boolean; /** ms clock when the question was sent (assistant rows) */ startedAt?: number }
export interface Session { id: string; title: string; messages: Msg[]; busy: boolean; /** the model picked for this chat (null = Harness's main-chat model) */ model: string | null; createdAt: number }
/** What "Apply to file" would change: the lines now in the file at that place and the lines of the code block. */
export interface ApplyPlan { path: string; line: number; removed: string[]; added: string[]; code: string }

const TITLE_CHARS = 28;
/** A project-relative path as an absolute one (the core only reads inside a known folder). */
export const absolute = (rel: string): string => (app.project ? app.project.path.replace(/[\\/]+$/, "") + "/" + rel : rel);

/** The AI side chat: sessions (kept while the window is open; Harness keeps no history), the chips the next question carries, and the
 *  answer that arrives as `ai_chat_chunk` events. Everything goes through Hana Harness (`ai_chat_send`). */
class Ai {
  sessions = $state<Session[]>([]);
  activeId = $state<string | null>(null);
  /** The open file goes with the question unless the person takes it off. */
  useFile = $state(true);
  selection = $state<Chip | null>(null);
  draft = $state("");
  /** Asks the composer to take the focus (a counter). */
  focusN = $state(0);
  /** What the last "send to Harness" did: the link of the new thread, or the words why not. */
  handOff = $state<{ link: string | null; error: string | null; busy: boolean } | null>(null);
  /** Why the last send did not start (a words key). */
  sendError = $state<string | null>(null);
  /** After this long with no text the chat says so and offers "try again" (a CLI route can think for a while before its first word). */
  slowAfterMs = Number(typeof localStorage !== "undefined" ? localStorage.getItem("editor.ai.slowMs") : null) || 45_000;
  private off: (() => void) | undefined;

  get active(): Session | undefined { return this.sessions.find((s) => s.id === this.activeId); }

  /** Listen for answer chunks (App.svelte calls this once); returns the stop function. */
  start(): () => void {
    let stop = false;
    void app.api.onAiChatChunk((c) => this.onChunk(c)).then((off) => { if (stop) off(); else this.off = off; });
    return () => { stop = true; this.off?.(); };
  }

  private onChunk(c: AiChatChunk) {
    const s = this.sessions.find((x) => x.id === c.session_id);
    const m = s?.messages[s.messages.length - 1];
    if (!s || !m || m.role !== "assistant") return;
    if (c.reset) m.text = "";
    m.text += c.text;
    if (c.done) { m.done = true; m.error = c.error; s.busy = false; }
  }

  newSession(): Session {
    // an empty chat is already a new one: do not pile up empty chats
    const empty = this.active;
    if (empty && !empty.messages.length && !empty.busy) { empty.createdAt = Date.now(); return empty; }
    const s: Session = { id: "s" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6), title: "", messages: [], busy: false, model: null, createdAt: Date.now() };
    this.sessions = [...this.sessions, s];
    this.activeId = s.id;
    return s;
  }

  pick(id: string) { this.activeId = id; }

  /** Close a session in the chip row: its history is forgotten. */
  close(id: string) {
    const s = this.sessions.find((x) => x.id === id);
    if (s?.busy) void this.cancel(id);
    this.sessions = this.sessions.filter((x) => x.id !== id);
    if (this.activeId === id) this.activeId = this.sessions[this.sessions.length - 1]?.id ?? null;
  }

  /** Ctrl L: the selected text becomes a chip and the chat opens with the box ready. */
  askAboutSelection() {
    const sel = this.readSelection();
    if (sel) this.selection = sel;
    this.open();
  }

  open() { app.rightOpen = true; app.rightTab = "chat"; this.focusN++; }

  /** The selection of the code area as a chip (null when nothing is selected or no file is in front). */
  readSelection(): Chip | null {
    const v = editorRef.view;
    const f = app.current;
    if (!v || !f) return null;
    const r = v.state.selection.main;
    if (r.empty) return null;
    const from = v.state.doc.lineAt(r.from).number;
    const to = v.state.doc.lineAt(r.to).number;
    return { kind: "selection", path: f.path, name: f.name, from, to, text: v.state.sliceDoc(r.from, r.to) };
  }

  /** The chips the next question carries, in the order they are shown. */
  chips(): Chip[] {
    const out: Chip[] = [];
    const f = app.current;
    if (this.useFile && f) out.push({ kind: "file", path: f.path, name: f.name, from: null, to: null, text: f.text });
    if (this.selection) out.push(this.selection);
    return out;
  }

  async send() {
    const text = this.draft.trim();
    if (!text) return;
    const s = this.active ?? this.newSession();
    if (s.busy) return;
    const chips = this.chips();
    this.draft = "";
    this.selection = null;
    await this.ask(s, text, chips);
  }

  /** The three questions a new chat offers about the file in front (empty when no file is open). */
  suggestions(): string[] {
    const f = app.current;
    return f ? ["ai.suggest.explain", "ai.suggest.bugs", "ai.suggest.tests"] : [];
  }

  /** A suggestion chip: asks at once about the open file. */
  async askSuggestion(key: string) {
    const s = this.active ?? this.newSession();
    if (s.busy || !app.current) return;
    this.useFile = true;
    await this.ask(s, tr(key as never, { name: app.current.name }), this.chips());
  }

  private async ask(s: Session, text: string, chips: Chip[]) {
    this.sendError = null;
    const ctx: ContextChip[] = chips.map((c) => ({ kind: c.kind, path: absolute(c.path), from_line: c.from, to_line: c.to, text: c.text }));
    s.messages.push({ role: "user", text, chips, error: null, done: true }, { role: "assistant", text: "", chips: [], error: null, done: false, startedAt: Date.now() });
    if (!s.title) s.title = text.length > TITLE_CHARS ? text.slice(0, TITLE_CHARS) + "…" : text;
    s.busy = true;
    try {
      await app.api.aiChatSend({ session_id: s.id, text, context: ctx, model: s.model });
    } catch (e) {
      const k = errorKind(e);
      s.busy = false;
      const m = s.messages[s.messages.length - 1];
      m.done = true;
      m.error = typeof k.detail === "string" ? k.detail : "error.harness";
    }
  }

  rename(id: string, title: string) {
    const s = this.sessions.find((x) => x.id === id);
    const v = title.trim();
    if (s && v) s.title = v;
  }

  setModel(id: string, model: string | null) {
    const s = this.sessions.find((x) => x.id === id);
    if (s) s.model = model;
  }

  /** Send the question of an answer that failed or is too slow once more (the failed answer is dropped). */
  async retry(index: number) {
    const s = this.active;
    const q = s?.messages[index - 1];
    if (!s || !q || q.role !== "user") return;
    if (s.busy) {
      await this.cancel(s.id);
      // the core ends the old stream with a `done` of its own: wait for it so it cannot close the new answer
      for (let n = 0; n < 40 && s.busy; n++) await new Promise((r) => setTimeout(r, 50));
      s.busy = false;
    }
    s.messages.splice(index - 1, 2);
    this.draft = q.text;
    this.useFile = q.chips.some((c) => c.kind === "file");
    this.selection = q.chips.find((c) => c.kind === "selection") ?? null;
    await this.send();
  }

  async cancel(id: string | null = this.activeId) {
    if (id) await app.api.aiChatCancel(id).catch(() => {});
  }

  /** What "Apply to file" would do with `code`: replace the selected lines, or add at the cursor line. Null when no file can take it. */
  planApply(code: string): ApplyPlan | null {
    const v = editorRef.view;
    const f = app.current;
    if (!v || !f || f.content.read_only) return null;
    const r = v.state.selection.main;
    const a = v.state.doc.lineAt(r.from);
    const b = v.state.doc.lineAt(r.to);
    const removed = r.empty ? [] : v.state.sliceDoc(r.from, r.to).split("\n");
    return { path: f.path, line: r.empty ? a.number : a.number, removed, added: code.replace(/\n$/, "").split("\n"), code };
  }

  /** Puts the code in: one change in the editor, so one Ctrl Z takes it back (and the Undo button of the chat does the same). */
  applyToFile(code: string): boolean {
    const v = editorRef.view;
    if (!v || app.current?.content.read_only) return false;
    v.dispatch(v.state.changeByRange((r) => ({ changes: { from: r.from, to: r.to, insert: code }, range: EditorSelection.cursor(r.from + code.length) })), { scrollIntoView: true, userEvent: "input.paste" });
    v.focus();
    return true;
  }

  /** Ctrl Z of the editor (loaded when needed, so CodeMirror's commands stay out of the first paint). */
  async undoApply(): Promise<boolean> {
    const v = editorRef.view;
    if (!v) return false;
    const { undo } = await import("@codemirror/commands");
    return undo(v);
  }

  /** "ส่งให้ Harness": this question and its answer become a new ask task in Harness (hand-off v1). */
  async sendToHarness(session: Session, index: number) {
    const answer = session.messages[index];
    const question = session.messages[index - 1];
    const chip = question?.chips.find((c) => c.kind === "selection") ?? question?.chips[0];
    const file = chip?.path ?? app.current?.path;
    if (!file || !answer) return;
    this.handOff = { link: null, error: null, busy: true };
    try {
      const r = await app.api.handOffToHarness({
        file: absolute(file), from_line: chip?.from ?? null, to_line: chip?.to ?? null,
        text: `${question?.text ?? ""}\n\n${answer.text}`.trim(), problems: [],
      });
      this.handOff = { link: r.thread_link, error: null, busy: false };
    } catch (e) {
      const k = errorKind(e);
      this.handOff = { link: null, error: typeof k.detail === "string" ? k.detail : "error.harness", busy: false };
    }
  }

  /** The float over a selection: the selected lines go to Harness as an ask task, with no question of ours. */
  async sendSelectionToHarness() {
    const sel = this.readSelection();
    if (!sel) return;
    if (!this.sessions.length) this.newSession(); // the notice with the Harness link lives in a session
    this.open();
    this.handOff = { link: null, error: null, busy: true };
    try {
      const r = await app.api.handOffToHarness({ file: absolute(sel.path), from_line: sel.from, to_line: sel.to, text: sel.text, problems: [] });
      this.handOff = { link: r.thread_link, error: null, busy: false };
    } catch (e) {
      const k = errorKind(e);
      this.handOff = { link: null, error: typeof k.detail === "string" ? k.detail : "error.harness", busy: false };
    }
  }

  async openHandOff() {
    const l = this.handOff?.link;
    if (l) await app.api.openInHarness(l).catch(() => {});
  }
}

export const ai = new Ai();
