<script lang="ts">
  import Button from "../../hana-ui/atoms/Button.svelte";
  import Switch from "../../hana-ui/atoms/Switch.svelte";
  import McpLog from "./McpLog.svelte";
  import { app } from "../../lib/state.svelte";
  import { mcp, claudeConfig, masked, problemOf } from "./mcp.svelte";
  import { DEFAULT_MCP_PORT } from "../../lib/contract";
  import { t } from "../../lib/i18n";

  /** Settings › AI › AI over MCP (lane L7): the switch (off by default), the address, the key (show / copy / new), "Copy settings
   *  for Claude", the switch for runs and tests, then what the AI called. Same pattern as Hana Draw, Base and Lens. */
  $effect(() => { void mcp.refresh(); });
  const st = $derived(mcp.status);
  const on = $derived(app.settings.mcp_enabled);
  const running = $derived(on && !!st?.address && !!st?.key);
  const address = $derived(st?.address ?? `http://127.0.0.1:${app.settings.mcp_port || DEFAULT_MCP_PORT}/mcp`);
  let shown = $state(false);
  let copied = $state<"config" | "key" | null>(null);
  const problem = $derived.by(() => {
    const p = problemOf(st?.problem ?? null);
    return p ? t(`mcp.problem.${p.kind}`, { detail: p.detail }) : "";
  });
  const why = $derived(on ? t("mcp.starting") : t("mcp.offReason"));

  async function copy(what: "config" | "key") {
    if (!st?.key || !st.address) return;
    try {
      await navigator.clipboard.writeText(what === "config" ? claudeConfig(st.address, st.key) : st.key);
      copied = what;
      setTimeout(() => (copied = null), 1500);
    } catch { /* clipboard blocked: the key can be shown and selected by hand */ }
  }
</script>

<section class="part" aria-labelledby="mcp-title" data-testid="settings-mcp">
  <h2 id="mcp-title">{t("mcp.title")}</h2>
  <div class="card" data-testid="mcp-server">
    <div class="head">
      <div class="what">
        <span class="lbl">{t("mcp.switch")}</span>
        <span class="hint">{t("mcp.sub")}</span>
      </div>
      <Switch label={t("mcp.switch")} checked={on} disabled={mcp.busy} disabledReason={t("mcp.starting")} onchange={(v) => mcp.setEnabled(v)} testid="mcp-switch" />
    </div>
    <p class="hint">{t("mcp.switchHint")}</p>
    {#if on && problem}
      <p class="problem" role="alert" data-testid="mcp-problem">{problem}</p>
    {/if}
    {#if on && !problem}
      <div class="row">
        <span class="lbl">{t("mcp.address")}</span>
        <code class="val" data-testid="mcp-address">{address}</code>
      </div>
      {#if running && st?.key}
        <div class="row">
          <span class="lbl">{t("mcp.key")}</span>
          <code class="val" data-testid="mcp-key">{shown ? st.key : masked(st.key)}</code>
          <div class="acts">
            <Button variant="ghost" size="sm" icon="eye" onclick={() => (shown = !shown)} testid="mcp-key-show">{shown ? t("mcp.keyHide") : t("mcp.keyShow")}</Button>
            <Button variant="ghost" size="sm" icon="copy" onclick={() => copy("key")} testid="mcp-key-copy">{copied === "key" ? t("mcp.copied") : t("mcp.keyCopy")}</Button>
            <Button variant="ghost" size="sm" icon="refresh" label={t("mcp.keyNewHint")} disabled={mcp.busy} disabledReason={t("mcp.starting")} onclick={() => mcp.newKey()} testid="mcp-key-new">{t("mcp.keyNew")}</Button>
          </div>
        </div>
        <p class="hint">{t("mcp.keyHint")}</p>
      {/if}
    {/if}
    <div class="foot">
      <Button icon="copy" disabled={!running} disabledReason={why} onclick={() => copy("config")} testid="mcp-copy-settings">
        {copied === "config" ? t("mcp.copied") : t("mcp.copySettings")}
      </Button>
      <span class="hint">{t("mcp.harness")}</span>
    </div>
    <div class="head">
      <div class="what">
        <span class="lbl">{t("mcp.allow")}</span>
        <span class="hint">{t("mcp.allowHint")}</span>
      </div>
      <Switch label={t("mcp.allow")} checked={app.settings.mcp_allow_actions} onchange={(v) => app.saveSettings({ mcp_allow_actions: v })} testid="mcp-allow" />
    </div>
  </div>
  <McpLog />
</section>

<style>
  .part { display: flex; flex-direction: column; gap: var(--space-3); }
  h2 { margin: 0; font-size: var(--fs-16); font-weight: var(--fw-semibold); line-height: var(--lh-ui); }
  .card { display: flex; flex-direction: column; gap: var(--gap-field-group); padding: var(--pad-card); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); }
  .card p { margin: 0; }
  .head { display: flex; align-items: flex-start; gap: var(--space-3); }
  .what { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--gap-field); }
  .lbl { font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .hint { font-size: var(--fs-13); color: var(--c-text-muted); line-height: var(--lh-ui); }
  .row { display: flex; align-items: center; gap: var(--space-3); flex-wrap: wrap; }
  .row .lbl { min-width: var(--space-12); }
  .val { flex: 1; min-width: 0; font-family: var(--font-mono); font-size: var(--fs-13); color: var(--c-text-muted); overflow-wrap: anywhere; }
  .acts { display: flex; gap: var(--space-1); flex-wrap: wrap; }
  .foot { display: flex; align-items: center; gap: var(--space-3); flex-wrap: wrap; }
  .problem { font-size: var(--fs-13); color: var(--c-danger); line-height: var(--lh-ui); }
</style>
