<script lang="ts">
  import { place, splitKeys } from "../lib/tooltip";

  /** The one hint chip of the app. Mount once (App.svelte); elements opt in with `use:tip={text}` (lib/tooltip.ts).
   *  Shows after a short pause on hover, at once on keyboard focus; Esc, a click or leaving hides it. */
  const DELAY = 400;
  let text = $state("");
  let at = $state({ left: 0, top: 0 });
  let shown = $state(false);
  let box: HTMLDivElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;
  let target: HTMLElement | null = null;
  const parts = $derived(splitKeys(text));

  const hide = () => { clearTimeout(timer); timer = undefined; shown = false; target = null; };
  function reveal(el: HTMLElement) {
    const v = el.getAttribute("data-tip");
    // a part that says no hints right now (the fold button while its sidebar is slid out: the hint would cover the first row)
    if (!v || el.closest("[data-tip-off]")) return hide();
    target = el;
    text = v;
    shown = true;
    at = { left: -9999, top: 0 };
    // measure after the chip has its text, then place it
    queueMicrotask(() => requestAnimationFrame(() => {
      if (!box || target !== el) return;
      const r = box.getBoundingClientRect();
      at = place(el.getBoundingClientRect(), r.width, r.height, window.innerWidth, window.innerHeight);
    }));
  }
  const find = (n: EventTarget | null) => (n instanceof Element ? n.closest<HTMLElement>("[data-tip]") : null);
  function over(e: PointerEvent) {
    if (e.pointerType === "touch") return;
    const el = find(e.target);
    if (el === target) return;
    hide();
    if (el) timer = setTimeout(() => reveal(el), DELAY);
  }
  function focusin(e: FocusEvent) {
    const el = find(e.target);
    // only keyboard focus (:focus-visible) shows it; a click that focuses a button must not
    if (el && el.matches(":focus-visible")) { hide(); reveal(el); }
  }
  // a changed text while it is shown follows the element
  $effect(() => {
    if (!shown || !target) return;
    const el = target;
    const mo = new MutationObserver(() => { const v = el.getAttribute("data-tip"); if (!v) hide(); else text = v; });
    mo.observe(el, { attributes: true, attributeFilter: ["data-tip"] });
    return () => mo.disconnect();
  });
  function onkey(e: KeyboardEvent) { if (e.key === "Escape" && shown) hide(); }
</script>

<svelte:document onpointerover={over} onpointerdown={hide} onfocusin={focusin} onfocusout={hide} onkeydown={onkey} onscrollcapture={hide} />
<svelte:window onblur={hide} />

{#if shown}
  <div class="tip" role="tooltip" bind:this={box} style:left="{at.left}px" style:top="{at.top}px" data-testid="tooltip">{parts.words}{#if parts.keys}<kbd>{parts.keys}</kbd>{/if}</div>
{/if}

<style>
  .tip {
    position: fixed; z-index: calc(var(--z-overlay) + 10); max-width: calc(var(--w-sidebar) * 1.3); pointer-events: none; padding: var(--space-1) var(--space-2);
    background: var(--c-text); color: var(--c-bg); border-radius: var(--radius-sm); font-size: var(--fs-12); line-height: var(--lh-ui); overflow-wrap: anywhere; white-space: pre-line;
  }
  kbd { font-family: var(--font-ui); opacity: 0.7; margin-left: var(--space-2); white-space: nowrap; }
</style>
