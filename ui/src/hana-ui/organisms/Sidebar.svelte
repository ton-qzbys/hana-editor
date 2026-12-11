<script lang="ts">
  import type { Snippet } from "svelte";
  import { tx } from "../lib/uiText";
  import { tip } from "../lib/tooltip";
  import { dismissWhen } from "../lib/dismiss";
  import { SIDEBAR_STEP, SIDEBAR_STEP_BIG, type Layout } from "../lib/layout.svelte";

  /** The sidebar frame: in the row while open; folded it is fully hidden, slides out over the page on a hover of the fold button
   *  (a click pins it) or floats over the page when the window is too narrow (Esc / outside click close it). Its right edge
   *  changes the width (drag, ← → 16 px, Shift 64, Home or double-click = the usual width). The app fills it. */
  interface Props { layout: Layout; children: Snippet; /** Pinned to the bottom (version, settings link). */ footer?: Snippet; label?: string }
  let { layout, children, footer, label }: Props = $props();
  let sideW = $state(0);
  $effect(() => layout.setSideWidth(sideW));

  function drag(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const grip = e.currentTarget as HTMLElement;
    const start = layout.sideWidth;
    const x0 = e.clientX;
    grip.setPointerCapture?.(e.pointerId);
    const move = (m: PointerEvent) => layout.setUserWidth(start + m.clientX - x0, false);
    const up = () => { grip.removeEventListener("pointermove", move); grip.removeEventListener("pointerup", up); grip.removeEventListener("pointercancel", up); layout.setUserWidth(layout.userW); };
    grip.addEventListener("pointermove", move);
    grip.addEventListener("pointerup", up);
    grip.addEventListener("pointercancel", up);
  }
  function gripKey(e: KeyboardEvent) {
    const step = e.shiftKey ? SIDEBAR_STEP_BIG : SIDEBAR_STEP;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") { e.preventDefault(); layout.setUserWidth(layout.sideWidth + (e.key === "ArrowRight" ? step : -step)); }
    else if (e.key === "Home" || e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); layout.setUserWidth(null); }
  }
</script>

{#if !layout.collapsed || layout.sidebarFloat}
  {#if layout.sidebarFloat}<div class="scrim" aria-hidden="true" data-testid="sidebar-scrim"></div>{/if}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions (pointer only: keeps the slid-out sidebar open while the pointer is on it) -->
  <aside class="side" class:float={layout.sidebarFloat} style:--w-side="{layout.sideWidth}px" aria-label={label ?? tx("ui.sidebar.label")} data-testid="sidebar" data-float={layout.sidebarFloat ? "" : undefined} bind:clientWidth={sideW}
    use:dismissWhen={{ on: layout.sidebarFloat, onclose: () => layout.closeFloat() }}
    onpointerenter={() => layout.peekStay()} onpointerleave={(e) => { if (e.pointerType !== "touch" && layout.peek && !layout.floatOpen) layout.peekLeave(); }}>
    <div class="body">{@render children()}</div>
    {#if footer}<div class="foot">{@render footer()}</div>{/if}
    {#if !layout.sidebarFloat}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a focusable separator is the ARIA pattern for a resize handle) -->
      <span class="grip" role="separator" aria-orientation="vertical" aria-label={tx("ui.sidebar.width")} aria-valuenow={layout.sideWidth} aria-valuemin={layout.SIDEBAR_MIN} aria-valuemax={layout.sideMax} tabindex="0" use:tip={tx("ui.sidebar.resize")} data-testid="sidebar-resize"
        onpointerdown={drag} onkeydown={gripKey} ondblclick={() => layout.setUserWidth(null)}></span>
    {/if}
  </aside>
{/if}

<style>
  .side { position: relative; width: var(--w-side); flex: none; background: var(--c-sidebar); border-right: var(--border-w) solid var(--c-border); display: flex; flex-direction: column; overflow: hidden; }
  .body { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-4) var(--space-3); }
  .foot { flex: none; padding: var(--space-2) var(--space-3) var(--space-3); border-top: var(--border-w) solid var(--c-border); }
  .grip { position: absolute; top: 0; bottom: 0; right: 0; width: var(--space-2); cursor: col-resize; touch-action: none; z-index: var(--z-sticky); }
  .grip::after { content: ""; position: absolute; top: 0; bottom: 0; right: 0; width: var(--border-w-focus); background: var(--c-focus); opacity: 0; transition: opacity var(--dur-fast) var(--ease); }
  .grip:hover::after, .grip:active::after, .grip:focus-visible::after { opacity: 1; }
  .grip:focus-visible { outline: none; }
  .side.float { position: absolute; top: 0; bottom: 0; left: 0; z-index: var(--z-overlay); box-shadow: var(--shadow-raised); animation: slide-in var(--dur-enter) var(--ease); }
  .scrim { position: absolute; inset: 0; z-index: var(--z-overlay); background: var(--c-scrim); animation: fade-in var(--dur-enter) var(--ease); }
  @keyframes slide-in { from { transform: translateX(-100%); } to { transform: none; } }
  @keyframes fade-in { from { opacity: 0; } to { opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .side.float, .scrim { animation: none; } }
</style>
