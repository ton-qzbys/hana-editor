/** Our own hover/focus hint (replaces the browser's `title=`). `use:tip={text}` on an element sets `data-tip`; the one `Tooltip` atom
 *  (mounted once in App) listens for pointer and keyboard focus and shows it after a short delay. A disabled button keeps its reason
 *  here too ("Greyed buttons say why"). Not for names: an icon button still needs `aria-label`. */
export function tip(node: HTMLElement, text: string | null | undefined) {
  const set = (v: string | null | undefined) => {
    if (v) { node.setAttribute("data-tip", v); node.setAttribute("aria-description", v); }
    else { node.removeAttribute("data-tip"); node.removeAttribute("aria-description"); }
  };
  set(text);
  return { update: set, destroy: () => set(null) };
}

/** "Hide the sidebar (Ctrl B)" → the words and the key, so the key can be drawn as a chip. */
export function splitKeys(text: string): { words: string; keys: string } {
  const m = text.match(/^(.*\S)\s+\(((?:Ctrl|Alt|Shift|⌘|⌥)[^()]*)\)$/);
  return m ? { words: m[1], keys: m[2] } : { words: text, keys: "" };
}

export interface Placed { left: number; top: number; above: boolean }

/** Below the element, or above when there is no room; kept inside the window; never over the element itself. */
export function place(target: DOMRect, tipW: number, tipH: number, winW: number, winH: number, gap = 6, margin = 8): Placed {
  const below = target.bottom + gap + tipH <= winH - margin;
  const above = !below && target.top - gap - tipH >= margin;
  const top = below || !above ? target.bottom + gap : target.top - gap - tipH;
  const left = Math.max(margin, Math.min(target.left + target.width / 2 - tipW / 2, winW - tipW - margin));
  return { left, top: Math.max(margin, Math.min(top, winH - tipH - margin)), above };
}
