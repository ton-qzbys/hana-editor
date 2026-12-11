<script lang="ts">
  import type { Snippet } from "svelte";
  interface Props { children: Snippet; mono?: boolean }
  let { children, mono = false }: Props = $props();
</script>

<span class="chip" class:mono>{@render children()}</span>

<style>
  /* responsive PR 2: a chip is a frame only, no fill of its own, so it reads the same on a card, the page or a sunken box
     and never becomes a card inside a card when big text grows it */
  .chip {
    display: inline-flex; align-items: center; gap: var(--space-1);
    padding: var(--space-1) var(--space-3); border: var(--border-w) solid var(--c-border);
    border-radius: var(--radius-sm); background: transparent; color: var(--c-text-muted);
    font-size: var(--fs-13); line-height: var(--lh-ui); white-space: nowrap;
  }
  .mono { font-family: var(--font-mono); }
</style>
