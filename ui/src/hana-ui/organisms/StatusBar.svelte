<script lang="ts">
  import type { Snippet } from "svelte";
  import { tx } from "../lib/uiText";
  /** The status bar along the bottom of the window, like an editor's: one quiet line, small text. `left` and `right` hold
   *  `StatusItem`s and `StatusSep`s. Under 45rem the items keep their icon and number and drop their words. */
  interface Props { left?: Snippet; right?: Snippet; label?: string }
  let { left, right, label }: Props = $props();
</script>

<footer class="bar" aria-label={label ?? tx("ui.statusbar.label")} data-testid="statusbar">
  {#if left}{@render left()}{/if}
  <span class="gap"></span>
  {#if right}{@render right()}{/if}
</footer>

<style>
  .bar { flex: none; container: statusbar / inline-size; display: flex; align-items: stretch; gap: var(--space-1); height: var(--h-statusbar); padding: 0 var(--space-2); background: var(--c-titlebar); border-top: var(--border-w) solid var(--c-border); color: var(--c-text-muted); font-size: var(--fs-12); line-height: var(--lh-ui); white-space: nowrap; overflow: hidden; }
  .gap { flex: 1; }
</style>
