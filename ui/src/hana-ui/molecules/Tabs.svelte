<script lang="ts">
  import { tip } from "../lib/tooltip";
  /** Page tabs. A tab that cannot open says why (taste 13). */
  interface Tab { id: string; label: string; disabledReason?: string }
  interface Props { tabs: Tab[]; value: string; onpick: (id: string) => void; label: string; /** app map prefix: each tab gets `data-guide="<guide>.<id>"` */ guide?: string }
  let { tabs, value, onpick, label, guide }: Props = $props();
  // the tablist pattern: one tab in the Tab order, arrow keys (and Home / End) open the next tab that can open and move the
  // focus with it (blind E11: the page changed but the focus stayed behind)
  function onkeydown(e: KeyboardEvent) {
    if (!["ArrowRight", "ArrowLeft", "Home", "End"].includes(e.key)) return;
    const open = tabs.filter((t) => !t.disabledReason);
    const i = open.findIndex((t) => t.id === value);
    const next = e.key === "Home" ? open[0] : e.key === "End" ? open[open.length - 1] : open[(i + (e.key === "ArrowRight" ? 1 : -1) + open.length) % open.length];
    if (!next) return;
    e.preventDefault();
    onpick(next.id);
    // the page may draw a new tab bar: find the tab again once it has
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`[role="tablist"][aria-label="${label}"] [data-testid="tab-${next.id}"]`)?.focus());
  }
</script>

<div class="tabs" role="tablist" aria-label={label} tabindex="-1" {onkeydown}>
  {#each tabs as t (t.id)}
    <button type="button" role="tab" class="tab" class:on={value === t.id} aria-selected={value === t.id} tabindex={value === t.id ? 0 : -1} disabled={!!t.disabledReason} use:tip={t.disabledReason} data-testid="tab-{t.id}" data-guide={guide ? `${guide}.${t.id}` : undefined} onclick={() => onpick(t.id)}>{t.label}</button>
  {/each}
</div>

<style>
  .tabs { display: flex; gap: var(--space-1); padding: 0 var(--space-8); border-bottom: var(--border-w) solid var(--c-border); }
  .tab { padding: var(--space-3) var(--space-4); border: 0; border-bottom: var(--space-1) solid transparent; background: transparent; color: var(--c-text-muted); font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .tab:hover:not(:disabled) { color: var(--c-text); }
  .on { color: var(--c-text); border-bottom-color: var(--c-accent); }
  .tab:disabled { opacity: 0.5; cursor: not-allowed; }
</style>
