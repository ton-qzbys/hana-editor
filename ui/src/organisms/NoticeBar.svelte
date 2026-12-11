<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app } from "../lib/state.svelte";
  import { ops } from "../lib/fileOps.svelte";
  import { t } from "../lib/i18n";

  /** One quiet line under the code: what just happened to a file (saved, deleted with Undo, an error), or that the open file changed
   *  on disk while it had typing in it (Reload takes the disk's text, Keep mine keeps the typing and the next save wins). */
  const changed = $derived(app.current && ops.diskChanged[app.current.path] ? app.current : null);
</script>

{#if changed}
  <div class="bar" role="alert" data-testid="disk-changed">
    <span>{t("file.changedOnDisk", { name: changed.name })}</span>
    <Button size="sm" variant="secondary" onclick={() => ops.reloadFromDisk(changed.path)} testid="disk-reload">{t("file.reload")}</Button>
    <Button size="sm" variant="ghost" onclick={() => ops.keepMine(changed.path)} testid="disk-keep">{t("file.keepMine")}</Button>
  </div>
{:else if ops.notice}
  <div class="bar" role="status" data-testid="notice">
    <span>{ops.notice.text}</span>
    {#if ops.notice.action}<Button size="sm" variant="secondary" onclick={() => ops.notice?.action?.run()} testid="notice-action">{ops.notice.action.label}</Button>{/if}
    <Button size="sm" variant="ghost" onclick={() => ops.say(null)} testid="notice-close">{t("file.dismiss")}</Button>
  </div>
{/if}

<style>
  .bar { flex: none; display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-4); border-top: var(--border-w) solid var(--c-border); background: var(--c-surface); font-size: var(--fs-13); line-height: var(--lh-ui); }
  span { flex: 1; min-width: 0; }
</style>
