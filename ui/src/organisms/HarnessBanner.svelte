<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { edits } from "../lib/harnessEdits.svelte";
  import { app } from "../lib/state.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { t } from "../lib/i18n";

  /** The bar above the open file while Harness works on this folder (picture 6): how many files, how many hunks here, and the way into the review. */
  const here = $derived(app.current ? edits.hunksOf(app.current.path) : []);
</script>

{#if edits.working && edits.open.length}
  <div class="banner" role="status" data-testid="harness-banner">
    <Icon name="spark" size="sm" />
    <span class="msg" use:tip={t("edits.banner", { files: edits.files.length, title: edits.changes?.thread_title ?? edits.working.title })}>{t("edits.banner", { files: edits.files.length, title: edits.changes?.thread_title ?? edits.working.title })}{#if here.length} · {t("edits.hereHunks", { n: here.length })}{/if}</span>
    {#if here.length}<Button variant="ghost" size="sm" testid="banner-show" onclick={() => { app.rightOpen = true; app.rightTab = "edits"; }}>{t("edits.show")}</Button>{/if}
    <Button variant="ghost" size="sm" testid="banner-review" onclick={() => edits.review()}>{t("edits.openHarness")}</Button>
  </div>
{/if}

<style>
  .banner { flex: none; display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-4); background: var(--c-surface-sunken); border-bottom: var(--border-w) solid var(--c-border); color: var(--c-text); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .banner :global(button) { flex: none; }
  .msg { flex: 1 1 14rem; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .banner :global(button) { white-space: nowrap; }
</style>
