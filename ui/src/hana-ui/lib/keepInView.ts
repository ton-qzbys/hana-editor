/** One shared helper for every pick list (slash, mention, Ctrl K, model, thread menu): the active row always stays inside the scroll box (issue #244).
 *  Use `use:keepInView={i === active}` on each row. */
let byPointer = false;
if (typeof document !== "undefined") {
  document.addEventListener("keydown", () => (byPointer = false), true);
  document.addEventListener("mousemove", () => (byPointer = true), true);
}

const reveal = (node: HTMLElement) => node.scrollIntoView?.({ block: "nearest", inline: "nearest" });

export function keepInView(node: HTMLElement, active: boolean) {
  // when the list opens the active row is shown whatever moved it; while the pointer is moving, hovering a row must not scroll under the pointer
  if (active) reveal(node);
  return {
    update(now: boolean) { if (now && !byPointer) reveal(node); },
  };
}

/** For a menu whose rows take the real focus (arrow keys move focus): the focused row is revealed. */
export function revealOnFocus(node: HTMLElement) {
  const on = () => reveal(node);
  node.addEventListener("focus", on);
  return { destroy: () => node.removeEventListener("focus", on) };
}
