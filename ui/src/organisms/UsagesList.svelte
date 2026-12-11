<script lang="ts">
  import { app } from "../lib/state.svelte";
  import { lspActions } from "../lib/lspActions.svelte";
  import { t } from "../lib/i18n";

  /** Find usages (Shift F12 / Alt F7): every place that uses the symbol, by file; a click opens the line. */
  const u = $derived(lspActions.usages);
  const groups = $derived.by(() => {
    const by = new Map<string, NonNullable<typeof u>["items"]>();
    for (const i of u?.items ?? []) by.set(i.path, [...(by.get(i.path) ?? []), i]);
    return [...by.entries()];
  });
</script>

{#if !u}
  <p class="note">{t("usages.hint")}</p>
{:else if u.items.length === 0}
  <p class="note" data-testid="usages-empty">{t("usages.none", { name: u.word })}</p>
{:else}
  <p class="note" data-testid="usages-count">{t("usages.count", { name: u.word, n: u.items.length, f: groups.length })}</p>
  {#each groups as [path, list] (path)}
    <div class="file">{path}</div>
    {#each list as i (i.line + ":" + i.col)}
      <button type="button" class="row" onclick={() => void app.openAt(i.path, i.line, i.col)} data-testid="usage-row"><span class="no">{i.line}</span><span class="text">{i.text}</span></button>
    {/each}
  {/each}
{/if}

<style>
  .note { margin: 0 0 var(--space-2); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .file { overflow-wrap: anywhere; font-size: var(--fs-13); color: var(--c-text-muted); padding: var(--space-2) 0 var(--space-1); }
  .row { display: flex; gap: var(--space-3); width: 100%; text-align: left; background: none; border: 0; border-radius: var(--radius-sm); padding: var(--space-1) var(--space-2); color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); cursor: pointer; }
  .row:hover { background: var(--c-surface-sunken); }
  .no { flex: none; min-width: var(--space-8); color: var(--c-text-faint); text-align: right; }
  .text { flex: 1; min-width: 0; overflow-wrap: anywhere; font-family: var(--font-mono); font-size: var(--fs-13); }
</style>
