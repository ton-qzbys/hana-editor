/** Text size (issue #169, responsive system 2026-12-02): the size of the words, and the controls that hold them.
 *  It is the root font size: every `--fs-*` token and the control heights (`--h-control*`) are in rem and follow it, while the frame
 *  (sidebar, title bar, status bar) and the spacing stay in px. The window keeps its real width, so the layout rule
 *  (layout.svelte.ts) decides what folds. Zooming the whole window is a separate thing: pageZoom.svelte.ts (Ctrl + / Ctrl −).
 *  Kept in the webview's local storage on this machine, like the theme. */
export type TextSize = "small" | "normal" | "large" | "xlarge";
export const TEXT_SIZE_KEY = "hana.textSize";
export const TEXT_SIZES: TextSize[] = ["small", "normal", "large", "xlarge"];
export const TEXT_SCALE: Record<TextSize, number> = { small: 0.9, normal: 1, large: 1.15, xlarge: 1.3 };
/** The root font size the rem tokens are written against. */
export const ROOT_PX = 16;

/** A saved value from before: 75% ("xsmall") is gone, its users move to 90%. */
export function parseSize(v: unknown): TextSize {
  if (v === "xsmall") return "small";
  return typeof v === "string" && (TEXT_SIZES as string[]).includes(v) ? (v as TextSize) : "normal";
}
/** One step bigger or smaller, stopping at the ends. */
export function stepSize(cur: TextSize, by: 1 | -1): TextSize {
  const i = Math.max(0, Math.min(TEXT_SIZES.length - 1, TEXT_SIZES.indexOf(cur) + by));
  return TEXT_SIZES[i];
}
/** `?text=90` (or 100 / 115 / 130) in the address, for screenshots and tests; never saved. */
export function sizeFromQuery(q: string | null): TextSize | null {
  const hit = TEXT_SIZES.find((k) => String(Math.round(TEXT_SCALE[k] * 100)) === q);
  return hit ?? null;
}

class TextSizeState {
  /** localStorage key; apps may set their own before `init`. */
  storageKey = TEXT_SIZE_KEY;
  choice = $state<TextSize>("normal");
  /** Always 1 now (no CSS zoom any more). Kept until the layout and the popups stop dividing by it (responsive PRs 1-3). */
  readonly cssScale = 1;

  get scale(): number { return TEXT_SCALE[this.choice]; }
  /** One rem in CSS pixels at the chosen size. */
  get rem(): number { return ROOT_PX * this.scale; }

  init(query: URLSearchParams) {
    let saved: unknown = null;
    try { saved = localStorage.getItem(this.storageKey); } catch { /* private mode */ }
    this.choice = sizeFromQuery(query.get("text")) ?? parseSize(saved);
    this.apply();
  }

  set(choice: TextSize) {
    this.choice = choice;
    try { localStorage.setItem(this.storageKey, choice); } catch { /* private mode: keep for this run only */ }
    this.apply();
  }
  step(by: 1 | -1) { this.set(stepSize(this.choice, by)); }

  private apply() {
    const s = this.scale;
    if (typeof document !== "undefined") document.documentElement.style.fontSize = s === 1 ? "" : `${ROOT_PX * s}px`;
    // the layout measures again: what fits beside the main chat depends on the text size
    if (typeof window !== "undefined") window.dispatchEvent(new Event("resize"));
  }
}

export const textSize = new TextSizeState();

/** Window pixels to the CSS pixels a `position: fixed` box is placed in. Without CSS zoom they are the same;
 *  kept so the popups that call it keep working until responsive PRs 2-3 remove the calls. */
export const toCss = (px: number): number => px / textSize.cssScale;
