<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import FileTree from "./FileTree.svelte";
  import ServiceList from "./ServiceList.svelte";
  import { app } from "../lib/state.svelte";
  import { ops } from "../lib/fileOps.svelte";
  import { git } from "../lib/git.svelte";
  import { debugLite } from "../lib/debugLite.svelte";
  import { t, type MsgKey } from "../lib/i18n";

  /** What the sidebar shows for the rail's choice: the file tree now; search (L2), git (L5) and run (L4) come with their lanes. */
  const TITLE: Record<string, MsgKey> = { explorer: "side.files", search: "nav.search", git: "nav.git", run: "nav.run", tools: "nav.tools" };
</script>

<div class="side" data-testid="side-view" data-view={app.side}>
  <header class="head"><h2>{app.side === "git" && git.branch ? t("git.title", { branch: git.branch }) : t(TITLE[app.side])}</h2></header>
  {#if app.side === "explorer"}
    {#if app.project}<FileTree />{:else}
      <div class="empty"><p>{t("side.empty")}</p><Button variant="primary" onclick={() => (ops.folderDialog = true)} testid="side-open-folder">{t("side.openFolder")}</Button></div>
    {/if}
  {:else if app.side === "search"}
    {#if app.project}{#await import("./SearchView.svelte") then m}<m.default />{/await}{:else}<p class="note">{t("search.noProject")}</p>{/if}
  {:else if app.side === "git"}
    {#await import("./GitPanel.svelte") then m}<m.default />{/await}
  {:else if app.side === "run"}
    <!-- Debug is loaded when the run view opens: its panel sits above the services while a session is open, below them otherwise -->
    {#snippet dbg()}{#await import("./DebugPanel.svelte") then m}<m.default />{/await}{/snippet}
    {#if debugLite.status !== "off"}{@render dbg()}{/if}
    <div class="svc"><ServiceList /></div>
    {#if debugLite.status === "off"}{@render dbg()}{/if}
  {:else if app.side === "tools"}
    {#await import("./ToolsView.svelte") then m}<m.default />{/await}
  {:else}
    <p class="note">{t("bottom.notBuilt")}</p>
  {/if}
</div>

<style>
  .side { display: flex; flex-direction: column; min-height: 0; min-width: 0; flex: 1; overflow-x: hidden; overflow-y: auto; }
  .head { padding: var(--space-3) var(--space-4) var(--space-2); }
  h2 { margin: 0; font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  .svc { padding: 0 var(--space-3) var(--space-3); }
  .note, .empty p { margin: 0; padding: var(--space-3) var(--space-4); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .empty { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-3); padding-right: var(--space-4); }
</style>
