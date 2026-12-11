<script lang="ts">
  import Modal from "../hana-ui/molecules/Modal.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import { pickFolder } from "../lib/api";
  import { ops } from "../lib/fileOps.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";

  /** Open a folder by its path (paste it from the file manager) or pick a recent one. The system's folder picker needs a Tauri plugin
   *  and is not built yet (docs/areas/editor-core.md). */
  let path = $state("");
  let recent = $state<{ path: string; name: string }[]>([]);
  $effect(() => { void app.api.recentProjects().catch(() => []).then((l) => (recent = l)); });
  const go = () => ops.openFolder(path);
  async function choose() {
    const picked = await pickFolder();
    if (picked) await ops.openFolder(picked);
  }
</script>

{#if ops.folderDialog}
  <Modal title={t("file.openFolderTitle")} onclose={() => (ops.folderDialog = false)} testid="open-folder-dialog">
    <div><Button variant="primary" icon="folder" onclick={choose} testid="choose-folder">{t("file.chooseFolder")}</Button></div>
    <p class="hint">{t("file.openFolderHint")}</p>
    <Input bind:value={path} label={t("file.folderPath")} onsubmit={go} mono />
    {#if recent.length}
      <ul>{#each recent as r (r.path)}<li><button type="button" data-testid="pick-{r.path}" onclick={() => ops.openFolder(r.path)}><strong>{r.name}</strong><span>{r.path}</span></button></li>{/each}</ul>
    {/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={() => (ops.folderDialog = false)}>{t("file.cancel")}</Button>
      <Button variant="secondary" onclick={go} disabled={!path.trim()} disabledReason={t("file.pathFirst")} testid="open-folder-ok">{t("file.ok")}</Button>
    {/snippet}
  </Modal>
{/if}

<style>
  .hint { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--space-1); }
  li button { display: flex; align-items: baseline; gap: var(--space-3); width: 100%; padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); text-align: left; cursor: pointer; }
  li button:hover { background: var(--c-surface-sunken); }
  li button:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); }
  li span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--c-text-muted); font-size: var(--fs-13); }
</style>
