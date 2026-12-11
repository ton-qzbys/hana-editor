<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { app } from "../lib/state.svelte";
  import { badgeOf } from "../lib/files";
  import { t } from "../lib/i18n";

  /** The open files: a tab per file with a dirty dot and a close button (a list of buttons, not an ARIA tablist: a tab has two buttons).
   *  Ctrl Tab (lane L8's keymaps) and Alt arrows move between them. Lane L1 adds split view, drag to reorder and the tab menu. */
  function onkeydown(e: KeyboardEvent) {
    if (!e.altKey || (e.key !== "ArrowRight" && e.key !== "ArrowLeft")) return;
    const i = app.openFiles.findIndex((f) => f.path === app.active);
    const next = app.openFiles[(i + (e.key === "ArrowRight" ? 1 : -1) + app.openFiles.length) % app.openFiles.length];
    if (next) { e.preventDefault(); app.active = next.path; }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Alt + arrows move between the tabs; the buttons inside are the real controls) -->
<nav class="tabs" aria-label={t("tabs.label")} {onkeydown} data-testid="editor-tabs">
  {#each app.openFiles as f (f.path)}
    {@const on = f.path === app.active}
    <div class="tab" class:on>
      <button type="button" class="pick" aria-current={on ? "true" : undefined} data-testid="tab-{f.name}" onclick={() => (app.active = f.path)}>
        <span class="badge" aria-hidden="true">{badgeOf(f.name)}</span>
        <span class="name">{f.name}</span>
        {#if app.isDirty(f)}<i class="dot" aria-label={t("tab.unsaved")} use:tip={t("tab.unsaved")}></i>{/if}
      </button>
      <button type="button" class="close" aria-label={t("tab.close", { name: f.name })} use:tip={t("tab.close", { name: f.name })} onclick={() => app.closeFile(f.path)}><Icon name="x" size="sm" /></button>
    </div>
  {/each}
</nav>

<style>
  .tabs { flex: none; display: flex; height: var(--h-editor-tab); border-bottom: var(--border-w) solid var(--c-border); overflow-x: auto; scrollbar-width: none; }
  .tab { flex: none; display: flex; align-items: center; max-width: var(--w-tab-max); border-right: var(--border-w) solid var(--c-border); color: var(--c-text-muted); }
  .tab.on { background: var(--c-bg); color: var(--c-text); box-shadow: var(--ring-tab); }
  .pick { display: flex; align-items: center; gap: var(--space-2); min-width: 0; height: 100%; padding: 0 var(--space-1) 0 var(--space-4); border: 0; background: transparent; color: inherit; font: inherit; font-size: var(--fs-14); cursor: pointer; }
  .pick:focus-visible, .close:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .badge { flex: none; font-size: var(--fs-12); font-weight: var(--fw-medium); color: var(--c-text-faint); }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { flex: none; width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--c-text-muted); }
  .close { flex: none; display: grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); margin-right: var(--space-1); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-faint); cursor: pointer; }
  .close:hover { background: var(--c-surface-sunken); color: var(--c-text); }
</style>
