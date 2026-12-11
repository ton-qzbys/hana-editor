/** The in-app terminal's state: the open tabs, the xterm of each one, and the bottom panel's size. Shared by the Hana apps.
 *  One xterm lives as long as its tab (not as long as the panel is shown), so collapsing the panel keeps what is on screen.
 *  The shell itself runs in the app's Rust side (`crates/hana-term`); this file only moves bytes and keeps the tabs. */
import { Terminal } from "@xterm/xterm";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import { FitAddon } from "@xterm/addon-fit";
import type { TerminalApi, TermId as Id, TerminalEvent, TerminalProfile, TerminalSettings } from "./terminalTypes";
import { isMac } from "./keys";
import { failedAfter } from "./terminalMarks";
import { selectionLook } from "./terminalSel";

export interface TermTab {
  id: string;
  profile: string;
  name: string;
  cwd: string;
  /** Exit code once the shell ended (null = ended without a code); undefined while it runs. */
  ended: number | null | undefined;
  /** The shell printed something (its prompt): nothing to wait for any more. */
  firstOutput: boolean;
  openedAt: number;
  /** Exit code of the last command when it failed and help was not asked yet (shells with marks); null otherwise. */
  failed: number | null;
}


interface Inst {
  term: Terminal;
  fit: FitAddon;
  host: HTMLDivElement;
  opened: boolean;
  /** Output that came before the backlog was written, kept in order. */
  ready: boolean;
  queue: Uint8Array[];
  projectId: Id | null;
}

export const TERM_MIN_H = 160;
export const TERM_DEF_H = 280;
/** A shell that is not up within this time gets the "starting" chip; a fast one never shows it. */
export const SLOW_MS = 700;

function read(key: string): string | null { try { return localStorage.getItem(key); } catch { return null; } }
function write(key: string, v: string) { try { localStorage.setItem(key, v); } catch { /* kept for this run only */ } }

const decode = (b64: string): Uint8Array => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));

/** The last two folders of a path, for the chip beside the tabs: `C:\Users\tonas\claude\hana-harness` → `…/claude/hana-harness`. */
export function shortPath(p: string): string {
  const parts = p.split(/[\\/]+/).filter(Boolean);
  return parts.length > 3 ? `…/${parts.slice(-2).join("/")}` : p;
}

/** What an app gives the store when it starts. */
export interface TerminalStart {
  api: TerminalApi;
  /** Read when something starts, so a change in the settings page applies at once. */
  settings: () => TerminalSettings;
  /** The app's words for `terminal.failed`, `terminal.ended` and `terminal.helpFailed` (`{detail}` / `{code}`). */
  words: (key: string, vars?: Record<string, unknown>) => string;
  /** Turns a thrown value into a line of text. */
  errorText?: (e: unknown) => string;
  /** True for a key the window handles itself (open / collapse, ask for help): never typed into the shell. */
  appKey?: (e: KeyboardEvent) => boolean;
  /** localStorage key of the panel height. */
  heightKey?: string;
}

export class TerminalStore {
  open = $state(false);
  tabs = $state<TermTab[]>([]);
  activeId = $state<string | null>(null);
  height = $state(TERM_DEF_H);
  profiles = $state<TerminalProfile[]>([]);
  /** Clock that ticks only while a tab is still starting (drives the "starting" chip). */
  now = $state(Date.now());
  copied = $state(false);
  error = $state("");

  private api: TerminalApi | null = null;
  private words: TerminalStart["words"] = (k) => k;
  private errorText: (e: unknown) => string = (e) => String(e);
  private appKey: (e: KeyboardEvent) => boolean = () => false;
  private heightKey = "hana.terminalHeight";
  private settings: () => TerminalSettings = () => ({ profile: "", profiles: [], preStart: true, copyRule: true, startInProject: true, textSize: 13, colors: "theme" });
  private inst = new Map<string, Inst>();
  private off: (() => void) | null = null;
  private timer: ReturnType<typeof setInterval> | null = null;
  private copiedTimer: ReturnType<typeof setTimeout> | null = null;

  /** Called once the app is ready. */
  start(o: TerminalStart) {
    const { api } = o;
    this.api = api;
    this.settings = o.settings;
    this.words = o.words;
    if (o.errorText) this.errorText = o.errorText;
    if (o.appKey) this.appKey = o.appKey;
    if (o.heightKey) this.heightKey = o.heightKey;
    const h = Number(read(this.heightKey));
    if (Number.isFinite(h) && h >= TERM_MIN_H) this.height = h;
    if (!this.off) this.off = api.onTerminal((e) => this.onEvent(e));
    void api.terminalProfiles().then((p) => (this.profiles = p)).catch(() => {});
  }

  get active(): TermTab | undefined { return this.tabs.find((x) => x.id === this.activeId); }
  /** The active tab is still waiting for its shell and it is taking long. */
  get starting(): { name: string; seconds: string } | null {
    const a = this.active;
    if (!a || a.firstOutput || a.ended !== undefined) return null;
    const ms = this.now - a.openedAt;
    return ms >= SLOW_MS ? { name: a.name, seconds: (ms / 1000).toFixed(1) } : null;
  }

  setHeight(px: number, max: number) {
    this.height = Math.round(Math.min(Math.max(px, TERM_MIN_H), Math.max(TERM_MIN_H, max)));
    write(this.heightKey, String(this.height));
  }

  /** Ctrl J: open (with a first tab when there is none) or collapse. The shells keep running while it is collapsed. */
  async toggle(projectId: Id | null) {
    if (this.open) { this.open = false; return; }
    this.open = true;
    if (this.tabs.length === 0) await this.add(projectId);
    else this.focus();
  }

  /** The shell the panel will want next, started in the background (the app calls this at launch and after each open). */
  prestart(projectId: Id | null) {
    if (!this.api || this.settings().preStart === false) return;
    void this.api.terminalPrestart(projectId, 100, 24).catch(() => {});
  }

  async add(projectId: Id | null, profile: string | null = null) {
    if (!this.api) return;
    this.error = "";
    this.open = true;
    const term = this.makeTerm();
    const host = document.createElement("div");
    host.className = "term-host";
    host.dataset.unicode = term.unicode.activeVersion;
    const fit = new FitAddon();
    term.loadAddon(fit);
    const inst: Inst = { term, fit, host, opened: false, ready: false, queue: [], projectId };
    let info;
    try {
      info = await this.api.terminalOpen(projectId, profile, term.cols, term.rows);
    } catch (e) {
      term.dispose();
      this.error = this.words("terminal.failed", { detail: this.errorText(e) });
      return;
    }
    this.inst.set(info.id, inst);
    this.tabs.push({ id: info.id, profile: info.profile, name: info.name, cwd: info.cwd, ended: undefined, firstOutput: false, openedAt: Date.now(), failed: null });
    this.activeId = info.id;
    this.wire(info.id, inst);
    await this.attach(info.id, inst);
    this.startClock();
    this.prestart(projectId);
  }

  private makeTerm(): Terminal {
    const s = this.settings();
    const term = new Terminal({
      // the app's terminal stack (bundled mono + Thai), then Thai-capable system fonts so a mark never lands on a missing glyph
      fontFamily: `${getComputedStyle(document.documentElement).getPropertyValue("--font-term").trim() || "monospace"}, "Leelawadee UI", "Noto Sans Thai", Tahoma`,
      fontSize: s.textSize || 13,
      lineHeight: Number.parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--lh-ui")) || 1.6,
      cursorBlink: true,
      cursorStyle: "bar",
      scrollback: 5000,
      allowProposedApi: true,
      // the OS key for "paste" sits in a menu we handle ourselves
      rightClickSelectsWord: false,
      macOptionIsMeta: false,
    });
    // Unicode 11 widths: Thai above/below vowels and tone marks are zero width and share the cell of their letter
    term.loadAddon(new Unicode11Addon());
    term.unicode.activeVersion = "11";
    return term;
  }

  private wire(id: string, inst: Inst) {
    const { term } = inst;
    term.onData((data) => {
      const tab = this.tabs.find((x) => x.id === inst.host.dataset.id);
      if (tab && tab.ended !== undefined) {
        if (data === "\r") void this.restart(tab.id);
        return;
      }
      void this.api?.terminalWrite(inst.host.dataset.id ?? id, data).catch(() => {});
    });
    inst.host.dataset.id = id;
    term.attachCustomKeyEventHandler((e) => this.keyHandler(e, term));
  }

  /** Ctrl C copies when text is selected and the rule is on (not on a Mac, where Ctrl C is always the interrupt), else it is the shell's interrupt. Ctrl Shift C and ⌘C always copy.
   *  Ctrl V, Ctrl Shift V and ⌘V are the browser's paste (xterm gets the paste event and sends it). */
  private keyHandler(e: KeyboardEvent, term: Terminal): boolean {
    if (e.type !== "keydown") return true;
    const k = e.key.toLowerCase();
    const mac = isMac();
    // the app's open / collapse key and "Ask for help": handled by the window, never typed into the shell (Ctrl Shift H would be a backspace)
    if (this.appKey(e)) return false;
    const copyAlways = mac ? e.metaKey && k === "c" : e.ctrlKey && e.shiftKey && k === "c";
    if (copyAlways) { if (term.hasSelection()) this.copy(term); return false; }
    if (!mac && e.ctrlKey && !e.shiftKey && !e.metaKey && !e.altKey && k === "c" && this.settings().copyRule !== false && term.hasSelection()) {
      this.copy(term);
      return false;
    }
    if ((mac ? e.metaKey : e.ctrlKey) && k === "v") return false;
    return true;
  }

  private copy(term: Terminal) {
    const text = term.getSelection();
    if (!text) return;
    void navigator.clipboard?.writeText(text).then(() => {
      this.copied = true;
      if (this.copiedTimer) clearTimeout(this.copiedTimer);
      this.copiedTimer = setTimeout(() => (this.copied = false), 1400);
    }).catch(() => {});
    term.clearSelection();
  }

  /** Right click pastes (the app's own context menu has nothing to offer on a terminal). */
  async paste(id: string) {
    const inst = this.inst.get(id);
    if (!inst) return;
    try {
      const text = await navigator.clipboard.readText();
      if (text) inst.term.paste(text);
    } catch { /* the clipboard may be refused: nothing to paste */ }
  }

  private async attach(id: string, inst: Inst) {
    try {
      const a = await this.api!.terminalAttach(id);
      if (a.backlog) { const b = decode(a.backlog); if (b.length) inst.term.write(b); }
      this.markOutput(id, !!a.backlog || a.startMs !== null);
      inst.ready = true;
      for (const q of inst.queue) inst.term.write(q);
      inst.queue = [];
      if (a.exitCode !== null) this.ended(id, a.exitCode);
      const tab = this.tabs.find((x) => x.id === id);
      if (tab) tab.failed = failedAfter(a.command);
    } catch (e) {
      this.error = this.words("terminal.failed", { detail: this.errorText(e) });
    }
  }

  private markOutput(id: string, yes: boolean) {
    const tab = this.tabs.find((x) => x.id === id);
    if (tab && yes) tab.firstOutput = true;
  }

  private onEvent(e: TerminalEvent) {
    const inst = this.inst.get(e.data.id);
    if (!inst) return;
    if (e.type === "output") {
      const bytes = decode(e.data.data);
      this.markOutput(e.data.id, true);
      if (inst.ready) inst.term.write(bytes); else inst.queue.push(bytes);
    } else if (e.type === "command") {
      const tab = this.tabs.find((x) => x.id === e.data.id);
      if (tab) tab.failed = failedAfter(e.data);
    } else {
      this.ended(e.data.id, e.data.code);
    }
  }

  private ended(id: string, code: number | null) {
    const tab = this.tabs.find((x) => x.id === id);
    const inst = this.inst.get(id);
    if (!tab || !inst) return;
    tab.ended = code;
    inst.term.write(`\r\n\x1b[2m${this.words("terminal.ended", { code: code ?? "?" })}\x1b[0m\r\n`);
  }

  /** Enter on a finished shell: the same tab starts the same shell again. */
  async restart(id: string) {
    const tab = this.tabs.find((x) => x.id === id);
    const inst = this.inst.get(id);
    if (!tab || !inst || !this.api) return;
    try {
      const info = await this.api.terminalOpen(inst.projectId, tab.profile, inst.term.cols, inst.term.rows);
      void this.api.terminalClose(id).catch(() => {});
      this.inst.delete(id);
      inst.ready = false;
      inst.queue = [];
      inst.term.reset();
      inst.host.dataset.id = info.id;
      this.inst.set(info.id, inst);
      tab.id = info.id;
      tab.cwd = info.cwd;
      tab.ended = undefined;
      tab.firstOutput = false;
      tab.openedAt = Date.now();
      tab.failed = null;
      if (this.activeId === id) this.activeId = info.id;
      await this.attach(info.id, inst);
      this.startClock();
    } catch (e) {
      this.error = this.words("terminal.failed", { detail: this.errorText(e) });
    }
  }

  select(id: string) {
    this.activeId = id;
  }

  /** Is a help request being made now (the button waits, never twice). */
  asking = $state(false);

  /** "Ask for help": a request to the app in `projectId` with the tab's last command and output (scrubbed by the engine).
   *  The chip goes away once used. Returns what the app made, for the caller to open. */
  async askHelp(id: string, projectId: Id): Promise<unknown> {
    if (!this.api?.terminalAskHelp || this.asking) return;
    this.asking = true;
    this.error = "";
    try {
      const th = await this.api.terminalAskHelp(id, projectId);
      const tab = this.tabs.find((x) => x.id === id);
      if (tab) tab.failed = null;
      return th;
    } catch (e) {
      this.error = this.words("terminal.helpFailed", { detail: this.errorText(e) });
    } finally {
      this.asking = false;
    }
  }

  /** Has the tab a selection on screen (for the right-click menu's copy row). */
  hasSelection(id: string): boolean { return !!this.inst.get(id)?.term.hasSelection(); }
  /** Copies the tab's selection (the right-click menu). */
  copySelection(id: string) { const i = this.inst.get(id); if (i) this.copy(i.term); }

  /** Closes the shell and its tab; the last tab closing collapses the panel. */
  close(id: string) {
    const i = this.tabs.findIndex((x) => x.id === id);
    if (i < 0) return;
    void this.api?.terminalClose(id).catch(() => {});
    this.inst.get(id)?.term.dispose();
    this.inst.delete(id);
    this.tabs.splice(i, 1);
    if (this.activeId === id) this.activeId = this.tabs[Math.min(i, this.tabs.length - 1)]?.id ?? null;
    if (this.tabs.length === 0) this.open = false;
  }

  /** Puts the tab's screen into `container` (the panel body). The terminal is opened on first use. */
  mount(id: string, container: HTMLElement) {
    const inst = this.inst.get(id);
    if (!inst) return;
    container.replaceChildren(inst.host);
    if (!inst.opened) { inst.term.open(inst.host); inst.opened = true; }
    this.theme(id);
    this.fit(id);
  }

  /** Fits the screen to its box and tells the shell the new size. */
  fit(id: string) {
    const inst = this.inst.get(id);
    if (!inst || !inst.opened || !inst.host.isConnected || inst.host.clientWidth === 0) return;
    const before = `${inst.term.cols}x${inst.term.rows}`;
    try { inst.fit.fit(); } catch { return; }
    if (`${inst.term.cols}x${inst.term.rows}` !== before) void this.api?.terminalResize(inst.host.dataset.id ?? id, inst.term.cols, inst.term.rows).catch(() => {});
  }

  focus() {
    const a = this.activeId && this.inst.get(this.activeId);
    if (a && a.opened) a.term.focus();
  }

  /** The colours of the terminal come from the `--t-*` tokens of the panel (they follow the theme). */
  theme(id: string) {
    const inst = this.inst.get(id);
    if (!inst) return;
    const cs = getComputedStyle(inst.host);
    const v = (n: string) => cs.getPropertyValue(n).trim();
    // the panel's own `--t-sel` is a dark red that nearly equals the dark background: work the colour out (>= 3:1, text >= 4:1)
    const sel = selectionLook(v("--t-bg"), v("--t-fg"), v("--t-blue"), v("--t-sel")).over;
    inst.term.options.theme = {
      background: v("--t-bg"), foreground: v("--t-fg"), cursor: v("--t-cursor"), cursorAccent: v("--t-bg"), selectionBackground: sel, selectionInactiveBackground: sel, selectionForeground: v("--t-fg"),
      black: v("--t-fg"), brightBlack: v("--t-dim"), red: v("--t-red"), brightRed: v("--t-red"), green: v("--t-green"), brightGreen: v("--t-green"),
      yellow: v("--t-yellow"), brightYellow: v("--t-yellow"), blue: v("--t-blue"), brightBlue: v("--t-blue"), magenta: v("--t-purple"), brightMagenta: v("--t-purple"),
      cyan: v("--t-cyan"), brightCyan: v("--t-cyan"), white: v("--t-dim"), brightWhite: v("--t-fg"),
    };
  }
  themeAll() { for (const id of this.inst.keys()) this.theme(id); }

  /** The text size from the settings page, for every open terminal. */
  setTextSize(px: number) {
    for (const [id, i] of this.inst) { i.term.options.fontSize = px; this.fit(id); }
  }

  private startClock() {
    if (this.timer) return;
    this.timer = setInterval(() => {
      this.now = Date.now();
      if (this.tabs.every((x) => x.firstOutput || x.ended !== undefined) && this.timer) { clearInterval(this.timer); this.timer = null; }
    }, 200);
  }

  /** Test hook: how a screen reads, as plain text. */
  text(id: string): string {
    const b = this.inst.get(id)?.term.buffer.active;
    if (!b) return "";
    const out: string[] = [];
    for (let y = 0; y < b.length; y++) out.push(b.getLine(y)?.translateToString(true) ?? "");
    return out.join("\n").replace(/\n+$/, "");
  }
}

