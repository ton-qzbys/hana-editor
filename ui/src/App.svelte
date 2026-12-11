<script lang="ts">
  import { untrack } from "svelte";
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
  import SideView from "./organisms/SideView.svelte";
  import EditorPage from "./pages/EditorPage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";
  import { app } from "./lib/state.svelte";
  import { layout } from "./lib/layout";
  import { t, type MsgKey } from "./lib/i18n";
  import { git } from "./lib/git.svelte";
  import { terminal } from "./lib/terminal.svelte";
  import { baseName } from "./lib/files";
  import { matches } from "./hana-ui/lib/keys";

  $effect(() => layout.init());

  /** App-wide keys. Ctrl B folds the sidebar (also by the physical key, for a Thai layout), Ctrl J the bottom panel, Ctrl , Settings.
   *  The keymaps (VS Code / IntelliJ / own, lane L8) will replace this list. */
  function onkeydown(e: KeyboardEvent) {
    if (handleZoomKey(e)) { e.preventDefault(); return; }
    if (isSidebarKey(e)) { e.preventDefault(); layout.toggleSidebar(); return; }
    if (matches(e, "Mod+J")) { e.preventDefault(); app.bottom = app.bottom ? null : "problems"; }
    else if (matches(e, "Ctrl+`")) { e.preventDefault(); app.bottom = app.bottom === "terminal" ? null : "terminal"; }
    else if (matches(e, "Mod+,")) { e.preventDefault(); app.page = "settings"; }
    else if (matches(e, "Mod+W") && app.active) { e.preventDefault(); app.closeFile(app.active); }
  }
  const project = $derived(app.project);
  // git and the terminal start once the app has its project; the git state follows the folder and the cursor (who changed this line)
  $effect(() => { terminal.init(app.api); });
  $effect(() => { if (app.project) void git.refresh(); });
  // a file opened later gets its gutter marks too
  $effect(() => { void app.openFiles.length; void git.status; void untrack(() => git.refreshMarks()); });
  $effect(() => { git.watchCursor(app.current?.path ?? null, app.cursor.line); });
  const branch = $derived(git.branch || project?.branch || "");
  const blame = $derived(git.blame);
</script>

<svelte:window {onkeydown} />
<Tooltip />
<ContextMenu />

<div class="frame">
  <TitleBar {layout} appName={t("app.name")} brandHref="">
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
      {#if branch}<StatusItem icon="branch" words={t("status.branch", { name: branch })} testid="status-branch" />{/if}
      {#if git.status && (git.status.ahead || git.status.behind)}<StatusItem words={`↑${git.status.ahead} ↓${git.status.behind}`} testid="status-sync" />{/if}
      {#if project?.java}<StatusItem dot="ok" words={t("status.java", { version: project.java })} tipText={t("status.javaTip")} testid="status-java" />{/if}
    {/snippet}
    {#snippet right()}
      <ZoomChip />
      {#if app.harnessRunning}<StatusItem dot="ok" words={t("status.harness")} tipText={t("status.harnessTip")} testid="status-harness" />{/if}
      {#if app.settings.ai_completion}<StatusItem icon="spark" words={t("status.ai")} testid="status-ai" />{/if}
      {#if blame}<StatusItem words={blame.summary.startsWith("engine.") ? t(blame.summary as MsgKey) : t("git.blame", { author: blame.author, when: blame.when, summary: blame.summary })} tipText={t("git.blameTip")} testid="status-blame" />{/if}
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
