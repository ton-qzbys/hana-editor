<script lang="ts">
  import type { Snippet } from "svelte";
  /** One line of a settings page: what it is (a name and a help line) on the left, its control on the right. */
  interface Props { title: string; help?: string; children: Snippet; testid?: string }
  let { title, help, children, testid }: Props = $props();
  const uid = $props.id();
</script>

<div class="row" data-testid={testid} role="group" aria-labelledby="{uid}-t">
  <div class="what"><h2 id="{uid}-t">{title}</h2>{#if help}<p>{help}</p>{/if}</div>
  <div class="control">{@render children()}</div>
</div>

<style>
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-6); padding: var(--space-4) 0; border-bottom: var(--border-w) solid var(--c-border); }
  .what { min-width: 0; }
  h2 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  p { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .control { flex: none; display: flex; align-items: center; gap: var(--space-3); }
</style>
