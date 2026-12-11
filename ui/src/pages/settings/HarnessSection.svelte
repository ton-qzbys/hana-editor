<script lang="ts">
  import Button from "../../hana-ui/atoms/Button.svelte";
  import EmptyState from "../../molecules/EmptyState.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
  import type { HarnessStatus } from "../../lib/contract";
  /** A frame: this lane (L8) shows "not running"; lane L6 adds the key paste, the model lines and the connection test. */
  let status = $state<HarnessStatus | null>(null);
  async function check() { status = await app.api.harnessStatus().catch(() => null); app.harnessRunning = status?.running ?? false; }
  $effect(() => { void check(); });
</script>

{#if status?.running}
  <EmptyState testid="harness-running" title={t("settings.harness.running")} body={t("settings.harness.models", { chat: status.chat_model ?? "-", completion: status.completion_model ?? "-", used: status.used_today ?? "0" })} />
{:else}
  <EmptyState testid="empty-no-harness" title={t("empty.noHarness.title")} body={t("empty.noHarness.body")}><Button testid="harness-recheck" onclick={check}>{t("empty.recheck")}</Button></EmptyState>
{/if}
<p class="later">{t("settings.harness.later")}</p>

<style>.later { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }</style>
