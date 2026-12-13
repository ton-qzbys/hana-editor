<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { onMount } from "svelte";
  import { addMenuSource } from "../hana-ui/lib/contextMenu";
  import { copyText } from "../hana-ui/lib/contextMenu";
  import { app } from "../lib/state.svelte";
  import { badgeOf } from "../lib/files";
  import { t } from "../lib/i18n";

  /** The open files: a tab per file with a dirty dot and a close button (a list of buttons, not an ARIA tablist: a tab has two buttons).
   *  Ctrl Tab (lane L8's keymaps) and Alt arrows move between them. Lane L1 adds split view, drag to reorder and the tab menu. */
  /** Right-click on a tab: Close, Close the others, Close all, Open to the right (the second code area), Copy the path. */
  onMount(() => addMenuSource(({ el }) => {
    const tab = el?.closest<HTMLElement>("[data-tab-path]");
    if (!tab) return null;
    const path = tab.dataset.tabPath!;
    const others = app.openFiles.filter((f) => f.path !== path);
    return [
      { id: "close", label: t("tabmenu.close"), run: () => app.closeFile(path) },
      { id: "close-others", label: t("tabmenu.closeOthers"), run: () => others.forEach((f) => app.closeFile(f.path)), disabledReason: others.length ? null : t("tabmenu.noOthers") },
      { id: "close-all", label: t("tabmenu.closeAll"), run: () => [...app.openFiles].forEach((f) => app.closeFile(f.path)) },
      { id: "split", label: t("tabmenu.split"), separatorBefore: true, run: () => { if (path === app.active) { const other = others[0]; if (other) { app.split = path; app.active = other.path; } } else app.split = path; }, disabledReason: app.openFiles.length > 1 ? null : t("tabmenu.splitWhy") },
      { id: "copy-path", label: t("tabmenu.copyPath"), run: () => void copyText(path) },
      ...(app.openFiles.find((f) => f.path === path)?.view ? [] : [{ id: "history", label: t("git.h.menuFile"), separatorBefore: true, run: () => void import("../lib/gitGraph.svelte").then((m) => m.graph.openHistory(path)) }]),
    ];
  }));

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
    <div class="tab" class:on data-tab-path={f.path}>
      <button type="button" class="pick" aria-current={on ? "true" : undefined} data-testid="tab-{f.name}" onclick={() => (app.active = f.path)}>
        <span class="badge" aria-hidden="true">{#if f.view}<Icon name="branch" size="sm" />{:else}{badgeOf(f.name)}{/if}</span>
        <span class="name">{f.name}</span>
        {#if app.isDirty(f)}<i class="dot" aria-label={t("tab.unsaved")} use:tip={t("tab.unsaved")}></i>{/if}
      </button>
      <button type="button" class="close" aria-label={t("tab.close", { name: f.name })} use:tip={t("tab.close", { name: f.name })} onclick={() => app.closeFile(f.path)}><Icon name="x" size="sm" /></button>
    </div>
  {/each}
</nav>

<style>
  .tabs { flex: none; background: var(--wb-tabbar); display: flex; height: var(--h-editor-tab); border-bottom: var(--border-w) solid var(--c-border); overflow-x: auto; scrollbar-width: none; }
  .tab { flex: none; display: flex; align-items: center; max-width: var(--w-tab-max); border-right: var(--border-w) solid var(--c-border); color: var(--c-text-muted); }
  .tab.on { background: var(--wb-tab-active); color: var(--c-text); box-shadow: var(--ring-tab); }
  .pick { display: flex; align-items: center; gap: var(--space-2); min-width: 0; height: 100%; padding: 0 var(--space-1) 0 var(--space-4); border: 0; background: transparent; color: inherit; font: inherit; font-size: var(--fs-14); cursor: pointer; }
  .pick:focus-visible, .close:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .badge { flex: none; font-size: var(--fs-12); font-weight: var(--fw-medium); color: var(--c-text-faint); }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { flex: none; width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--c-text-muted); }
  .close { flex: none; display: grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); margin-right: var(--space-1); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-faint); cursor: pointer; }
  .close:hover { background: var(--c-surface-sunken); color: var(--c-text); }
</style>
