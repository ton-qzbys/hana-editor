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

  /** The panel under the editor: Problems (L3), Run (L4), Tests (L4), Terminal (L5). Each lane replaces its body. */
  const tabs = $derived([
    { id: "problems", label: t("bottom.problems") },
    ...(lspActions.usages || app.bottom === "usages" ? [{ id: "usages", label: t("bottom.usages") }] : []),
    { id: "run", label: t("bottom.run") },
    { id: "tests", label: t("bottom.tests") },
    { id: "terminal", label: t("bottom.terminal") },
  ]);
</script>

<section class="panel" aria-label={t("bottom.label")} data-testid="bottom-panel">
  <div class="head">
    <Tabs {tabs} value={app.bottom ?? "problems"} label={t("bottom.label")} onpick={(id) => (app.bottom = id as BottomTab)} />
    <Button variant="ghost" size="sm" icon="x" label={t("bottom.close")} onclick={() => (app.bottom = null)} />
  </div>
  <div class="body">
    {#if app.bottom === "problems"}<ProblemsList />{:else if app.bottom === "usages"}<UsagesList />{:else if app.bottom === "run"}<div class="run"><RunLog /></div>{:else if app.bottom === "tests"}<div class="run"><TestPanel /></div>{:else}<p class="note">{t("bottom.notBuilt")}</p>{/if}
  </div>
</section>

<style>
  .panel { flex: none; display: flex; flex-direction: column; height: var(--h-bottom-panel); min-height: var(--h-bottom-panel-min); border-top: var(--border-w) solid var(--c-border); background: var(--c-surface); }
  .head { display: flex; align-items: center; justify-content: space-between; padding-right: var(--space-2); }
  .head :global(.tabs) { padding: 0 var(--space-4); border-bottom: 0; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: var(--space-3) var(--space-4); }
  .body:has(.run) { padding: 0; overflow: clip; }
  .run { height: 100%; display: flex; min-height: 0; }
  .note { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
</style>
