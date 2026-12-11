<script lang="ts">
  import EditorTabs from "../organisms/EditorTabs.svelte";
  import BottomPanel from "../organisms/BottomPanel.svelte";
  import RightPanel from "../organisms/RightPanel.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { dirName } from "../lib/files";
  import { t } from "../lib/i18n";
</script>

<div class="page" data-testid="editor-page">
  <div class="main">
    {#if app.openFiles.length}<EditorTabs />{/if}
    {#if app.current}
      <nav class="crumb" aria-label={app.current.name} data-testid="breadcrumb-file">
        {#each [...dirName(app.current.path).split("/").filter(Boolean), app.current.name] as part, i (i)}
          {#if i}<Icon name="chevron-right" size="sm" />{/if}<span>{part}</span>
        {/each}
        {#if app.current.content.read_only}<span class="ro">{t("editor.readOnly")}</span>{/if}
      </nav>
      <!-- CodeMirror (~340 kB) is its own chunk: it loads when the first file opens, not at first paint -->
      {#await import("../organisms/CodeEditor.svelte") then { default: CodeEditor }}<CodeEditor />{/await}
    {:else}
      <div class="empty" data-testid="editor-empty"><p>{t("editor.empty")}</p></div>
    {/if}
    {#if app.bottom}<BottomPanel />{/if}
  </div>
  {#if app.rightOpen}<RightPanel />{/if}
</div>

<style>
  .page { flex: 1; min-width: 0; min-height: 0; display: flex; }
  .main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-bg); }
  .crumb { flex: none; display: flex; align-items: center; gap: var(--space-1); height: var(--h-crumb); padding: 0 var(--space-4); color: var(--c-text-muted); font-size: var(--fs-13); overflow: hidden; white-space: nowrap; }
  .ro { margin-left: var(--space-3); padding: 0 var(--space-2); border-radius: var(--radius-full); background: var(--c-surface-sunken); font-size: var(--fs-12); }
  .empty { flex: 1; display: grid; place-items: center; padding: var(--space-8); }
  .empty p { margin: 0; max-width: var(--w-content); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); text-align: center; }
</style>
