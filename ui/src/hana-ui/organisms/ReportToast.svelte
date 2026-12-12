<script lang="ts">
  import { tx } from "../lib/uiText";
  import Button from "../atoms/Button.svelte";
  import Icon from "../atoms/Icon.svelte";

  /** The small card after sending: "sent", or "kept, will send again" with Retry / See waiting reports / Delete (the waiting ones are
   *  listed here, each with its own delete). It sits bottom right and is left out of the picture of the next report. */
  export interface ReportToastState { kind: "sent" | "kept" | "rejected"; error?: string }
  interface Props {
    status: ReportToastState;
    /** Reports waiting on this computer (newest last). */
    waiting: { id: string; text: string; sentAt: string }[];
    retrying?: boolean;
    onretry: () => void;
    ondelete: (id: string) => void;
    onclose: () => void;
  }
  let { status, waiting, retrying = false, onretry, ondelete, onclose }: Props = $props();
  let list = $state(false);
</script>

<div class="toast" class:warn={status.kind !== "sent"} role="status" data-report-ignore data-testid="report-toast" data-kind={status.kind}>
  <span class="ic"><Icon name={status.kind === "sent" ? "check" : "info"} /></span>
  <div class="body">
    {#if status.kind === "sent"}
      <p class="t">{tx("ui.report.sent")}</p>
      <p class="s">{tx("ui.report.sentNote")}</p>
    {:else}
      <p class="t">{status.kind === "rejected" ? tx("ui.report.rejected", { reason: status.error ?? "" }) : tx("ui.report.failed")}</p>
      {#if status.kind === "kept"}<p class="s">{tx("ui.report.kept", { n: waiting.length })}</p>{/if}
      <div class="row">
        {#if status.kind === "kept"}
          <Button size="sm" disabled={retrying} disabledReason={tx("ui.report.retrying")} quietReason onclick={onretry} testid="report-retry">{retrying ? tx("ui.report.retrying") : tx("ui.report.retry")}</Button>
          <Button size="sm" expanded={list} onclick={() => (list = !list)} testid="report-view">{list ? tx("ui.report.hideList") : tx("ui.report.view")}</Button>
          <Button size="sm" variant="ghost" onclick={() => { for (const w of waiting) ondelete(w.id); onclose(); }} testid="report-delete-all">{tx("ui.report.delete")}</Button>
        {:else}
          <Button size="sm" variant="ghost" onclick={onclose} testid="report-toast-close">{tx("ui.report.closeToast")}</Button>
        {/if}
      </div>
      {#if list}
        <ul class="wait" data-testid="report-waiting">
          {#each waiting as w (w.id)}
            <li><span class="wt">{w.text || tx("ui.report.noText")}</span><Button size="sm" variant="ghost" icon="trash" label={tx("ui.report.deleteOne")} onclick={() => ondelete(w.id)} /></li>
          {/each}
        </ul>
      {/if}
    {/if}
  </div>
</div>

<style>
  .toast { position: fixed; right: var(--space-6); bottom: var(--space-6); z-index: var(--z-overlay); display: flex; gap: var(--space-3); width: min(calc(var(--w-content) * 0.62), calc(100% - var(--space-8))); padding: var(--space-3) var(--space-4); background: var(--c-surface); color: var(--c-text); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); box-shadow: var(--shadow-raised); }
  .ic { flex: none; padding-top: var(--space-1); color: var(--c-success); }
  .warn .ic { color: var(--c-warning); }
  .body { min-width: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .t, .s { margin: 0; line-height: var(--lh-prose); }
  .t { font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .s { font-size: var(--fs-13); color: var(--c-text-muted); }
  .row { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-2); }
  .wait { list-style: none; margin: var(--space-2) 0 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-1); }
  .wait li { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
  .wt { min-width: 0; font-size: var(--fs-13); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
