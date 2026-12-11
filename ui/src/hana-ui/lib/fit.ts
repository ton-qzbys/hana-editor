/** One shared helper for every popover that drops down from its trigger: it never runs past the window.
 *  The popover gets a max-height that ends a small gap above the window's bottom edge and scrolls inside;
 *  while there is more below, `data-more` is set so the shared `.fit-scroll` style draws a fade as the scroll cue. */
const GAP = 16;

export function fitHeight(node: HTMLElement, opts: { cap?: boolean } = {}) {
  let cap = opts.cap ?? true;
  node.classList.add("fit-scroll");
  const cue = () => {
    const more = node.scrollHeight - node.clientHeight - node.scrollTop > 1;
    if (more) node.dataset.more = "";
    else delete node.dataset.more;
  };
  const size = () => {
    if (cap) {
      const top = Math.max(node.getBoundingClientRect().top, GAP);
      node.style.maxHeight = `${Math.max(window.innerHeight - top - GAP, 120)}px`;
    }
    cue();
  };
  size();
  // content can grow after opening (a gateway list arrives, a source line loads)
  const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => cue());
  ro?.observe(node);
  for (const child of Array.from(node.children)) ro?.observe(child);
  const mo = new MutationObserver(() => requestAnimationFrame(cue));
  mo.observe(node, { childList: true, subtree: true });
  node.addEventListener("scroll", cue, { passive: true });
  window.addEventListener("resize", size);
  return {
    update(next: { cap?: boolean } = {}) { cap = next.cap ?? true; size(); },
    destroy() { ro?.disconnect(); mo.disconnect(); node.removeEventListener("scroll", cue); window.removeEventListener("resize", size); },
  };
}
