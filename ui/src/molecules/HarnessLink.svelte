<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import EmptyState from "./EmptyState.svelte";
  import { harness } from "../lib/harness.svelte";
  import { words } from "../lib/words";
  import { t } from "../lib/i18n";

  /** Why the Editor is not connected to Hana Harness yet and what to do: waiting for Allow, denied / expired / not answering (ask
   *  again), no Harness found, or the old reasons (not running, API off). One place says it for Settings and the first run. */
  interface Props { testid?: string }
  let { testid = "harness-link" }: Props = $props();
  const h = $derived(harness.headline);
  const body = $derived(h.body ? t(h.body) : words(h.reason, "error.harness"));
</script>

<EmptyState {testid} title={t(h.title)} {body}>
  {#if h.action === "cancel"}
    <Button testid="harness-pair-cancel" onclick={() => harness.cancelPair()}>{t("pair.cancel")}</Button>
  {:else if h.action}
    <Button variant="primary" testid="harness-pair-again" onclick={() => harness.askPair(true)}>{h.action === "ask" ? t("pair.ask") : t("pair.again")}</Button>
  {/if}
  <Button testid="harness-recheck" variant="ghost" onclick={() => harness.refresh()}>{t("settings.harness.recheck")}</Button>
</EmptyState>
