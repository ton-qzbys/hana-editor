<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { lsp } from "../lib/lsp.svelte";
  import { t } from "../lib/i18n";

  /** The Problems tab: what the language helpers found in the files that were asked about, by file, errors first. Click = open there. */
  $effect(() => { lsp.watch(true); return () => lsp.watch(false); });
  const groups = $derived.by(() => {
    const by = new Map<string, typeof lsp.problems>();
    for (const p of lsp.problems) by.set(p.path, [...(by.get(p.path) ?? []), p]);
    const rank = (s: string) => (s === "error" ? 0 : s === "warning" ? 1 : 2);
    return [...by.entries()].map(([path, list]) => ({ path, list: [...list].sort((a, b) => rank(a.severity) - rank(b.severity) || a.line - b.line) })).sort((a, b) => a.path.localeCompare(b.path));
  });
</script>

{#if groups.length === 0}
  <p class="note" data-testid="problems-empty">{t("bottom.problemsEmpty")}</p>
{:else}
  <p class="sum" data-testid="problems-count">{t("problems.count", { errors: lsp.errors, warnings: lsp.warnings })}</p>
  <ul class="files">
    {#each groups as g (g.path)}
      <li>
        <div class="file">{g.path}</div>
        <ul>
          {#each g.list as p (p.line + ":" + p.col + p.message)}
            <li><button type="button" class="row" onclick={() => void app.openAt(p.path, p.line + 1, p.col + 1)} data-testid="problem-row">
              <span class="sev {p.severity}"><Icon name={p.severity === "error" ? "x" : "info"} size="sm" /></span>
              <span class="msg">{p.message}</span>
              <span class="where">{t("problems.where", { line: p.line + 1, col: p.col + 1 })}</span>
              {#if p.source}<span class="src">{p.source}</span>{/if}
            </button></li>
          {/each}
        </ul>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .note, .sum { margin: 0 0 var(--space-2); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
  ul { list-style: none; margin: 0; padding: 0; }
  .file { overflow-wrap: anywhere; font-size: var(--fs-13); color: var(--c-text-muted); padding: var(--space-2) 0 var(--space-1); }
  .row { display: flex; align-items: baseline; gap: var(--space-3); width: 100%; text-align: left; background: none; border: 0; border-radius: var(--radius-sm); padding: var(--space-1) var(--space-2); color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); cursor: pointer; }
  .row:hover { background: var(--c-surface-sunken); }
  .sev { flex: none; display: inline-flex; align-self: center; }
  .sev.error { color: var(--c-danger); }
  .sev.warning { color: var(--c-warning-text); }
  .sev.info { color: var(--c-text-faint); }
  .msg { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .where, .src { flex: none; color: var(--c-text-faint); font-size: var(--fs-12); }
</style>
