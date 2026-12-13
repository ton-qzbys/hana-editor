<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import HarnessEdits from "./HarnessEdits.svelte";
  import { app } from "../lib/state.svelte";
  import { edits } from "../lib/harnessEdits.svelte";
  import PanelResizer from "../hana-ui/molecules/PanelResizer.svelte";
  import { chatWidth, CHAT_MIN, CHAT_MAX } from "../lib/chatWidth.svelte";
  import { t } from "../lib/i18n";

  /** The chat is loaded when the panel first opens, so it stays out of the first-paint script. */
  const loadChat = () => import("./AiChat.svelte");

  /** The panel on the right: the AI side chat (lane L6). The Harness edits list joins it in the next L6 PR. */
</script>

<PanelResizer width={chatWidth.width} min={CHAT_MIN} max={CHAT_MAX} side="left" label={t("ai.resizer")} testid="chat-resizer" onresize={(w) => chatWidth.set(w)} onreset={() => chatWidth.reset()} />
<aside class="right" style:width="{chatWidth.width}px" aria-label={t("right.label")} data-testid="right-panel">
  <header class="head">
    <div class="tabs" role="tablist">
      <button type="button" role="tab" class:on={app.rightTab === "chat"} aria-selected={app.rightTab === "chat"} data-testid="right-tab-chat" onclick={() => (app.rightTab = "chat")}>{t("ai.title")}</button>
      <button type="button" role="tab" class:on={app.rightTab === "edits"} aria-selected={app.rightTab === "edits"} data-testid="right-tab-edits" onclick={() => (app.rightTab = "edits")}>{t("edits.tab")}{#if edits.open.length} <span class="n">{edits.open.length}</span>{/if}</button>
    </div>
    <Button variant="ghost" size="sm" icon="x" label={t("right.close")} onclick={() => (app.rightOpen = false)} />
  </header>
  {#if app.rightTab === "edits"}
    <HarnessEdits />
  {:else}
    {#await loadChat() then m}
      {@const Chat = m.default}
      <Chat />
    {/await}
  {/if}
</aside>

<style>
  .right { flex: none; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-surface); border-left: var(--border-w) solid var(--c-border); }
  .head { flex: none; display: flex; align-items: center; justify-content: space-between; padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  .tabs { display: flex; gap: var(--space-1); }
  .tabs button { font: inherit; font-size: var(--fs-14); font-weight: var(--fw-medium); background: none; border: 0; border-bottom: var(--border-w) solid transparent; padding: var(--space-1) var(--space-2); color: var(--c-text-muted); cursor: pointer; }
  .tabs button.on { color: var(--c-text); border-bottom-color: var(--c-accent, var(--c-text)); }
  .n { color: var(--c-text-muted); font-size: var(--fs-12); }
</style>
