<script lang="ts" module>
  /** One colour choice: `value` is a CSS colour (a var() of a token), `label` its name. */
  export interface Swatch { value: string; label: string }
</script>

<script lang="ts">
  import { tip } from "../lib/tooltip";

  /** A row of colour choices. Each has a name (for screen readers and the tooltip); the chosen one is outlined. */
  interface Props { label: string; options: Swatch[]; value: string; onpick: (v: string) => void; testid?: string }
  let { label, options, value, onpick, testid }: Props = $props();
</script>

<div class="row" role="radiogroup" aria-label={label} data-testid={testid}>
  {#each options as o (o.value)}
    <button type="button" class="sw" class:on={value.toLowerCase() === o.value} role="radio" aria-checked={value.toLowerCase() === o.value} aria-label={o.label} use:tip={o.label} style:--sw={o.value} onclick={() => onpick(o.value)}></button>
  {/each}
</div>

<style>
  .row { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  .sw { padding: 0; width: var(--space-8); height: var(--space-8); border-radius: var(--radius-full); border: var(--border-w) solid var(--c-border-strong); background: var(--sw); }
  .sw:hover { transform: scale(1.06); }
  .on { outline: var(--space-1) solid var(--c-accent); outline-offset: var(--space-1); }
</style>
