<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";

  /** The panel on the right: the AI side chat with session chips (lane L6) and the Harness edits list. */
</script>

<aside class="right" aria-label={t("right.label")} data-testid="right-panel">
  <header class="head">
    <h2>{t("right.ai")}</h2>
    <Button variant="ghost" size="sm" icon="x" label={t("right.close")} onclick={() => (app.rightOpen = false)} />
  </header>
  <p class="note">{t("right.aiEmpty")}</p>
</aside>

<style>
  .right { flex: none; width: var(--w-right-panel); display: flex; flex-direction: column; background: var(--c-surface); border-left: var(--border-w) solid var(--c-border); }
  .head { display: flex; align-items: center; justify-content: space-between; padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  h2 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .note { margin: 0; padding: var(--space-4); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
</style>
