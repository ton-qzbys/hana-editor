<script lang="ts">
  import Tabs from "../hana-ui/molecules/Tabs.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app, type BottomTab } from "../lib/state.svelte";
  import { t } from "../lib/i18n";
  import TerminalPanel from "../hana-ui/organisms/TerminalPanel.svelte";
  import { terminal, terminalWords } from "../lib/terminal.svelte";

  /** The panel under the editor: Problems (L3), Run (L4), Tests (L4), Terminal (L5). Each lane replaces its body. */
  const tabs = $derived([
    { id: "problems", label: t("bottom.problems") },
    { id: "run", label: t("bottom.run") },
    { id: "tests", label: t("bottom.tests") },
    { id: "terminal", label: t("bottom.terminal") },
  ]);
  const defaultId = $derived(terminal.profiles.find((p) => p.available)?.id ?? "");
  // the first time the Terminal tab is shown a shell opens in the project folder; later visits keep what is running
  $effect(() => {
    if (app.bottom === "terminal" && terminal.tabs.length === 0) void terminal.add(null);
  });
</script>

<section class="panel" aria-label={t("bottom.label")} data-testid="bottom-panel">
  <div class="head">
    <Tabs {tabs} value={app.bottom ?? "problems"} label={t("bottom.label")} onpick={(id) => (app.bottom = id as BottomTab)} />
    <Button variant="ghost" size="sm" icon="x" label={t("bottom.close")} onclick={() => (app.bottom = null)} />
  </div>
  {#if app.bottom === "terminal"}
    <div class="term" data-testid="bottom-terminal">
      <TerminalPanel {terminal} projectId={null} tx={terminalWords} {defaultId} onsettings={() => { app.page = "settings"; }} embedded />
    </div>
  {:else}
    <div class="body">
      {#if app.bottom === "problems"}<p class="note">{t("bottom.problemsEmpty")}</p>{:else}<p class="note">{t("bottom.notBuilt")}</p>{/if}
    </div>
  {/if}
</section>

<style>
  .panel { flex: none; display: flex; flex-direction: column; height: var(--h-bottom-panel); min-height: var(--h-bottom-panel-min); border-top: var(--border-w) solid var(--c-border); background: var(--c-surface); }
  .head { display: flex; align-items: center; justify-content: space-between; padding-right: var(--space-2); }
  .head :global(.tabs) { padding: 0 var(--space-4); border-bottom: 0; }
  .body { flex: 1; min-height: 0; overflow: auto; padding: var(--space-3) var(--space-4); }
  .term { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .note { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
</style>
