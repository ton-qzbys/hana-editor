// The drag-select colour of the terminal. The panel token `--t-sel` is a dark red that nearly equals the dark background, so
// what was selected could not be seen. The colour is worked out from the background, the text and a tint (the blue of the
// panel): the first mix that is at least 3.2:1 against the background while the text on it stays at 4:1 or more.
const hex = (c: string): [number, number, number] | null => {
  const m = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(c.trim());
  if (!m) return null;
  const h = m[1].length === 3 ? m[1].split("").map((x) => x + x).join("") : m[1];
  return [0, 2, 4].map((i) => Number.parseInt(h.slice(i, i + 2), 16)) as [number, number, number];
};
const lum = ([r, g, b]: [number, number, number]) => {
  const f = (v: number) => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};
export const contrast = (a: [number, number, number], b: [number, number, number]) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};
const mix = (a: [number, number, number], b: [number, number, number], k: number): [number, number, number] => a.map((v, i) => Math.round(v + (b[i] - v) * k)) as [number, number, number];
const toHex = (c: [number, number, number]) => `#${c.map((v) => v.toString(16).padStart(2, "0")).join("")}`;

/** `bg`, `fg` and `tint` are `#rrggbb` token values. The opaque colour the selection looks like on the background (`#rrggbb`),
 *  and the see-through form of it that the terminal paints over the text: the same look on the background, with the letters
 *  still readable under it. Falls back to the old token when a value is not a hex colour. */
export function selectionLook(bg: string, fg: string, tint: string, fallback: string): { opaque: string; over: string } {
  const [b, f, t] = [hex(bg), hex(fg), hex(tint)];
  if (b && f && t) {
    for (const to of [t, f]) {
      for (let k = 0.15; k <= 0.9; k += 0.01) {
        const c = mix(b, to, k);
        if (contrast(c, b) >= 3.2 && contrast(f, c) >= 4) return { opaque: toHex(c), over: `rgba(${to.join(",")},${k.toFixed(2)})` };
      }
    }
  }
  return { opaque: fallback, over: fallback };
}
