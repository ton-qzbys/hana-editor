/** One shared helper: every popup closes on outside click and Esc (taste 10). */
export function dismiss(node: HTMLElement, onclose: () => void) {
  const key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); onclose(); } };
  const click = (e: MouseEvent) => { if (!node.contains(e.target as Node)) onclose(); };
  document.addEventListener("keydown", key, true);
  // mousedown (not click): the click that opened the popup happens after its mousedown, so it never closes it
  document.addEventListener("mousedown", click, true);
  return {
    update(fn: () => void) { onclose = fn; },
    destroy() { document.removeEventListener("keydown", key, true); document.removeEventListener("mousedown", click, true); },
  };
}

/** Like `dismiss`, but listens only while `on` is true: a layer that is sometimes open (a full view) does not swallow Esc while it is closed. */
export function dismissWhen(node: HTMLElement, opts: { on: boolean; onclose: () => void }) {
  let cur = opts;
  let stop: (() => void) | undefined;
  const sync = () => {
    stop?.();
    stop = undefined;
    if (!cur.on) return;
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); cur.onclose(); } };
    const click = (e: MouseEvent) => { if (!node.contains(e.target as Node)) cur.onclose(); };
    document.addEventListener("keydown", key, true);
    document.addEventListener("mousedown", click, true);
    stop = () => { document.removeEventListener("keydown", key, true); document.removeEventListener("mousedown", click, true); };
  };
  sync();
  return {
    update(next: { on: boolean; onclose: () => void }) { const was = cur.on; cur = next; if (was !== next.on) sync(); },
    destroy() { stop?.(); },
  };
}
