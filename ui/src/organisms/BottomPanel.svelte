<script lang="ts">
  import Tabs from "../hana-ui/molecules/Tabs.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app, type BottomTab } from "../lib/state.svelte";
  import RunLog from "./RunLog.svelte";
  import ProblemsList from "./ProblemsList.svelte";
  import UsagesList from "./UsagesList.svelte";
  import { lspActions } from "../lib/lspActions.svelte";
  import TestPanel from "./TestPanel.svelte";
  import { t } from "../lib/i18n";
  import { debugLite } from "../lib/debugLite.svelte";
  import type { Component } from "svelte";
  import { loadTerminal } from "../lib/terminalLazy";

  /** The panel under the editor: Problems (L3), Run (L4), Tests (L4), Terminal (L5). Each lane replaces its body. */
  const tabs = $derived([
    { id: "problems", label: t("bottom.problems") },
    ...(lspActions.usages || app.bottom === "usages" ? [{ id: "usages", label: t("bottom.usages") }] : []),
    ...(lspActions.hierarchyUsed || app.bottom === "hierarchy" ? [{ id: "hierarchy", label: t("bottom.hierarchy") }] : []),
    { id: "run", label: t("bottom.run") },
    ...(app.requestTab || app.bottom === "request" ? [{ id: "request", label: t("bottom.request") }] : []),
    ...(app.bottom === "health" ? [{ id: "health", label: t("bottom.health") }] : []),
    ...(debugLite.status !== "off" || app.bottom === "debug" ? [{ id: "debug", label: debugLite.consoleLabel }] : []),
    { id: "tests", label: t("bottom.tests") },
    { id: "terminal", label: t("bottom.terminal") },
  ]);
  // the first time the Terminal tab is shown xterm and the shell state load, and a shell opens in the project folder; later visits keep what is running
  let term = $state<{ Panel: Component<any>; store: any; words: any } | null>(null);
  $effect(() => {
    if (app.bottom !== "terminal" || term || !app.api) return;
    const api = app.api;
    void Promise.all([loadTerminal(), import("../hana-ui/organisms/TerminalPanel.svelte")]).then(([m, p]) => {
      m.terminal.init(api);
      term = { Panel: p.default as Component<any>, store: m.terminal, words: m.terminalWords };
      if (m.terminal.tabs.length === 0) void m.terminal.add(null);
    });
  });
</script>

<section class="panel" aria-label={t("bottom.label")} data-testid="bottom-panel">
  <div class="head">
    <Tabs {tabs} value={app.bottom ?? "problems"} label={t("bottom.label")} onpick={(id) => (app.bottom = id as BottomTab)} />
    <Button variant="ghost" size="sm" icon="x" label={t("bottom.close")} onclick={() => (app.bottom = null)} />
  </div>
  {#if app.bottom === "terminal"}
    <div class="term" data-testid="bottom-terminal">
      {#if term}<term.Panel terminal={term.store} projectId={null} tx={term.words} defaultId={term.store.profiles.find((p: { available: boolean }) => p.available)?.id ?? ""} onsettings={() => { app.page = "settings"; }} embedded />{/if}
    </div>
  {:else}
  <div class="body">
    {#if app.bottom === "problems"}<ProblemsList />{:else if app.bottom === "usages"}<UsagesList />{:else if app.bottom === "hierarchy"}{#await import("./HierarchyList.svelte") then m}<m.default />{/await}{:else if app.bottom === "run"}<div class="run"><RunLog /></div>{:else if app.bottom === "tests"}<div class="run"><TestPanel /></div>{:else if app.bottom === "debug"}<div class="run">{#await import("./DebugConsole.svelte") then m}<m.default />{/await}</div>{:else if app.bottom === "request"}{#await import("./RequestPanel.svelte") then m}<m.default />{/await}{:else if app.bottom === "health"}{#await import("./HealthPanel.svelte") then m}<m.default />{/await}{:else}<p class="note">{t("bottom.notBuilt")}</p>{/if}
  </div>
  {/if}
</section>

<style>
  .panel { flex: none; display: flex; flex-direction: column; height: var(--h-bottom-panel); min-height: var(--h-bottom-panel-min); border-top: var(--border-w) solid var(--c-border); background: var(--c-surface); }
  .head { display: flex; align-items: center; justify-content: space-between; padding-right: var(--space-2); }
  .head :global(.tabs) { padding: 0 var(--space-4); border-bottom: 0; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: var(--space-3) var(--space-4); }
  .body:has(.run) { padding: 0; overflow: clip; }
  .run { height: 100%; display: flex; min-height: 0; }
  .term { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .note { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
</style>
