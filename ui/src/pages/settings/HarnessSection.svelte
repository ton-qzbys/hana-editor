<script lang="ts">
  import Button from "../../hana-ui/atoms/Button.svelte";
  import Input from "../../hana-ui/atoms/Input.svelte";
  import EmptyState from "../../molecules/EmptyState.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import { harness } from "../../lib/harness.svelte";
  import { errorKind } from "../../lib/api";
  import { words } from "../../lib/words";
  import { t } from "../../lib/i18n";

  /** Settings › Hana Harness (picture 10): the key pasted once, the connection test, and what Harness says it uses. The Editor keeps no AI key. */
  let key = $state("");
  let busy = $state(false);
  let problem = $state<string | null>(null);
  const status = $derived(harness.status);
  $effect(() => { void harness.refresh(); });

  async function save() {
    busy = true; problem = null;
    try { await harness.setKey(key.trim()); key = ""; }
    catch (e) { const k = errorKind(e); problem = typeof k.detail === "string" ? k.detail : "error.harness"; }
    busy = false;
  }
  async function forget() { problem = null; await harness.forgetKey(); }
  const dash = $derived(t("settings.harness.notKnown"));
</script>

<p class="sub">{t("settings.harness.sub")}</p>

{#if status?.running}
  <div class="card" data-testid="harness-running" role="group" aria-label={t("settings.harness.status")}>
    <dl>
      <dt>{t("settings.harness.status")}</dt>
      <dd><i class="dot" aria-hidden="true"></i>{status.version ? t("settings.harness.connected", { version: status.version }) : t("settings.harness.connectedNoVersion")}</dd>
      <dt>{t("settings.harness.chatModel")}</dt><dd>{status.chat_model ?? dash}</dd>
      <dt>{t("settings.harness.completionModel")}</dt><dd>{status.completion_model ?? dash}</dd>
      <dt>{t("settings.harness.usedToday")}</dt><dd>{status.used_today ?? dash}</dd>
    </dl>
  </div>
{:else}
  <EmptyState testid="empty-no-harness" title={t("empty.noHarness.title")} body={t("settings.harness.notConnected", { why: words(status?.reason, "error.harness") })}>
    <Button testid="harness-recheck" onclick={() => harness.refresh()}>{t("settings.harness.recheck")}</Button>
  </EmptyState>
{/if}

<SettingRow title={t("settings.harness.key")} help={t("settings.harness.keyHelp")} testid="harness-key-row">
  <div class="keybox">
    {#if status?.key_set}<p class="saved" data-testid="harness-key-saved">{t("settings.harness.keySaved")}</p>{/if}
    <Input type="password" bind:value={key} placeholder={t("settings.harness.keyPlaceholder")} label={t("settings.harness.key")} testid="harness-key-input" />
    {#if problem}<p class="err" role="alert" data-testid="harness-key-error">{words(problem, "error.harness")}</p>{/if}
    <div class="acts">
      <Button variant="primary" testid="harness-key-save" disabled={!key.trim() || busy} disabledReason={t("settings.harness.saveWhy")} onclick={save}>{t("settings.harness.save")}</Button>
      {#if status?.key_set}<Button testid="harness-key-forget" onclick={forget}>{t("settings.harness.forget")}</Button>{/if}
    </div>
  </div>
</SettingRow>
<p class="privacy">{t("settings.harness.privacy")}</p>

<style>
  .sub { margin: 0 0 var(--space-4); max-width: var(--w-content); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .card { padding: var(--space-4) var(--space-5); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: var(--space-2) var(--space-6); margin: 0; font-size: var(--fs-14); line-height: var(--lh-ui); }
  dt { color: var(--c-text-muted); }
  dd { margin: 0; }
  .dot { display: inline-block; width: var(--space-2); height: var(--space-2); margin-right: var(--space-2); border-radius: var(--radius-full); background: var(--c-success); }
  .keybox { display: flex; flex-direction: column; gap: var(--space-2); width: var(--w-find-field); max-width: 100%; }
  .acts { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  .saved { margin: 0; color: var(--c-success-text); font-size: var(--fs-13); }
  .err { margin: 0; color: var(--c-danger); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .privacy { margin: var(--space-4) 0 0; max-width: var(--w-content); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-prose); }
</style>
