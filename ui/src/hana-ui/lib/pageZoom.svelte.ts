/** Page zoom (responsive system 2026-12-02): Ctrl + / Ctrl − zoom the whole window, like a browser, separate from the text size.
 *  In the app it is the webview's own zoom (Tauri `setZoom`, permission `core:webview:allow-set-webview-zoom`); the window then
 *  counts as narrower and the layout rule folds what does not fit. In a plain browser (the mock) the browser zooms by itself,
 *  so the keys are left to it. The status bar shows the zoom while it is not 100% and a click puts it back.
 *  Kept in the webview's local storage on this machine. */
export const PAGE_ZOOM_KEY = "hana.pageZoom";
import { matches } from "./keys";
import { inTauri } from "./window";
export const ZOOM_STEPS = [0.8, 0.9, 1, 1.1, 1.25, 1.5];

export function parseZoom(v: unknown): number {
  const n = typeof v === "string" ? Number(v) : typeof v === "number" ? v : NaN;
  return ZOOM_STEPS.includes(n) ? n : 1;
}
/** The next step up or down from `cur`, stopping at the ends (a value between steps goes to the nearest one that way). */
export function stepZoom(cur: number, by: 1 | -1): number {
  if (by > 0) return ZOOM_STEPS.find((z) => z > cur + 1e-6) ?? ZOOM_STEPS[ZOOM_STEPS.length - 1];
  return [...ZOOM_STEPS].reverse().find((z) => z < cur - 1e-6) ?? ZOOM_STEPS[0];
}

type Zoomer = (scale: number) => Promise<void>;

export class PageZoomState {
  /** localStorage key; apps set their own before `init` (`base.zoom`, `lens.zoom`). */
  storageKey = PAGE_ZOOM_KEY;
  level = $state(1);
  private zoomer: Zoomer | null = null;

  /** true in the app, where Hana zooms the webview itself; false in a browser. */
  get active(): boolean { return this.zoomer !== null; }
  get pct(): number { return Math.round(this.level * 100); }

  /** The app's start: the webview's own zoom inside Tauri, nothing in a plain browser (the browser zooms by itself). */
  async initApp(storageKey?: string) {
    if (storageKey) this.storageKey = storageKey;
    let zoomer: Zoomer | null = null;
    if (inTauri()) {
      zoomer = await import("@tauri-apps/api/webview").then((w) => (s: number) => w.getCurrentWebview().setZoom(s)).catch(() => null);
    }
    this.init(zoomer);
  }

  /** `zoomer` is the webview zoom in the app, or null in a browser. */
  init(zoomer: Zoomer | null) {
    this.zoomer = zoomer;
    if (!zoomer) return;
    let saved: unknown = null;
    try { saved = localStorage.getItem(this.storageKey); } catch { /* private mode */ }
    this.level = parseZoom(saved);
    if (this.level !== 1) this.apply();
  }

  set(level: number) {
    if (!this.zoomer) return;
    this.level = parseZoom(level);
    try { localStorage.setItem(this.storageKey, String(this.level)); } catch { /* keep for this run only */ }
    this.apply();
  }
  step(by: 1 | -1) { this.set(stepZoom(this.level, by)); }
  reset() { this.set(1); }

  private apply() {
    const remeasure = () => { if (typeof window !== "undefined") window.dispatchEvent(new Event("resize")); };
    // measure again once the webview has zoomed (not every webview sends a resize for it);
    // a webview that refuses (old WebKit) leaves the size as it was rather than breaking the app
    void this.zoomer?.(this.level).then(remeasure, () => {});
  }
}

export const pageZoom = new PageZoomState();

/** Ctrl + / Ctrl = zoom in, Ctrl − zoom out, Ctrl 0 back to 100%. Works on a Thai layout too (the physical key, via `matches`). */
export function zoomKeyOf(e: Parameters<typeof matches>[0], mac?: boolean): "in" | "out" | "reset" | null {
  if (matches(e, "Mod++", mac) || matches(e, "Mod+=", mac)) return "in";
  if (matches(e, "Mod+-", mac) || matches(e, "Mod+_", mac)) return "out";
  if (matches(e, "Mod+0", mac)) return "reset";
  return null;
}
/** Handles one key press for the page zoom; true when it was a zoom key and the app zooms (so the caller stops the event).
 *  In a plain browser it does nothing and the browser zooms itself. */
export function handleZoomKey(e: Parameters<typeof matches>[0], zoom: PageZoomState = pageZoom): boolean {
  const k = zoomKeyOf(e);
  if (!k || !zoom.active) return false;
  if (k === "in") zoom.step(1); else if (k === "out") zoom.step(-1); else zoom.reset();
  return true;
}
