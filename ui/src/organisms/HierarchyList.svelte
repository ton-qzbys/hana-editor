<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { hierarchy, type HNode } from "../lib/nav/hierarchy.svelte";
  import { t } from "../lib/i18n";

  /** Call hierarchy and type hierarchy of the name the key was pressed on. */
  const dirs = $derived(hierarchy.kind === "calls"
    ? ([["incoming", t("hier.incoming")], ["outgoing", t("hier.outgoing")]] as const)
    : ([["supertypes", t("hier.supertypes")], ["subtypes", t("hier.subtypes")]] as const));
</script>

{#snippet row(n: HNode, depth: number)}
  <div class="row" style="padding-inline-start: calc(var(--space-4) * {depth})" data-testid="hier-row">
    <button type="button" class="chev" aria-label={n.open ? t("hier.collapse") : t("hier.expand")} aria-expanded={n.open} onclick={() => void hierarchy.toggle(n)}><Icon name={n.open ? "chevron-down" : "chevron-right"} size="sm" /></button>
    <button type="button" class="name" onclick={() => void app.openAt(n.item.path, n.item.line + 1, n.item.col + 1)}>
      <span>{n.item.name}</span>{#if n.item.detail}<span class="detail">{n.item.detail}</span>{/if}<span class="file">{n.item.path.split("/").pop()}:{n.item.line + 1}</span>
    </button>
  </div>
  {#if n.open}
    {#if n.loading}<div class="note" style="padding-inline-start: calc(var(--space-4) * {depth + 1})">…</div>{/if}
    {#if n.error}<div class="note" style="padding-inline-start: calc(var(--space-4) * {depth + 1})">{n.error}</div>{/if}
    {#if n.children && !n.children.length}<div class="note" style="padding-inline-start: calc(var(--space-4) * {depth + 1})">{t("hier.none")}</div>{/if}
    {#each n.children ?? [] as c (c.item.path + ":" + c.item.line + ":" + c.item.name)}{@render row(c, depth + 1)}{/each}
  {/if}
{/snippet}

{#if hierarchy.message}
  <p class="note">{hierarchy.message}</p>
{:else if !hierarchy.root}
  <p class="note">{t("hier.hint")}</p>
{:else}
  <div class="pick" role="group" aria-label={t("hier.label")}>
    {#each dirs as [id, label] (id)}<button type="button" class:on={hierarchy.direction === id} aria-pressed={hierarchy.direction === id} data-testid="hier-{id}" onclick={() => void hierarchy.setDirection(id)}>{label}</button>{/each}
  </div>
  {@render row(hierarchy.root, 0)}
{/if}

<style>
  .note { margin: 0; padding: var(--space-1) 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .pick { display: flex; gap: var(--space-1); margin-bottom: var(--space-2); }
  .pick button { font: inherit; font-size: var(--fs-13); border: var(--border-w) solid var(--c-border); background: transparent; color: var(--c-text); border-radius: var(--radius-full); padding: var(--space-1) var(--space-3); cursor: pointer; }
  .pick button.on { background: var(--c-accent-soft); border-color: var(--c-accent); }
  .row { display: flex; align-items: center; gap: var(--space-1); }
  .chev { flex: none; display: grid; place-items: center; border: 0; background: transparent; color: var(--c-text-muted); padding: var(--space-1); border-radius: var(--radius-sm); cursor: pointer; }
  .name { flex: 1; min-width: 0; display: flex; gap: var(--space-3); align-items: baseline; text-align: left; font: inherit; font-size: var(--fs-14); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); padding: var(--space-1) var(--space-2); cursor: pointer; }
  .name:hover, .chev:hover { background: var(--c-surface-sunken); }
  .detail { color: var(--c-text-muted); font-size: var(--fs-13); }
  .file { margin-inline-start: auto; color: var(--c-text-faint); font-size: var(--fs-12); white-space: nowrap; }
</style>
