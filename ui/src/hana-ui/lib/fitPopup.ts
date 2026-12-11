/** Keeps a popup that hangs under its button inside the window (UX review 2026-12-03, L1).
 *  The popup is placed under the button when it fits; when the room below is short and there is more room above, it opens
 *  upwards. Either way it is never taller than the room it got, and scrolls inside. It also never runs past the window's
 *  left or right edge. Use on an absolutely placed popup whose offset parent is the button's wrapper:
 *  `<div class="menu" use:fitPopup>`. The `Dropdown` atom does the same for its own list. */

/** Room kept free between the popup and the window edge. */
export const EDGE = 8;

export interface Room { below: number; above: number }
export interface Placement { up: boolean; maxHeight: number }

/** Pure part, unit-tested: where the popup goes and how tall it may be. */
export function place(need: number, room: Room): Placement {
  const below = Math.max(0, room.below);
  const above = Math.max(0, room.above);
  if (need <= below || below >= above) return { up: false, maxHeight: below };
  return { up: true, maxHeight: above };
}

/** How far a popup must move sideways to stay inside [EDGE, width - EDGE]; 0 when it already fits. */
export function nudge(left: number, right: number, width: number): number {
  if (right > width - EDGE) return Math.max(EDGE - left, width - EDGE - right);
  if (left < EDGE) return EDGE - left;
  return 0;
}

export function fitPopup(node: HTMLElement) {
  const anchor = node.offsetParent as HTMLElement | null;
  let frame = 0;
  const fit = () => {
    cancelAnimationFrame(frame);
    if (!anchor) return;
    node.style.maxHeight = "";
    node.style.top = "";
    node.style.bottom = "";
    node.style.translate = "";
    const gap = parseFloat(getComputedStyle(node).marginTop) || 0;
    const a = anchor.getBoundingClientRect();
    const need = node.scrollHeight + 2; // + its border
    const { up, maxHeight } = place(need, { below: window.innerHeight - a.bottom - gap - EDGE, above: a.top - gap - EDGE });
    node.style.maxHeight = `${Math.floor(maxHeight)}px`;
    node.style.overflowY = "auto";
    if (up) {
      node.style.top = "auto";
      node.style.bottom = "100%";
      node.style.marginBottom = `${gap}px`;
    }
    const r = node.getBoundingClientRect();
    const dx = nudge(r.left, r.right, window.innerWidth);
    if (dx) node.style.translate = `${dx}px 0`;
    node.dataset.place = up ? "up" : "down";
  };
  const later = () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(fit); };
  fit();
  window.addEventListener("resize", later);
  // content that grows after opening (an error line) may need a new fit
  const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(later);
  ro?.observe(node);
  return {
    destroy() { cancelAnimationFrame(frame); window.removeEventListener("resize", later); ro?.disconnect(); },
  };
}
