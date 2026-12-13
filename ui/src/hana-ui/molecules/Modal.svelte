<script lang="ts">
  import { onMount, tick, type Snippet } from "svelte";
  import { dismiss } from "../lib/dismiss";

  /** A small dialog: title, body, buttons at the end. Esc and a click outside close it, Tab stays inside, and focus goes back
   *  to the button that opened it. Used by the plugin dialogs; the same frame the tool review card has. */
  interface Props {
    title: string;
    onclose: () => void;
    returnFocus?: HTMLElement | null;
    children: Snippet;
    actions: Snippet;
    testid?: string;
    /** Set while a call is running: Esc and outside click do not close it half way. */
    busy?: boolean;
    /** A wider card for a two-column dialog (the report dialog). */
    wide?: boolean;
  }
  let { title, onclose, returnFocus = null, children, actions, testid = "modal", busy = false, wide = false }: Props = $props();
  const uid = $props.id();
  let box = $state<HTMLDivElement | null>(null);

  onMount(() => {
    void tick().then(() => (box?.querySelector<HTMLElement>("input, textarea, select") ?? box?.querySelector<HTMLElement>("button:not([disabled]):not([data-cancel])"))?.focus());
    return () => returnFocus?.focus();
  });

  function trap(e: KeyboardEvent) {
    if (e.key !== "Tab" || !box) return;
    const els = [...box.querySelectorAll<HTMLElement>("button:not([disabled]), input, select, textarea, [tabindex='0']")].filter((el) => el.tabIndex >= 0);
    if (!els.length) return;
    const first = els[0], last = els[els.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  }
</script>

<div class="scrim" data-testid="{testid}-scrim">
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="card" class:wide role="dialog" tabindex="-1" aria-modal="true" aria-labelledby="{uid}-title" bind:this={box} use:dismiss={() => { if (!busy) onclose(); }} onkeydown={trap} data-testid={testid}>
    <h2 id="{uid}-title">{title}</h2>
    {@render children()}
    <div class="actions">{@render actions()}</div>
  </div>
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: var(--z-overlay); display: grid; place-items: center; padding: var(--space-4); background: var(--c-scrim); }
  .card { width: min(100%, calc(var(--w-content) * 3 / 4)); max-height: calc(calc(var(--vh) * 100) - var(--space-8)); overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-3); padding: var(--space-6) var(--space-8); background: var(--c-surface); border-radius: var(--radius-xl); box-shadow: var(--shadow-raised); }
  @media (max-width: 40rem) { .card { padding: var(--space-4); } }
  .card.wide { width: min(100%, calc(var(--w-content) * 1.4)); }
  .card:focus { outline: none; }
  h2 { margin: 0; font-size: var(--fs-20); font-weight: var(--fw-semibold); line-height: var(--lh-prose); }
  .actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: var(--space-2); margin-top: var(--space-2); }
</style>
