/** Where the Spotlight's ring and caption bubble go (molecules/Spotlight.svelte). Pure, so a vitest covers it. */
export interface Box { x: number; y: number; w: number; h: number }
export interface View { w: number; h: number }
export interface Placement {
  /** The ring around the control, `pad` wider on each side. */
  ring: Box;
  /** The bubble's left edge, kept inside the window with `margin` on both sides. */
  left: number;
  /** Below the control (top = this) or above it (bottom = window height - this). */
  below: boolean;
  top: number;
}

/** `bubbleW`/`bubbleH`: the bubble's size (a guess for the height is enough: it only decides above or below). */
export function placeSpotlight(box: Box, view: View, bubbleW: number, bubbleH: number, pad = 6, gap = 14, margin = 16): Placement {
  const ring = { x: box.x - pad, y: box.y - pad, w: box.w + pad * 2, h: box.h + pad * 2 };
  const roomBelow = view.h - (box.y + box.h + pad + gap);
  const roomAbove = box.y - pad - gap;
  const below = roomBelow >= bubbleH || roomBelow >= roomAbove;
  const left = Math.max(margin, Math.min(box.x, view.w - bubbleW - margin));
  const top = below ? box.y + box.h + pad + gap : box.y - pad - gap;
  return { ring, left, below, top };
}

/** Finds a control by its stable id: the app map anchor (`data-guide`) first, then `data-testid`. Only plain ids
 *  (letters, digits, `-`, `_`, `.`, `:`) are looked up, never a CSS selector, so a caller can't reach into the page
 *  (the allowed letters need no escaping inside the quotes). */
export function findTarget(id: string, root: ParentNode = document): Element | null {
  if (!/^[A-Za-z0-9_.:-]+$/.test(id)) return null;
  return root.querySelector(`[data-guide="${id}"]`) ?? root.querySelector(`[data-testid="${id}"]`);
}
