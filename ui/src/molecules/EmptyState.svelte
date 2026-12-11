<script lang="ts">
  import type { Snippet } from "svelte";
  /** A calm box for "nothing here yet": a title, one line of why, and what to do (the action goes in `children`). */
  interface Props { title: string; body: string; testid?: string; children?: Snippet }
  let { title, body, testid, children }: Props = $props();
</script>

<div class="empty" data-testid={testid}>
  <h2>{title}</h2>
  <p>{body}</p>
  {#if children}<div class="actions">{@render children()}</div>{/if}
</div>

<style>
  .empty { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); padding: var(--space-5); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); }
  h2 { margin: 0; font-size: var(--fs-16); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  p { margin: 0; max-width: var(--w-content); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-3); margin-top: var(--space-2); }
</style>
