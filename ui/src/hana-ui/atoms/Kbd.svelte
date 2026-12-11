<script lang="ts">
  import type { Snippet } from "svelte";
  /** A keyboard hint chip: Ctrl K, Enter, Esc. */
  interface Props { children: Snippet }
  let { children }: Props = $props();
</script>

<kbd class="kbd">{@render children()}</kbd>

<style>
  .kbd {
    display: inline-flex; align-items: center; padding: 0 var(--space-1); font-family: var(--font-ui); font-size: var(--fs-12); line-height: var(--lh-ui);
    color: var(--c-text-muted); background: var(--c-bg); border: var(--border-w) solid var(--c-border); border-bottom-width: calc(var(--border-w) * 2); border-radius: var(--radius-sm);
  }
</style>
