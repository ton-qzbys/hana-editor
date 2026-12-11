<script lang="ts" module>
  export interface SpotlightStep {
    /** A stable control id: the app map anchor (`data-guide`) or a `data-testid`. Never a CSS selector. */
    target: string;
    caption: string;
  }
</script>

<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import Icon from "../atoms/Icon.svelte";
  import Button from "../atoms/Button.svelte";
  import Kbd from "../atoms/Kbd.svelte";
  import { findTarget, placeSpotlight, type Box } from "../lib/spotlight";

  /** "Point and show": an AI (or a how-to) dims the app, rings one control, puts a caption bubble beside it and walks
   *  through the steps with Back / Next. A bar on top says who is showing what and that Esc stops it. Esc, or a click
   *  anywhere outside the bubble, ends it. It only points: nothing under the scrim can be pressed while it is open.
   *  hana-ui owns no app words: every text comes in as a prop. Under prefers-reduced-motion the ring jumps, never slides. */
  interface Props {
    steps: SpotlightStep[];
    /** The step shown now (0-based). */
    at: number;
    /** "Claude is showing you" */
    lead: string;
    /** What is being shown, "Add a SQL Server connection". */
    title: string;
    /** Words after the Esc key in the bar, "to stop". */
    escLabel: string;
    /** Accessible name of the click-anywhere layer, "Stop showing". */
    endLabel: string;
    stepLabel: (n: number, total: number) => string;
    backLabel: string;
    nextLabel: string;
    /** On the last step the Next button says this, "Got it". */
    doneLabel: string;
    onnext: () => void;
    onback: () => void;
    onend: () => void;
    /** Shown in the middle over a full scrim instead of the ring (an "ask first" card); keys other than Esc are left to it. */
    ask?: Snippet;
    /** Finds a step's control; the default looks up `data-guide`, then `data-testid`. */
    find?: (target: string) => Element | null;
    testid?: string;
  }
  let { steps, at, lead, title, escLabel, endLabel, stepLabel, backLabel, nextLabel, doneLabel, onnext, onback, onend, ask, find = (t) => findTarget(t), testid = "spotlight" }: Props = $props();

  const step = $derived(steps[at] ?? null);
  const last = $derived(at + 1 >= steps.length);
  let box = $state<Box | null>(null);
  /** The step's control is not on the page (yet): the bubble sits under the bar so the walk can go on. */
  let lost = $state(false);
  let bubble = $state<HTMLDivElement | null>(null);
  let vw = $state(typeof window === "undefined" ? 0 : window.innerWidth);
  let vh = $state(typeof window === "undefined" ? 0 : window.innerHeight);

  const spot = $derived(box ? placeSpotlight(box, { w: vw, h: vh }, bubble?.offsetWidth ?? 340, bubble?.offsetHeight ?? 140) : null);

  let seq = 0;
  async function place() {
    const mine = ++seq;
    if (!step || ask) { box = null; lost = false; return; }
    await tick();
    let el = find(step.target);
    // a page that was just opened may draw its controls a moment later
    for (let i = 0; !el && i < 10; i++) {
      await new Promise((r) => setTimeout(r, 50));
      if (mine !== seq) return;
      el = find(step.target);
    }
    if (mine !== seq) return;
    if (!el) { box = null; lost = true; return; }
    el.scrollIntoView({ block: "nearest", inline: "nearest" });
    await new Promise((r) => requestAnimationFrame(() => r(null)));
    if (mine !== seq) return;
    const r = el.getBoundingClientRect();
    box = { x: r.left, y: r.top, w: r.width, h: r.height };
    lost = false;
  }
  $effect(() => { void step; void ask; void place(); });
  $effect(() => { void at; if ((box || lost) && bubble) bubble.querySelector<HTMLElement>(`[data-testid="${testid}-next"]`)?.focus({ preventScroll: true }); });

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); onend(); return; }
    if (ask) return;
    if (e.key === "ArrowRight") { e.preventDefault(); onnext(); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); onback(); }
    else if (e.key === "Tab") {
      // the keyboard stays in the bubble: the page under the scrim is only being pointed at
      const els = [...(bubble?.querySelectorAll<HTMLElement>("button:not([disabled])") ?? [])];
      if (!els.length) return;
      e.preventDefault();
      const i = els.indexOf(document.activeElement as HTMLElement);
      els[(i + (e.shiftKey ? els.length - 1 : 1)) % els.length].focus();
    }
  }
  function onresize() { vw = window.innerWidth; vh = window.innerHeight; void place(); }
</script>

<svelte:window onkeydowncapture={onkey} {onresize} />

<div class="bar" role="status" data-testid="{testid}-bar">
  <Icon name="flower" size="sm" />
  <span class="who">{lead}</span>
  <span class="what">{title}</span>
  <span class="esc"><Kbd>Esc</Kbd>{escLabel}</span>
</div>
{#if ask}
  <div class="scrim" aria-hidden="true"></div>
  <div class="ask">{@render ask()}</div>
{:else}
  <button type="button" class="catch" class:dim={!box} aria-label={endLabel} onclick={onend} data-testid="{testid}-catch"></button>
  {#if spot}
    <div class="ring" style:left="{spot.ring.x}px" style:top="{spot.ring.y}px" style:width="{spot.ring.w}px" style:height="{spot.ring.h}px" aria-hidden="true" data-testid="{testid}-ring"></div>
  {/if}
  {#if step && (spot || lost)}
    <div
      class="bubble"
      class:lost={!spot}
      bind:this={bubble}
      style:left={spot ? `${spot.left}px` : undefined}
      style:top={spot?.below ? `${spot.top}px` : undefined}
      style:bottom={spot && !spot.below ? `${vh - spot.top}px` : undefined}
      role="dialog"
      aria-label={title}
      aria-live="polite"
      data-testid="{testid}-bubble"
    >
      <p>{step.caption}</p>
      <div class="foot">
        <span class="count" data-testid="{testid}-count">{stepLabel(at + 1, steps.length)}</span>
        {#if at > 0}<Button variant="ghost" size="sm" onclick={onback} testid="{testid}-back">{backLabel}</Button>{/if}
        <Button variant="primary" size="sm" onclick={onnext} testid="{testid}-next">{last ? doneLabel : nextLabel}</Button>
      </div>
    </div>
  {/if}
{/if}

<style>
  .bar { position: fixed; top: var(--space-2); left: 50%; transform: translateX(-50%); z-index: calc(var(--z-lightbox) + 3); display: flex; align-items: center; gap: var(--space-2); max-width: calc(100vw - var(--space-8)); padding: var(--space-1) var(--space-3); border-radius: var(--radius-full); background: var(--c-surface); box-shadow: var(--shadow-raised); font-size: var(--fs-13); line-height: var(--lh-ui); color: var(--c-text); white-space: nowrap; }
  .who { color: var(--c-accent); }
  .what { font-weight: var(--fw-semibold); overflow: hidden; text-overflow: ellipsis; }
  .esc { display: flex; align-items: center; gap: var(--space-1); color: var(--c-text-muted); padding-inline-start: var(--space-2); border-inline-start: var(--border-w) solid var(--c-border); }
  .scrim { position: fixed; inset: 0; z-index: var(--z-lightbox); background: var(--c-scrim); }
  .catch { position: fixed; inset: 0; z-index: var(--z-lightbox); border: 0; padding: 0; background: transparent; cursor: default; }
  .catch.dim { background: var(--c-scrim); }
  .catch:focus { outline: none; }
  /* the cut-out: a huge outline in the scrim colour around a clear box, so only the control stays bright */
  .ring { position: fixed; z-index: calc(var(--z-lightbox) + 1); border-radius: var(--radius-md); box-shadow: var(--ring-inset); outline: 100vmax solid var(--c-scrim); pointer-events: none; transition: left var(--dur-slow) var(--ease), top var(--dur-slow) var(--ease), width var(--dur-slow) var(--ease), height var(--dur-slow) var(--ease); }
  .bubble { position: fixed; z-index: calc(var(--z-lightbox) + 2); width: min(var(--w-menu-wide), calc(100vw - var(--space-8))); padding: var(--space-3) var(--space-4); border-radius: var(--radius-lg); background: var(--c-surface); box-shadow: var(--shadow-raised); }
  .bubble.lost { top: calc(var(--space-12) + var(--space-2)); left: 50%; transform: translateX(-50%); }
  .bubble p { margin: 0; font-size: var(--fs-14); line-height: var(--lh-prose); color: var(--c-text); }
  .foot { display: flex; align-items: center; gap: var(--space-2); margin-top: var(--space-3); }
  .count { flex: 1; font-size: var(--fs-12); color: var(--c-text-muted); line-height: var(--lh-ui); }
  .ask { position: fixed; z-index: calc(var(--z-lightbox) + 2); top: 50%; left: 50%; transform: translate(-50%, -50%); width: min(calc(var(--w-menu-wide) * 1.4), calc(100vw - var(--space-8))); }
  @media (prefers-reduced-motion: reduce) { .ring { transition: none; } }
</style>
