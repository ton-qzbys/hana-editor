<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { debug } from "../lib/debug.svelte";
  import VarTree from "./VarTree.svelte";
  import type { DebugVariable } from "../lib/contract";

  /** The variables of a scope or of a value, one row each; a value with parts opens (the parts are asked for when it opens). */
  interface Props { items: DebugVariable[]; depth?: number }
  let { items, depth = 0 }: Props = $props();
  let open = $state<Record<number, boolean>>({});
  async function toggle(v: DebugVariable) {
    if (v.reference <= 0) return;
    if (!open[v.reference]) await debug.expand(v);
    open[v.reference] = !open[v.reference];
  }
</script>

<ul class="vars" role={depth ? "group" : "tree"}>
  {#each items as v (v.name + v.reference)}
    <li role="treeitem" aria-selected="false" aria-expanded={v.reference > 0 ? !!open[v.reference] : undefined} data-testid="var-{v.name}">
      <button type="button" class="row" style="padding-inline-start: calc(var(--space-2) + {depth} * var(--space-4))" onclick={() => toggle(v)} disabled={v.reference <= 0}>
        <span class="twist">{#if v.reference > 0}<Icon name={open[v.reference] ? "chevron-down" : "chevron-right"} size="sm" />{/if}</span>
        <span class="name">{v.name}</span>
        <span class="val dw-ellipsis">{v.value}</span>
      </button>
      {#if v.reference > 0 && open[v.reference]}<VarTree items={debug.children[v.reference] ?? []} depth={depth + 1} />{/if}
    </li>
  {/each}
</ul>

<style>
  .vars { margin: 0; padding: 0; list-style: none; }
  .row { width: 100%; display: flex; align-items: baseline; gap: var(--space-2); padding-block: var(--space-1); padding-inline-end: var(--space-2); border: 0; background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-13); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .row:disabled { cursor: default; }
  .row:hover:not(:disabled) { background: var(--c-surface-sunken); }
  .twist { flex: none; width: var(--space-4); display: inline-flex; color: var(--c-text-muted); }
  .name { flex: none; color: var(--c-syn-property, var(--c-text)); font-family: var(--font-mono); }
  .val { flex: 1; min-width: 0; color: var(--c-text-muted); font-family: var(--font-mono); }
</style>
