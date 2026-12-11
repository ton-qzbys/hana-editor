<script lang="ts">
  import Modal from "../hana-ui/molecules/Modal.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import { untrack } from "svelte";
  import { ops } from "../lib/fileOps.svelte";
  import { baseName } from "../lib/files";
  import { t } from "../lib/i18n";

  /** One name box for a new file, a new folder or a rename (the tree's right-click menu opens it). */
  const ask = $derived(ops.entry);
  let name = $state(untrack(() => (ops.entry?.kind === "rename" ? baseName(ops.entry.path) : "")));
  const title = $derived(!ask ? "" : ask.kind === "rename" ? t("file.renameTitle", { name: baseName(ask.path) }) : ask.kind === "new-file" ? t("file.newFileTitle") : t("file.newFolderTitle"));
  const go = () => ops.submitEntry(name);
</script>

{#if ask}
  <Modal {title} onclose={() => (ops.entry = null)} testid="entry-dialog">
    <Input bind:value={name} label={t("file.nameLabel")} onsubmit={go} mono />
    {#snippet actions()}
      <Button variant="ghost" onclick={() => (ops.entry = null)}>{t("file.cancel")}</Button>
      <Button variant="primary" onclick={go} disabled={!name.trim()} disabledReason={t("file.nameFirst")} testid="entry-ok">{t("file.ok")}</Button>
    {/snippet}
  </Modal>
{/if}
