<script lang="ts">
  import TitleBar from "./hana-ui/organisms/TitleBar.svelte";
  import Sidebar from "./hana-ui/organisms/Sidebar.svelte";
  import StatusBar from "./hana-ui/organisms/StatusBar.svelte";
  import StatusItem from "./hana-ui/molecules/StatusItem.svelte";
  import ZoomChip from "./hana-ui/molecules/ZoomChip.svelte";
  import ContextMenu from "./hana-ui/molecules/ContextMenu.svelte";
  import Tooltip from "./hana-ui/atoms/Tooltip.svelte";
  import { handleZoomKey } from "./hana-ui/lib/pageZoom.svelte";
  import { isSidebarKey } from "./hana-ui/lib/layout.svelte";
  import EditorMark from "./atoms/EditorMark.svelte";
  import ActivityRail from "./organisms/ActivityRail.svelte";
  import JavaCard from "./organisms/JavaCard.svelte";
  import { java, javaLabel } from "./lib/java.svelte";
  import SideView from "./organisms/SideView.svelte";
  import SearchEverywhere from "./organisms/SearchEverywhere.svelte";
  import EditorPage from "./pages/EditorPage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";
  import { app } from "./lib/state.svelte";
  import { startPublishingState } from "./lib/publishState.svelte";
  import { layout } from "./lib/layout";
  import { t } from "./lib/i18n";
  import { matches } from "./hana-ui/lib/keys";

  $effect(() => layout.init());
  $effect(() => startPublishingState());
  /** The Java overview is read again whenever a project opens (lane L4). */
  $effect(() => { if (app.project) void java.refresh(); });

  /** App-wide keys. Ctrl B folds the sidebar (also by the physical key, for a Thai layout), Ctrl J the bottom panel, Ctrl , Settings.
   *  The keymaps (VS Code / IntelliJ / own, lane L8) will replace this list. */
  let lastShift = 0;
  function onkeydown(e: KeyboardEvent) {
    // Shift Shift (two quick presses of Shift alone) = search everywhere
    if (e.key === "Shift") {
      if (!e.repeat) { const now = Date.now(); if (lastShift && now - lastShift < 400) { lastShift = 0; app.palette = "all"; } else lastShift = now; }
    } else lastShift = 0;
    if (handleZoomKey(e)) { e.preventDefault(); return; }
    if (matches(e, "Mod+K")) { e.preventDefault(); app.palette = "all"; return; }
    if (matches(e, "Mod+P")) { e.preventDefault(); app.palette = "files"; return; }
    if (matches(e, "Mod+Shift+P")) { e.preventDefault(); app.palette = "commands"; return; }
    if (matches(e, "Mod+T")) { e.preventDefault(); app.palette = "symbols"; return; }
    if (matches(e, "Mod+Shift+F")) { e.preventDefault(); app.showSearch(false); return; }
    if (matches(e, "Mod+Shift+H")) { e.preventDefault(); app.showSearch(true); return; }
    if (matches(e, "Mod+F")) { e.preventDefault(); app.openFind("find"); return; }
    if (matches(e, "Mod+H")) { e.preventDefault(); app.openFind("replace"); return; }
    if (isSidebarKey(e)) { e.preventDefault(); layout.toggleSidebar(); return; }
    if (matches(e, "Mod+J")) { e.preventDefault(); app.bottom = app.bottom ? null : "problems"; }
    else if (matches(e, "Mod+,")) { e.preventDefault(); app.page = "settings"; }
    else if (matches(e, "Mod+W") && app.active) { e.preventDefault(); app.closeFile(app.active); }
  }
  const project = $derived(app.project);
</script>

<svelte:window {onkeydown} />
<Tooltip />
{#if java.open}<JavaCard />{/if}
<ContextMenu />
{#if app.palette}<SearchEverywhere />{/if}

<div class="frame">
  <TitleBar {layout} appName={t("app.name")} brandHref="" onsearch={() => (app.palette = "all")} searchHint={t("search.hint")} searchTip={t("search.tip")}>
    {#snippet mark()}<EditorMark />{/snippet}
    {#snippet crumb()}<span class="here" data-testid="crumb-project">{project?.name ?? ""}</span>{/snippet}
  </TitleBar>
  <div class="shell">
    <ActivityRail />
    {#if app.page === "editor"}
      <Sidebar {layout} label={t("frame.sidebar")}><SideView /></Sidebar>
    {/if}
    <main data-testid="page" data-page={app.page}>
      <h1 class="sr">{t("app.name")}</h1>
      {#if app.page === "settings"}<SettingsPage />{:else}<EditorPage />{/if}
    </main>
  </div>
  <StatusBar>
    {#snippet left()}
      {#if project?.branch}<StatusItem icon="branch" words={t("status.branch", { name: project.branch })} testid="status-branch" />{/if}
      <StatusItem dot={java.allOk ? "ok" : "warn"} words={java.project ? t("status.javaChip", { java: javaLabel(java.project) }) : t("status.javaNone")} tipText={t("status.javaOpen")} on={java.open} onclick={() => (java.open = !java.open)} testid="status-java" />
    {/snippet}
    {#snippet right()}
      <ZoomChip />
      {#if app.harnessRunning}<StatusItem dot="ok" words={t("status.harness")} tipText={t("status.harnessTip")} testid="status-harness" />{/if}
      {#if app.settings.ai_completion}<StatusItem icon="spark" words={t("status.ai")} testid="status-ai" />{/if}
      {#if app.current}<StatusItem words={t("status.cursor", { line: app.cursor.line, col: app.cursor.col })} testid="status-cursor" />
        <StatusItem words={app.current.content.encoding} testid="status-encoding" />
        <StatusItem words={app.current.content.line_ending} testid="status-eol" />{/if}
      {#if app.mock}<StatusItem icon="info" words={t("status.mock")} tipText={t("app.mock")} testid="status-mock" />{/if}
    {/snippet}
  </StatusBar>
</div>

<style>
  /* the window never scrolls as a whole: the frame is exactly the window, and every box between it and a part that scrolls on its own has min-height 0 */
  :global(html), :global(body) { overflow: clip; }
  .frame { display: flex; flex-direction: column; height: 100%; max-height: 100%; overflow: clip; }
  .shell { flex: 1; min-height: 0; min-width: 0; display: flex; position: relative; overflow: clip; }
  .sr { position: absolute; width: var(--border-w); height: var(--border-w); overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  main { position: relative; flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-bg); }
</style>
