<script lang="ts">
  import { tip } from "../lib/tooltip";
  import type { Snippet } from "svelte";
  import { ariaCombo, withCombo } from "../lib/keys";
  import { tx } from "../lib/uiText";
  /** `keys`: the shortcut that goes to the same place (combos, "Mod+0"), named in the tooltip with `keysLabel` and in aria-keyshortcuts.
   *  `href` makes it a link (an app with routes, Harness); without it it is a button (an app that switches pages in state, Lens).
   *  `guide`: the `data-guide` anchor of the app map (Spotlight). */
  interface Props { href?: string; active?: boolean; children: Snippet; lead?: Snippet; trail?: Snippet; testid?: string; guide?: string; onclick?: (e: MouseEvent) => void; keys?: string | string[]; keysLabel?: string }
  let { href, active = false, children, lead, trail, testid, guide, onclick, keys, keysLabel }: Props = $props();
  const hint = $derived(keys && keysLabel ? withCombo(keysLabel, keys, tx("ui.keys.or")) : undefined);
</script>

{#snippet inside()}
  {#if lead}{@render lead()}{/if}
  <span class="label">{@render children()}</span>
  {#if trail}{@render trail()}{/if}
{/snippet}
{#if href !== undefined}
  <a class="nav" class:active {href} aria-current={active ? "page" : undefined} data-testid={testid} data-guide={guide} {onclick} use:tip={hint} aria-keyshortcuts={keys ? ariaCombo(keys) : undefined}>{@render inside()}</a>
{:else}
  <button type="button" class="nav" class:active aria-current={active ? "page" : undefined} data-testid={testid} data-guide={guide} {onclick} use:tip={hint} aria-keyshortcuts={keys ? ariaCombo(keys) : undefined}>{@render inside()}</button>
{/if}

<style>
  .nav {
    display: flex; align-items: center; gap: var(--space-3); min-height: var(--h-control); padding: 0 var(--space-3);
    border-radius: var(--radius-md); color: var(--c-text); text-decoration: none; width: 100%; border: 0; background: transparent; text-align: left; font-size: var(--fs-14); line-height: var(--lh-ui);
    transition: background var(--dur-fast) var(--ease);
  }
  .nav:hover { background: var(--c-surface-sunken); }
  .active { background: var(--c-surface); box-shadow: 0 0 0 var(--border-w) var(--c-border); font-weight: var(--fw-medium); }
  .label { flex: 1; min-width: 0; overflow-wrap: anywhere; font-size: var(--fs-14); }
</style>
