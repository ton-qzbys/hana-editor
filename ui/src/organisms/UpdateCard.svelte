<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import ProgressBar from "../hana-ui/atoms/ProgressBar.svelte";
  import { updates } from "../lib/update.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";
  /** Settings card: current version, Check / Install, the new version's notes (Lens' card, Base tokens). */
  $effect(() => { void updates.start(app.api); });
  const u = $derived(updates.state);
  const busy = $derived(u.kind === "checking" || u.kind === "installing");
</script>

<section class="card" id="update" aria-labelledby="update-title" data-testid="update-card">
  <h2 id="update-title">{t("update.title")}</h2>
  <div class="row">
    <div class="tx">
      <div>{t("update.current", { version: app.version })}</div>
      <div class="d" role="status" aria-live="polite" data-testid="update-state">
        {#if u.kind === "idle"}{t("update.idle")}
        {:else if u.kind === "checking"}{t("update.checking")}
        {:else if u.kind === "latest"}{t("update.latest")}
        {:else if u.kind === "offer"}{t("update.offer", { version: u.version })}
        {:else if u.kind === "installing"}{u.percent === null ? t("update.installing") : t("update.installingPercent", { percent: u.percent })}
        {:else if u.kind === "failed"}{t("update.failed", { version: u.version })}
        {:else}{t("update.error", { detail: u.detail })}{/if}
      </div>
    </div>
    {#if u.kind === "offer"}
      <Button variant="primary" icon="download" onclick={() => updates.install()} testid="update-install">{t("update.install")}</Button>
    {:else}
      <Button icon="refresh" onclick={() => updates.check()} disabled={busy} disabledReason={t("update.busy")} quietReason testid="update-check">{t("update.check")}</Button>
    {/if}
  </div>
  {#if u.kind === "installing" && u.percent !== null}<ProgressBar value={u.percent} label={t("update.installing")} />{/if}
  {#if u.kind === "offer" && u.notes}<p class="notes" data-testid="update-notes">{u.notes}</p>{/if}
  {#if u.kind === "offer"}<p class="d">{t("update.restartHint")}</p>{/if}
</section>

<style>
  .card { display: flex; flex-direction: column; gap: var(--space-2); padding: var(--pad-card); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); }
  h2 { font-size: var(--fs-16); font-weight: var(--fw-semibold); line-height: var(--lh-ui); }
  .row { display: flex; align-items: center; gap: var(--space-4); }
  .tx { flex: 1; min-width: 0; font-size: var(--fs-14); line-height: var(--lh-ui); }
  .d { font-size: var(--fs-13); color: var(--c-text-muted); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .notes { font-size: var(--fs-13); color: var(--c-text-muted); white-space: pre-line; line-height: var(--lh-prose); }
</style>
