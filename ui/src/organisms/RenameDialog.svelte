<script lang="ts">
  import Modal from "../hana-ui/molecules/Modal.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import { lspActions } from "../lib/lspActions.svelte";
  import { t } from "../lib/i18n";

  /** Rename a symbol (F2): the new name, then a preview of every file and line that changes, then Apply. One undo takes it all back. */
  const r = $derived(lspActions.rename);
</script>

{#if r}
  <Modal title={t("rename.title", { name: r.oldName })} onclose={() => lspActions.cancelRename()} busy={r.busy} testid="rename-dialog">
    {#if r.step === "name"}
      <Input bind:value={r.newName} label={t("rename.newName")} mono onsubmit={() => void lspActions.previewRename()} testid="rename-name" />
    {:else}
      <p class="sum" data-testid="rename-summary">{t("rename.summary", { places: r.files.reduce((n, f) => n + f.count, 0), files: r.files.length })}</p>
      {#if r.blocked.length}<p class="warn" data-testid="rename-blocked">{t("rename.blocked", { files: r.blocked.join(", ") })}</p>{/if}
      <ul class="files">
        {#each r.files as f (f.path)}
          <li>
            <div class="path">{f.path} <span class="n">{t("rename.count", { n: f.count })}</span></div>
            {#each f.lines as l (l.line)}
              <div class="line"><span class="no">{l.line}</span><span class="was">{l.before.trim()}</span><span class="now">{l.after.trim()}</span></div>
            {/each}
          </li>
        {/each}
      </ul>
    {/if}
    {#if r.error}<p class="warn" role="alert" data-testid="rename-error">{r.error}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={() => lspActions.cancelRename()}>{t("file.cancel")}</Button>
      {#if r.step === "name"}
        <Button variant="primary" onclick={() => void lspActions.previewRename()} disabled={r.busy || !r.newName.trim() || r.newName === r.oldName} disabledReason={t("rename.nameFirst")} testid="rename-preview">{t("rename.preview")}</Button>
      {:else}
        <Button variant="primary" onclick={() => void lspActions.applyRename()} disabled={r.busy || r.blocked.length > 0 || r.files.length === 0} disabledReason={t("rename.saveFirst")} testid="rename-apply">{t("rename.apply")}</Button>
      {/if}
    {/snippet}
  </Modal>
{/if}

<style>
  .sum, .warn { margin: 0 0 var(--space-3); font-size: var(--fs-14); line-height: var(--lh-ui); color: var(--c-text-muted); }
  .warn { color: var(--c-warning-text); }
  .files { list-style: none; margin: 0; padding: 0; max-height: 50vh; overflow: auto; display: flex; flex-direction: column; gap: var(--space-3); }
  .path { font-size: var(--fs-13); color: var(--c-text); overflow-wrap: anywhere; }
  .n { color: var(--c-text-faint); }
  .line { display: grid; grid-template-columns: var(--space-8) 1fr; gap: var(--space-1) var(--space-3); font-family: var(--font-mono); font-size: var(--fs-12); line-height: var(--lh-ui); padding: var(--space-1) 0; }
  .no { grid-row: span 2; color: var(--c-text-faint); text-align: right; }
  .was { color: var(--c-danger); overflow-wrap: anywhere; }
  .now { color: var(--c-success-text); overflow-wrap: anywhere; }
</style>
