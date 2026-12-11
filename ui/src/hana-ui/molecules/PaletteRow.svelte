<script lang="ts">
  import type { Snippet } from "svelte";
  import { keepInView } from "../lib/keepInView";
  import { tip } from "../lib/tooltip";
  /** One result in the Ctrl K palette. The search box keeps the focus (aria-activedescendant names this row by `id`).
   *  A greyed row stays in the list and says why on hover (taste 13); names are never cut (taste 6): a long one wraps. */
  interface Props { id?: string; active: boolean; lead: Snippet; children: Snippet; hint?: string; disabledReason?: string; onpick: () => void; onhover: () => void }
  let { id, active, lead, children, hint, disabledReason, onpick, onhover }: Props = $props();
</script>

<button type="button" {id} class="row" class:active class:off={!!disabledReason} role="option" aria-selected={active} aria-disabled={disabledReason ? "true" : undefined} tabindex="-1" data-testid="palette-row" use:keepInView={active} use:tip={disabledReason} onclick={onpick} onmousemove={onhover}>
  {@render lead()}
  <span class="label">{@render children()}</span>
  {#if hint}<span class="hint">{hint}</span>{/if}
</button>

<style>
  .row { display: flex; align-items: center; gap: var(--space-3); width: 100%; padding: var(--space-2) var(--space-4); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text); text-align: left; font-size: var(--fs-14); line-height: var(--lh-ui); }
  .active { background: var(--c-accent-soft); }
  .off { color: var(--c-text-faint); cursor: not-allowed; }
  /* names are never cut (taste 6, from Hana Lens): a long pod or branch name wraps */
  .label { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .hint { flex: none; font-size: var(--fs-13); color: var(--c-text-muted); }
</style>
