const seg = typeof Intl !== "undefined" && "Segmenter" in Intl ? new Intl.Segmenter(undefined, { granularity: "grapheme" }) : null;

/** Cuts `text` to at most `max` characters with a trailing "…". Counts what a reader sees (graphemes), so a Thai tone mark or vowel is
 *  never left without its consonant. Used where a status bar item could push the items on its right out of the window. */
export function ellipsize(text: string, max: number): string {
  const parts = seg ? Array.from(seg.segment(text), (s) => s.segment) : Array.from(text);
  return parts.length <= max ? text : parts.slice(0, Math.max(1, max - 1)).join("") + "…";
}
