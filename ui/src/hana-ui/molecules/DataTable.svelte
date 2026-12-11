<script lang="ts">
  import { tx } from "../lib/uiText";
  import { formatNumber } from "../lib/i18n";
  interface Props { title?: string | null; columns: { label: string; decimals?: number | null }[]; rows: number[][]; id: string }
  let { title = null, columns, rows, id }: Props = $props();
</script>

<div class="wrap" data-testid="table-{id}">
  {#if title}<div class="title">{title}</div>{/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex: a scrolling region must be reachable with the keyboard -->
  <div class="scroll" tabindex="0" role="region" aria-label={title ?? tx("ui.table.label")}>
    <table>
      <thead><tr>{#each columns as c (c.label)}<th scope="col">{c.label}</th>{/each}</tr></thead>
      <tbody>{#each rows as r, i (i)}<tr>{#each r as v, k (k)}<td>{formatNumber(v, columns[k]?.decimals)}</td>{/each}</tr>{/each}</tbody>
    </table>
  </div>
</div>

<style>
  .wrap { border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); overflow: hidden; }
  .title { padding: var(--space-2) var(--space-4); font-size: var(--fs-13); color: var(--c-text-subtle); border-bottom: var(--border-w) solid var(--c-border); }
  .scroll { max-height: calc(var(--space-12) * 5); overflow: auto; }
  table { width: 100%; border-collapse: collapse; font-size: var(--fs-13); line-height: var(--lh-ui); font-variant-numeric: tabular-nums; }
  th, td { padding: var(--space-1) var(--space-4); text-align: right; }
  th { position: sticky; top: 0; background: var(--c-surface-sunken); color: var(--c-text-subtle); font-weight: var(--fw-medium); }
  tr + tr td { border-top: var(--border-w) solid var(--c-border); }
</style>
