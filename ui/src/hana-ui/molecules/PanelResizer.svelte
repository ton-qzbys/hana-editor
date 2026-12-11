<script lang="ts">
  import { tx } from "../lib/uiText";
  
  /** The divider on the left edge of a panel on the right. Drag it, or use ← → when it has focus; double-click calls `onreset`.
   *  `side`: "left" = the panel is on the right of the handle (dragging left widens it), "right" = the panel is on its left. */
  interface Props { width: number; onresize: (w: number) => void; min?: number; max?: number; onreset?: () => void; side?: "left" | "right"; label?: string; testid?: string }
  let { width, onresize, min = 0, max = 10000, onreset, side = "left", label, testid = "panel-resizer" }: Props = $props();
  const dir = $derived(side === "left" ? 1 : -1);
  const STEP = 16;

  /** Window-level listeners while dragging, so the pointer may leave the thin handle without dropping it. */
  function down(e: PointerEvent) {
    e.preventDefault();
    const x0 = e.clientX;
    const w0 = width;
    const move = (m: PointerEvent) => onresize(w0 + (x0 - m.clientX) * dir);
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); window.removeEventListener("pointercancel", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }
  function key(e: KeyboardEvent) {
    if (e.key === "ArrowLeft") { e.preventDefault(); onresize(width + STEP * dir); }
    else if (e.key === "ArrowRight") { e.preventDefault(); onresize(width - STEP * dir); }
    else if (e.key === "Home" && onreset) { e.preventDefault(); onreset(); }
  }
</script>

<!-- a focusable separator is an interactive widget (WAI-ARIA window splitter) -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="handle" role="separator" aria-orientation="vertical" aria-label={label ?? tx("ui.resizer.label")} tabindex="0"
  aria-valuemin={min} aria-valuemax={max} aria-valuenow={width} data-testid={testid}
  onpointerdown={down} onkeydown={key} ondblclick={() => onreset?.()}
></div>

<style>
  .handle { flex: none; width: var(--w-handle); margin: 0 calc(var(--w-handle) / -2); position: relative; z-index: var(--z-sticky); cursor: col-resize; touch-action: none; }
  .handle::after { content: ""; position: absolute; top: 0; bottom: 0; left: 50%; width: var(--border-w); background: transparent; transition: background var(--dur-fast) var(--ease); }
  .handle:hover::after, .handle:focus-visible::after { background: var(--c-accent); }
  .handle:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w-focus) * -1); }
</style>
