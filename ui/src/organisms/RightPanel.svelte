<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";

  /** The chat is loaded when the panel first opens, so it stays out of the first-paint script. */
  const loadChat = () => import("./AiChat.svelte");

  /** The panel on the right: the AI side chat (lane L6). The Harness edits list joins it in the next L6 PR. */
</script>

<aside class="right" aria-label={t("right.label")} data-testid="right-panel">
  <header class="head">
    <h2>{t("ai.title")}</h2>
    <Button variant="ghost" size="sm" icon="x" label={t("right.close")} onclick={() => (app.rightOpen = false)} />
  </header>
  {#await loadChat() then m}
    {@const Chat = m.default}
    <Chat />
  {/await}
</aside>

<style>
  .right { flex: none; width: var(--w-right-panel); min-height: 0; display: flex; flex-direction: column; background: var(--c-surface); border-left: var(--border-w) solid var(--c-border); }
  .head { flex: none; display: flex; align-items: center; justify-content: space-between; padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  h2 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); }
</style>
