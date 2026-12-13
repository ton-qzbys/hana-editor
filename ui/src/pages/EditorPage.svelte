<script lang="ts">
  import EditorTabs from "../organisms/EditorTabs.svelte";
  import BottomPanel from "../organisms/BottomPanel.svelte";
  import RightPanel from "../organisms/RightPanel.svelte";
  import HarnessBanner from "../organisms/HarnessBanner.svelte";
  import NoticeBar from "../organisms/NoticeBar.svelte";
  import { debugActive } from "../lib/debugLite.svelte";
  import { ops } from "../lib/fileOps.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { dirName } from "../lib/files";
  import { t } from "../lib/i18n";
  import Button from "../hana-ui/atoms/Button.svelte";
  import EmptyState from "../molecules/EmptyState.svelte";
  import { baseName } from "../lib/files";
  import { symbols } from "../lib/nav/symbols.svelte";
  import { lsp, hasHelper } from "../lib/lsp.svelte";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import type { DocSymbol } from "../lib/contract";

  // the symbols of the file in front, for the path of names in the breadcrumbs (asked again soon after typing; waits for the helper)
  $effect(() => {
    const f = app.current;
    void lsp.servers;
    if (!f || f.diff || !hasHelper(f.path)) { symbols.clear(); return; }
    symbols.schedule(f.path, f.text);
  });
  const chain = $derived(app.current && symbols.path === app.current.path ? symbols.chainAt(app.cursor.line - 1) : []);
  let menu = $state<{ at: number; items: DocSymbol[] } | null>(null);
  const goTo = (s: DocSymbol) => { menu = null; if (app.current) void app.openAt(app.current.path, s.line + 1, s.col + 1); };

  /** The folders to offer when none is open: the real recent list, then the ones brought from VS Code in the first run. */
  // the tab of the file in the second area was clicked: it comes to the main area and the second area closes
  $effect(() => { if (app.split && app.split === app.active) app.split = null; });

  let recent = $state<{ path: string; name: string; imported: boolean }[]>([]);
  $effect(() => {
    if (app.project) return;
    void app.api.recentProjects().catch(() => []).then((list) => {
      const real = list.map((r) => ({ path: r.path, name: r.name, imported: false }));
      const extra = app.settings.imported_recent.filter((p) => !real.some((r) => r.path === p)).map((p) => ({ path: p, name: baseName(p), imported: true }));
      recent = [...real, ...extra];
    });
  });
</script>

<div class="page" data-testid="editor-page">
  <div class="main">
    {#if app.openFiles.length}<EditorTabs />{/if}
    <HarnessBanner />
    {#if debugActive()}{#await import("../organisms/DebugToolbar.svelte") then m}<m.default />{/await}{/if}
    {#if app.current?.view === "graph"}
      {#await import("../organisms/GitGraph.svelte") then { default: GitGraph }}<GitGraph />{/await}
    {:else if app.current?.view === "conflict"}
      {#await import("../organisms/ConflictView.svelte") then { default: ConflictView }}{#key app.current.path}<ConflictView file={app.current.path.slice("conflict:".length)} />{/key}{/await}
    {:else if app.current?.view === "history"}
      {#await import("../organisms/FileHistory.svelte") then { default: FileHistory }}{#key app.current.path}<FileHistory spec={app.current.path.slice("history:".length)} />{/key}{/await}
    {:else if app.current}
      <nav class="crumb" aria-label={app.current.name} data-testid="breadcrumb-file">
        {#each [...dirName(app.current.diff?.source ?? app.current.path).split("/").filter(Boolean), app.current.name] as part, i (i)}
          {#if i}<Icon name="chevron-right" size="sm" />{/if}<span>{part}</span>
        {/each}
        {#each chain as s, i (s.start_line + ":" + s.name)}
          <Icon name="chevron-right" size="sm" />
          <span class="sym">
            <button type="button" class="symbtn" data-testid="crumb-symbol" onclick={() => (menu = menu?.at === i ? null : { at: i, items: symbols.siblings(s) })}>{s.name}{s.kind === "method" || s.kind === "function" ? "(…)" : ""}</button>
            {#if menu?.at === i}
              <div class="symmenu" role="menu" use:dismiss={() => (menu = null)} data-testid="crumb-menu">
                {#each menu.items as m (m.start_line + ":" + m.name)}<button type="button" role="menuitem" class:on={m === s} onclick={() => goTo(m)}>{m.name}</button>{/each}
              </div>
            {/if}
          </span>
        {/each}
        {#if app.current.content.read_only}<span class="ro">{t("editor.readOnly")}</span>{/if}
      </nav>
      {#await import("../organisms/FindBar.svelte") then { default: FindBar }}<FindBar />{/await}
      <!-- CodeMirror (~340 kB) is its own chunk: it loads when the first file opens, not at first paint -->
      <div class="areas">
        {#await import("../organisms/CodeEditor.svelte") then { default: CodeEditor }}<CodeEditor />{/await}
        {#if app.split}{#await import("../organisms/SplitPane.svelte") then { default: Split }}<Split />{/await}{/if}
      </div>
    {:else if !app.project}
      <div class="welcome" data-testid="no-project">
        <EmptyState title={t("empty.noProject.title")} body={t("empty.noProject.body")}>
          <Button variant="primary" onclick={() => (ops.folderDialog = true)} testid="open-folder">{t("empty.noProject.open")}</Button>
        </EmptyState>
        {#if recent.length}
          <h2>{t("empty.noProject.recent")}</h2>
          <ul>{#each recent as r (r.path)}<li><button type="button" class="recent" data-testid="recent-{r.path}" onclick={() => app.openProject(r.path)}><strong>{r.name}</strong><span>{r.path}</span>{#if r.imported}<em>{t("empty.noProject.fromVscode")}</em>{/if}</button></li>{/each}</ul>
        {/if}
      </div>
    {:else}
      <div class="empty" data-testid="editor-empty"><p>{t("editor.empty")}</p></div>
    {/if}
    <NoticeBar />
    {#if app.bottom}<BottomPanel />{/if}
  </div>
  {#if app.rightOpen}<RightPanel />{/if}
</div>

<style>
  .page { flex: 1; min-width: 0; min-height: 0; display: flex; }
  .main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-bg); }
  .areas { flex: 1; min-height: 0; min-width: 0; display: flex; }
  .crumb { flex: none; display: flex; align-items: center; gap: var(--space-1); height: var(--h-crumb); padding: 0 var(--space-4); color: var(--c-text-muted); font-size: var(--fs-13); overflow-x: clip; overflow-y: visible; white-space: nowrap; position: relative; z-index: var(--z-sticky); }
  .sym { position: relative; }
  .symbtn { font: inherit; border: 0; background: transparent; color: var(--c-text); padding: 0 var(--space-1); border-radius: var(--radius-sm); cursor: pointer; }
  .symbtn:hover { background: var(--c-surface-sunken); }
  .symmenu { position: absolute; top: 100%; left: 0; z-index: var(--z-overlay); display: flex; flex-direction: column; min-width: 12rem; max-height: 16rem; overflow: auto; padding: var(--space-1); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); }
  .symmenu button { font: inherit; text-align: left; border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); padding: var(--space-1) var(--space-2); cursor: pointer; }
  .symmenu button:hover, .symmenu button.on { background: var(--c-surface-sunken); }
  .ro { margin-left: var(--space-3); padding: 0 var(--space-2); border-radius: var(--radius-full); background: var(--c-surface-sunken); font-size: var(--fs-12); }
  .welcome { flex: 1; min-height: 0; overflow: auto; max-width: var(--w-first-run); width: 100%; margin: 0 auto; padding: var(--space-8) var(--space-6); display: flex; flex-direction: column; gap: var(--space-3); }
  .welcome h2 { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .welcome ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--space-1); }
  .recent { display: flex; align-items: baseline; gap: var(--space-3); width: 100%; padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); text-align: left; cursor: pointer; }
  .recent:hover { background: var(--c-surface-sunken); }
  .recent:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .recent span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--c-text-muted); font-size: var(--fs-13); }
  .recent em { font-style: normal; color: var(--c-text-faint); font-size: var(--fs-12); }
  .empty { flex: 1; display: grid; place-items: center; padding: var(--space-8); }
  .empty p { margin: 0; max-width: var(--w-content); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); text-align: center; }
</style>
