<script lang="ts">
  import { reportOn, reportFacts, reportSend } from "./lib/reportEditor.svelte";
  import { untrack } from "svelte";
  import { lsp, detailText } from "./lib/lsp.svelte";
  import { lspActions } from "./lib/lspActions.svelte";
  import RenameDialog from "./organisms/RenameDialog.svelte";
  import TitleBar from "./hana-ui/organisms/TitleBar.svelte";
  import Sidebar from "./hana-ui/organisms/Sidebar.svelte";
  import StatusBar from "./hana-ui/organisms/StatusBar.svelte";
  import StatusItem from "./hana-ui/molecules/StatusItem.svelte";
  import ZoomChip from "./hana-ui/molecules/ZoomChip.svelte";
  import ContextMenu from "./hana-ui/molecules/ContextMenu.svelte";
  import Tooltip from "./hana-ui/atoms/Tooltip.svelte";
  import { handleZoomKey } from "./hana-ui/lib/pageZoom.svelte";
    import EditorMark from "./atoms/EditorMark.svelte";
  import ActivityRail from "./organisms/ActivityRail.svelte";
  import JavaCard from "./organisms/JavaCard.svelte";
  import { java, javaLabel } from "./lib/java.svelte";
  import { run } from "./lib/run.svelte";
  import { git } from "./lib/git.svelte";
  import { tests } from "./lib/tests.svelte";
  import { debugLite, debugActive, loadDebug } from "./lib/debugLite.svelte";
  import SideView from "./organisms/SideView.svelte";
  import EntryDialog from "./organisms/EntryDialog.svelte";
  import OpenFolderDialog from "./organisms/OpenFolderDialog.svelte";
  import StatusMenu from "./molecules/StatusMenu.svelte";
  import { ops } from "./lib/fileOps.svelte";
  import { ENCODINGS } from "./lib/files";
  import SearchEverywhere from "./organisms/SearchEverywhere.svelte";
  import EditorPage from "./pages/EditorPage.svelte";
  /** Settings is a page nobody needs for the first paint: it comes in on demand (keeps first-paint script under budget). */
  const loadSettings = () => import("./pages/SettingsPage.svelte");
  /** The first-run page is needed once: it also comes in on demand. */
  const loadOnboarding = () => import("./pages/OnboardingPage.svelte");
  import { keymap } from "./lib/keymap/keymap.svelte";
  import { app } from "./lib/state.svelte";
  import { startPublishingState } from "./lib/publishState.svelte";
  import { harness } from "./lib/harness.svelte";
  import { ai } from "./lib/ai.svelte";
  import { edits } from "./lib/harnessEdits.svelte";
  import { openLinks } from "./lib/openLinks";
  import { layout } from "./lib/layout";
  import { workbenchStyle, isThemedWorkbench, loadThemes, needsThemes } from "./lib/editorThemes";
  import { ellipsize } from "./lib/ellipsize";
  import { t, type MsgKey } from "./lib/i18n";
  import { matches } from "./hana-ui/lib/keys";
  
  $effect(() => layout.init());
  /** A named theme's palettes are a lazy part: they come in when the saved theme needs them (the first paint carries only Hana Dark / Light). */
  $effect(() => { if (needsThemes(app.settings.editor_theme)) void loadThemes(); });
  $effect(() => startPublishingState());
  /** Lane L6: Hana Harness status (every 30 s while visible) and the answers of the AI chat. */
  $effect(() => harness.start());
  /** T9: one quiet look at the download site a few seconds after start (not part of the first paint: the chip and the check load then). */
  let UpdateChip = $state<import("svelte").Component | null>(null);
  $effect(() => {
    const id = setTimeout(() => void import("./organisms/UpdateChip.svelte").then((m) => (UpdateChip = m.default)), 3000);
    return () => clearTimeout(id);
  });
  $effect(() => ai.start());
  $effect(() => edits.start());
  $effect(() => openLinks());
  $effect(() => { void app.project?.path; void app.harnessRunning; void edits.refresh(); });
  $effect(() => { void ops.listen(); });
  /** The Java overview is read again whenever a project opens (lane L4). */
  $effect(() => { if (app.project) void java.refresh(); void run.load(); void tests.init(); void lsp.init(); });

  /** App-wide keys: zoom is hana-ui's; every other key goes through the keymap (VS Code / IntelliJ / own keys, lib/keymap). A feature
   *  registers its handler there with `keymap.on(id, fn)`; these are the ones the frame itself owns. */
  $effect(() => {
    const offs = [
      keymap.on("view.sidebar", () => layout.toggleSidebar()),
      keymap.on("view.bottomPanel", () => { app.bottom = app.bottom ? null : "problems"; }),
      keymap.on("view.terminal", () => { app.bottom = app.bottom === "terminal" ? null : "terminal"; }),
      keymap.on("app.settings", () => { app.page = "settings"; }),
      keymap.on("tab.close", () => { if (app.active) app.closeFile(app.active); }),
      // lane L1: files
      keymap.on("file.save", () => void ops.save()),
      keymap.on("file.saveAll", () => void ops.saveAll()),
      // lane L2: search and replace
      keymap.on("search.everywhere", () => { app.palette = "all"; }),
      keymap.on("file.quickOpen", () => { app.palette = "files"; }),
      keymap.on("go.symbol", () => { app.palette = "symbols"; }),
      keymap.on("palette.commands", () => { app.palette = "commands"; }),
      keymap.on("search.inFiles", () => app.showSearch(false)),
      keymap.on("replace.inFiles", () => app.showSearch(true)),
      // lane L3: language helpers
      lspActions.register(keymap),
      keymap.on("editor.find", () => app.openFind("find")),
      keymap.on("replace.inFile", () => app.openFind("replace")),
      // lane B5: Debug (F5 starts or continues, F10 / F11 / Shift F11 step, F9 sets a Breakpoint on the cursor line)
      keymap.on("debug.start", async () => (await loadDebug()).startOrContinue()),
      keymap.on("debug.continue", async () => { if (debugLite.status === "paused") (await loadDebug()).control("continue"); }),
      keymap.on("debug.stepOver", async () => { if (debugLite.status === "paused") (await loadDebug()).control("next"); }),
      keymap.on("debug.stepInto", async () => { if (debugLite.status === "paused") (await loadDebug()).control("step_in"); }),
      keymap.on("debug.stepOut", async () => { if (debugLite.status === "paused") (await loadDebug()).control("step_out"); }),
      keymap.on("debug.restart", async () => { if (debugActive()) (await loadDebug()).control("restart"); }),
      keymap.on("debug.pause", async () => { if (debugLite.status === "running") (await loadDebug()).control("pause"); }),
      keymap.on("debug.toggleBreakpoint", async () => { if (app.current && !app.current.diff) (await loadDebug()).toggleBreakpoint(app.current.path, app.cursor.line); }),
      keymap.on("run.start", () => { if (run.selected && !run.running(run.selected)) void run.start(run.selected); else app.side = "run"; }),
      keymap.on("run.stop", async () => { if (debugActive()) (await loadDebug()).control("stop"); else if (run.selected) void run.stop(run.selected); }),
      // lane L6: the AI chat (Ctrl L asks about the selection, Ctrl Shift L opens the chat)
      keymap.on("ai.selection", () => ai.askAboutSelection()),
      keymap.on("ai.chat", () => { app.rightOpen = !app.rightOpen; if (app.rightOpen) ai.open(); }),
    ];
    return () => offs.forEach((off) => off());
  });
  function onkeydown(e: KeyboardEvent) {
    if (handleZoomKey(e)) { e.preventDefault(); return; }
    if (app.page === "onboarding") return;
    // the title bar box says Ctrl K (hana-ui's search field): it opens the same box
    if (matches(e, "Mod+K")) { e.preventDefault(); app.palette = "all"; return; }
    keymap.keydown(e);
  }
  const project = $derived(app.project);
  // git and the terminal start once the app has its project; the git state follows the folder and the cursor (who changed this line)
  $effect(() => { if (app.project) void git.refresh(); });
  // a file opened later gets its gutter marks too
  $effect(() => { void app.openFiles.length; void git.status; void untrack(() => git.refreshMarks()); });
  $effect(() => { git.watchCursor(app.current?.path ?? null, app.cursor.line); });
  $effect(() => reportOn.start());
  const branch = $derived(git.branch || project?.branch || "");
  const blame = $derived(git.blame);
</script>

<svelte:window {onkeydown} onkeyup={(e) => keymap.keyup(e)} />
<Tooltip />
{#if java.open}<JavaCard />{/if}
<ContextMenu />
{#if ops.entry}<EntryDialog />{/if}
<RenameDialog />
<OpenFolderDialog />
{#if app.palette}<SearchEverywhere />{/if}
{#if debugLite.editing}{#await import("./organisms/BreakpointEditor.svelte") then m}<m.default />{/await}{/if}
<!-- the dialog and its outbox load after the first paint (the editor keeps its script budget) -->
{#if reportOn.on && reportOn.host}{#await import("./hana-ui/organisms/ReportHost.svelte") then m}<m.default send={reportSend} facts={reportFacts} />{/await}{/if}

<div class="frame" style={workbenchStyle(app.settings.editor_theme)} data-wb-theme={app.settings.editor_theme}>
  <TitleBar {layout} appName={t("app.name")} brandHref="" onsearch={() => (app.palette = "all")} searchHint={t("search.hint")} searchTip={t("search.tip")} onreport={reportOn.on ? () => reportOn.open() : undefined}>
    {#snippet mark()}<EditorMark />{/snippet}
    {#snippet crumb()}<span class="here" data-testid="crumb-project">{project?.name ?? ""}</span>{/snippet}
  </TitleBar>
  <div class="shell" class:wb-themed={isThemedWorkbench(app.settings.editor_theme)}>
    <ActivityRail />
    {#if app.page === "editor"}
      <Sidebar {layout} label={t("frame.sidebar")}><SideView /></Sidebar>
    {/if}
    <main data-testid="page" data-page={app.page}>
      <h1 class="sr">{t("app.name")}</h1>
      {#if app.page === "onboarding"}{#await loadOnboarding() then m}{@const Onboarding = m.default}<Onboarding />{/await}{:else if app.page === "settings"}{#await loadSettings() then m}{@const Settings = m.default}<Settings />{/await}{:else}<EditorPage />{/if}
    </main>
  </div>
  <div class="statuswrap" class:wb-themed={isThemedWorkbench(app.settings.editor_theme)}>
  <StatusBar>
    {#snippet left()}
      {#if branch}<StatusItem icon="branch" words={t("status.branch", { name: branch })} testid="status-branch" />{/if}
      {#if git.status && (git.status.ahead || git.status.behind)}<StatusItem words={`↑${git.status.ahead} ↓${git.status.behind}`} testid="status-sync" />{/if}
      {#if lsp.stateOf("java")?.state === "starting"}<StatusItem dot="warn" words={detailText(lsp.stateOf("java")?.detail) || t("lsp.state.starting")} tipText={t("status.helper")} onclick={() => (app.bottom = "health")} testid="status-helper" />{:else if app.helperReady}<StatusItem dot="ok" words={t("status.helperReady")} tipText={t("status.helper")} onclick={() => (app.bottom = "health")} testid="status-helper" />{/if}
      <StatusItem dot={java.allOk ? "ok" : "warn"} words={java.project ? t("status.javaChip", { java: javaLabel(java.project) }) : t("status.javaNone")} tipText={t("status.javaOpen")} on={java.open} onclick={() => (java.open = !java.open)} testid="status-java" />
    {#if debugLite.status !== "off"}<StatusItem dot={debugLite.status === "paused" ? "warn" : debugActive() ? "ok" : undefined} words={debugLite.headline} onclick={() => (app.side = "run")} testid="status-debug" />{/if}
    {#each run.services.filter((x) => run.running(x.id)) as x (x.id)}<StatusItem dot="ok" words={x.port ? t("status.running", { name: x.name, port: x.port }) : t("status.runningNoPort", { name: x.name })} onclick={() => { run.selected = x.id; app.bottom = "run"; }} testid="status-run-{x.id}" />{/each}
    {/snippet}
    {#snippet right()}
      <ZoomChip />
      {#if harness.status?.key_set}<StatusItem dot={app.harnessRunning ? "ok" : "warn"} words={edits.working ? t("status.harnessEditing", { title: ellipsize(edits.working.title, 24) }) : t("status.harness")} tipText={app.harnessRunning ? t("status.harnessTip") : t("status.harnessDown")} onclick={() => { app.settingsSection = "harness"; app.page = "settings"; }} testid="status-harness" />{/if}
      {#if UpdateChip}<UpdateChip />{/if}
      {#if app.settings.ai_completion}<span class="sb-blame"><StatusItem icon="spark" words={t("status.ai")} testid="status-ai" /></span>{/if}
      {#if blame}<span class="sb-blame"><StatusItem words={blame.summary.startsWith("engine.") ? t(blame.summary as MsgKey) : t("git.blame", { author: blame.author, when: blame.when, summary: ellipsize(blame.summary, 28) })} tipText={t("git.blameTip")} testid="status-blame" /></span>{/if}
      {#if app.current}<StatusItem words={t("status.cursor", { line: app.cursor.line, col: app.cursor.col })} testid="status-cursor" />
        <StatusMenu words={app.current.content.encoding} tipText={t("status.encodingTip")} label={t("status.encodingLabel")} options={ENCODINGS.map((e) => ({ value: e, label: e }))} value={app.current.content.encoding} onpick={(v) => ops.setEncoding(v)} testid="status-encoding" />
        <StatusMenu words={app.current.content.line_ending} tipText={t("status.eolTip")} label={t("status.eolLabel")} options={[{ value: "LF", label: t("status.eolLf") }, { value: "CRLF", label: t("status.eolCrlf") }]} value={app.current.content.line_ending} onpick={(v) => ops.setLineEnding(v)} testid="status-eol" />{/if}
      {#if app.mock}<StatusItem icon="info" words={t("status.mock")} tipText={t("app.mock")} testid="status-mock" />{/if}
    {/snippet}
  </StatusBar>
  </div>
</div>

<style>
  /* the blame line is the first thing to go when the window is narrow: it would push the cursor, encoding and line ending out of the bar */
  .sb-blame { display: contents; }
  @media (max-width: 75rem) { .sb-blame { display: none; } }
  /* the window never scrolls as a whole: the frame is exactly the window, and every box between it and a part that scrolls on its own has min-height 0 */
  :global(html), :global(body) { overflow: clip; }
  .frame { display: flex; flex-direction: column; height: 100%; max-height: 100%; overflow: clip; }
  .shell { flex: 1; min-height: 0; min-width: 0; display: flex; position: relative; overflow: clip; }
  .statuswrap { flex: none; display: flex; flex-direction: column; }
  .sr { position: absolute; width: var(--border-w); height: var(--border-w); overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  main { position: relative; flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-bg); }
</style>
