<script lang="ts">
  import { mcp } from "./mcp.svelte";
  import { t } from "../../lib/i18n";

  /** What the AI called or was refused, newest first. Times come from the core as Bangkok time. */
  const SHOWN = 50;
</script>

<div class="card" data-testid="mcp-log">
  <div class="head">
    <span class="lbl" id="mcp-log-title">{t("mcp.log.title")}</span>
    <span class="hint">{t("mcp.log.sub")}</span>
  </div>
  {#if mcp.log.length === 0}
    <p class="hint" data-testid="mcp-log-empty">{t("mcp.log.empty")}</p>
  {:else}
    <ul aria-labelledby="mcp-log-title">
      {#each mcp.log.slice(0, SHOWN) as e, i (i)}
        <li data-testid="mcp-log-row" class:bad={!e.ok}>
          <span class="at">{e.when}</span>
          <code>{e.tool}</code>
          <span class="res">{e.ok ? t("mcp.log.ok") : t("mcp.log.refused")}</span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .card { display: flex; flex-direction: column; gap: var(--space-3); padding: var(--pad-card); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); }
  .head { display: flex; flex-direction: column; gap: var(--gap-field); }
  .lbl { font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .hint { font-size: var(--fs-13); color: var(--c-text-muted); line-height: var(--lh-ui); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
  li { display: grid; grid-template-columns: auto 1fr auto; align-items: baseline; gap: var(--space-3); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .at { color: var(--c-text-muted); font-variant-numeric: tabular-nums; white-space: nowrap; }
  code { font-family: var(--font-mono); font-size: var(--fs-12); color: var(--c-text-muted); }
  .res { color: var(--c-text-muted); white-space: nowrap; }
  li.bad .res { color: var(--c-danger); }
</style>
