import { untrack } from "svelte";
import { textSize } from "./textSize.svelte";
/** Sidebar fold, shared by every Hana app (Harness behaviour, Lens's resizable edge): the title bar button and Ctrl B fold it,
 *  folded = fully hidden; a hover on the button slides it out over the page, a click pins it; a narrow window folds it by itself
 *  while the person's choice is kept. The choice and the dragged width are kept in localStorage under the app's own keys. */

export interface LayoutOptions {
  /** localStorage keys start with this, e.g. "base" → "base.sidebarCollapsed", "base.sidebarWidth". */
  prefix: string;
  /** The usual width in px. */
  sidebarW?: number;
  sidebarMin?: number;
  sidebarMax?: number;
  /** The page beside the sidebar never gets narrower than this: below it the sidebar folds by itself. */
  mainMin?: number;
  /** Below this window width the sidebar starts folded until the person chooses. */
  narrow?: number;
}
/** Arrow keys on the edge: 16 px, with Shift 64. */
export const SIDEBAR_STEP = 16;
export const SIDEBAR_STEP_BIG = 64;
/** Hover on the folded sidebar's button: it slides out at once, and folds back this long after the pointer leaves. */
export const PEEK_CLOSE_MS = 200;

function read(key: string): string | null { try { return localStorage.getItem(key); } catch { return null; } }
function write(key: string, v: string) { try { localStorage.setItem(key, v); } catch { /* private mode: kept for this run only */ } }

/** Ctrl B (⌘ B on a Mac). By the physical key too, so it works while a Thai keyboard layout types "ฺ" there. */
export function isSidebarKey(e: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">): boolean {
  if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return false;
  return e.code === "KeyB" || e.key.toLowerCase() === "b";
}

export class Layout {
  readonly SIDEBAR_W: number;
  readonly SIDEBAR_MIN: number;
  readonly SIDEBAR_MAX: number;
  private readonly mainMin0: number;
  private readonly narrow0: number;
  /** In px at 100% text; both follow the text size (a bigger text needs a wider page, so the sidebar folds sooner). */
  get MAIN_MIN(): number { return Math.round(this.mainMin0 * textSize.scale); }
  get NARROW(): number { return Math.round(this.narrow0 * textSize.scale); }
  readonly KEY_SIDEBAR: string;
  readonly KEY_SIDEBAR_W: string;
  constructor(o: LayoutOptions) {
    this.SIDEBAR_W = o.sidebarW ?? 280;
    this.SIDEBAR_MIN = o.sidebarMin ?? 240;
    this.SIDEBAR_MAX = o.sidebarMax ?? 480;
    this.mainMin0 = o.mainMin ?? 640;
    this.narrow0 = o.narrow ?? 1024;
    this.KEY_SIDEBAR = `${o.prefix}.sidebarCollapsed`;
    this.KEY_SIDEBAR_W = `${o.prefix}.sidebarWidth`;
    this.sideW = this.SIDEBAR_W;
  }
  /** true = folded, false = open, once the person chose; null = decide from the window width. */
  sidebarPref = $state<boolean | null>(null);
  width = $state(1280);
  /** The sidebar's own width when last drawn in the row. */
  sideW = $state(0);
  /** The width the person dragged it to; null = the usual width. */
  userW = $state<number | null>(null);
  /** The sidebar shown over the page while it is folded for lack of room (Ctrl B or a click on the title bar button; Esc / outside click close it). */
  floatOpen = $state(false);
  private floatClosedAt = -1000;
  /** The folded sidebar slid out for a moment: the pointer rests on the fold button (or on the sidebar it opened). */
  peek = $state(false);
  private peekTimer: ReturnType<typeof setTimeout> | undefined;

  /** What the person wants: their own choice, else open in a wide window. Kept while the sidebar folds by itself. */
  get wantsOpen(): boolean { return this.sidebarPref === null ? this.width >= this.NARROW : !this.sidebarPref; }
  /** The sidebar wants to be open but the page would be too narrow beside it. */
  get autoFolded(): boolean { return this.wantsOpen && this.width - this.sideWidth < this.MAIN_MIN; }
  /** The sidebar is not in the row (chosen, or folded for room). */
  get collapsed(): boolean { return !this.wantsOpen || this.autoFolded; }
  /** The sidebar floats over the page: opened with Ctrl B while folded for room, or slid out by a hover on the fold button. */
  get sidebarFloat(): boolean { return (this.floatOpen && this.autoFolded) || (this.peek && this.collapsed); }

  /** The width the sidebar is drawn at. */
  get sideWidth(): number { return this.userW ?? this.SIDEBAR_W; }
  /** The widest it may be dragged in this window: the page beside it keeps `this.MAIN_MIN` (the auto-fold rule would fold it otherwise). */
  get sideMax(): number { return Math.max(this.SIDEBAR_MIN, Math.min(this.SIDEBAR_MAX, this.width - this.MAIN_MIN)); }
  /** Drag / keys on the edge; null (Home, double-click) = back to the usual width. `save` false while dragging (saved on let go). */
  setUserWidth(w: number | null, save = true) {
    this.userW = w === null ? null : Math.round(Math.min(this.sideMax, Math.max(this.SIDEBAR_MIN, w)));
    if (this.userW === this.SIDEBAR_W) this.userW = null;
    if (save) {
      if (this.userW === null) { try { localStorage.removeItem(this.KEY_SIDEBAR_W); } catch { /* private mode */ } }
      else write(this.KEY_SIDEBAR_W, String(this.userW));
    }
  }

  /** Reads nothing reactive on its own: run inside an effect, it must not start again when the width or fold changes. */
  init(win: Window = window) {
    return untrack(() => this.start(win));
  }
  private start(win: Window) {
    const s = read(this.KEY_SIDEBAR);
    this.sidebarPref = s === "1" ? true : s === "0" ? false : null;
    const w = Number(read(this.KEY_SIDEBAR_W));
    this.userW = Number.isFinite(w) && w >= this.SIDEBAR_MIN && w <= this.SIDEBAR_MAX && w !== this.SIDEBAR_W ? Math.round(w) : null;
    const measure = () => {
      this.width = win.innerWidth;
      if (!this.autoFolded) this.floatOpen = false;
      if (!this.collapsed) this.peek = false;
    };
    measure();
    win.addEventListener("resize", measure);
    return () => win.removeEventListener("resize", measure);
  }
  /** Only while it sits in the row: floating, its width says nothing about the room it takes. */
  setSideWidth(w: number) { if (!this.collapsed && !this.sidebarFloat && w > 0) this.sideW = Math.round(w); }
  setCollapsed(v: boolean) { this.floatOpen = false; this.endPeek(); this.sidebarPref = v; write(this.KEY_SIDEBAR, v ? "1" : "0"); }

  /** Ctrl B and the title bar button. Folded for room, the choice stays "open" and the sidebar floats over the page instead. */
  toggleSidebar(now = performance.now()) {
    const peeking = this.peek && !this.floatOpen;
    this.endPeek();
    if (this.autoFolded) {
      // a click on the button while the sidebar is only slid out pins it
      if (peeking) { this.floatOpen = true; return; }
      if (this.floatOpen || now - this.floatClosedAt < 300) this.closeFloat();
      else this.floatOpen = true;
      return;
    }
    // folded by choice: the click (also one while it is slid out) puts it back in the row
    this.setCollapsed(!this.collapsed);
    // asked open in a window too narrow for it: it floats over the page at once (else the press would show nothing)
    if (this.autoFolded) this.floatOpen = true;
  }
  /** The outside-click rule closes the floating sidebar on mousedown, before the toggle's click: that click then means "close", not "open again". */
  closeFloat() {
    const e = typeof window === "undefined" ? undefined : window.event;
    const onTrigger = e?.type === "mousedown" && e.target instanceof Element && e.target.closest('[data-testid="sidebar-toggle"]') !== null;
    // a press on the button while the sidebar is only slid out is the start of a pin (toggleSidebar), not a close
    if (onTrigger && this.peek && !this.floatOpen) return;
    const pinned = this.floatOpen;
    this.floatOpen = false;
    this.endPeek();
    this.floatClosedAt = onTrigger && pinned ? performance.now() : -1000;
  }
  /** The pointer came onto the fold button or the slid-out sidebar. Only a pointer: Tab onto the button never slides it out. */
  peekEnter() {
    clearTimeout(this.peekTimer);
    if (!this.collapsed || this.sidebarFloat) return;
    this.peek = true;
  }
  /** The pointer left both: the sidebar folds back after a short grace (coming back in time keeps it). A pinned one stays. */
  peekLeave() {
    clearTimeout(this.peekTimer);
    if (!this.peek) return;
    this.peekTimer = setTimeout(() => { this.peek = false; }, PEEK_CLOSE_MS);
  }
  /** Keep it open: the pointer is back on the sidebar within the grace. */
  peekStay() { clearTimeout(this.peekTimer); }
  endPeek() { clearTimeout(this.peekTimer); this.peek = false; }
}

