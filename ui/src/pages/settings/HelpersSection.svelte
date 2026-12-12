<script lang="ts">
  import Segmented from "../../hana-ui/atoms/Segmented.svelte";
  import Button from "../../hana-ui/atoms/Button.svelte";
  import Input from "../../hana-ui/atoms/Input.svelte";
  import Dot from "../../hana-ui/atoms/Dot.svelte";
  import SettingRow from "../../molecules/SettingRow.svelte";
  import { app } from "../../lib/state.svelte";
  import { lsp, detailText } from "../../lib/lsp.svelte";
  import { t, type MsgKey } from "../../lib/i18n";
  import type { EditorError } from "../../lib/contract";

  $effect(() => { void lsp.init(); void lsp.refreshServers(); });
  const helpers = ["java", "typescript", "html", "css"] as const;
  const dotOf = (s?: string) => (s === "ready" ? "green" : s === "starting" ? "orange" : s === "failed" || s === "missing" ? "pink" : "grey");

  let zip = $state("");
  let message = $state("");
  let askAnyway = $state(false);
  async function install(acceptDifferent = false) {
    message = "";
    if (!zip.trim()) { message = t("lsp.zipNeedsPath"); return; }
    try {
      await app.api.lspInstall(blockedHelper, zip.trim(), acceptDifferent);
      askAnyway = false; zip = ""; message = t("lsp.zipDone");
      await lsp.refreshServers();
    } catch (e) {
      const detail = (e as EditorError).detail ?? "";
      askAnyway = detail === "engine.lsp.hashDiffers";
      message = detail ? t(detail as MsgKey) : t("error.language_helper");
    }
  }
  // the first helper that could not be downloaded or is missing; the core reads the kind of the file from inside it, so one box serves all
  const blockedHelper = $derived(helpers.find((h) => { const st = lsp.stateOf(h)?.state; return st === "failed" || st === "missing"; }) ?? "java");
  const blocked = $derived(helpers.some((h) => { const st = lsp.stateOf(h)?.state; return st === "failed" || st === "missing"; }));
</script>

<SettingRow title={t("settings.helpers.mode")} help={t("settings.helpers.modeHelp")}>
  <Segmented label={t("settings.helpers.mode")} testid="setting-helper-mode" value={app.settings.language_helper_mode}
    options={[{ id: "on_open", label: t("settings.helpers.onOpen") }, { id: "always", label: t("settings.helpers.always") }, { id: "light", label: t("settings.helpers.light"), about: t("settings.helpers.lightAbout") }]}
    onpick={(id) => app.saveSettings({ language_helper_mode: id })} />
</SettingRow>

<ul class="list" data-testid="helper-list">
  {#each helpers as h (h)}
    {@const s = lsp.stateOf(h)}
    <li class="row" data-testid="helper-{h}">
      <Dot tone={dotOf(s?.state)} />
      <span class="name">{t(`lsp.${h}` as MsgKey)}</span>
      <span class="state">{t(`lsp.state.${s?.state ?? "off"}` as MsgKey)}{#if s?.detail} · {detailText(s.detail)}{/if}</span>
      {#if s?.ram_mb}<span class="meta">{t("lsp.ram", { mb: Math.round(s.ram_mb) })}</span>{/if}
      {#if s?.idle_seconds != null && s.state === "ready"}<span class="meta">{t("lsp.idle", { n: s.idle_seconds })}</span>{/if}
      {#if s?.state === "ready" || s?.state === "starting"}
        <Button size="sm" variant="secondary" onclick={() => lsp.stop(h)} testid="helper-stop-{h}">{t("lsp.stop")}</Button>
      {:else}
        <Button size="sm" variant="secondary" disabled={!app.project} disabledReason={t("lsp.startNeedsFolder")} onclick={() => lsp.start(h)} testid="helper-start-{h}">{t("lsp.start")}</Button>
      {/if}
    </li>
  {/each}
</ul>

{#if blocked}
  <div class="zip" data-testid="helper-zip">
    <p class="help">{t("lsp.zip")}</p>
    <div class="line">
      <Input bind:value={zip} placeholder={t("lsp.zipPlaceholder")} mono label={t("lsp.zip")} testid="helper-zip-path" onsubmit={() => install(false)} />
      <Button size="sm" onclick={() => install(false)} testid="helper-zip-install">{t("lsp.zipInstall")}</Button>
    </div>
  </div>
{/if}
{#if message}
  <p class="msg" role="status" data-testid="helper-message">{message}
    {#if askAnyway}<Button size="sm" variant="secondary" onclick={() => install(true)} testid="helper-zip-anyway">{t("lsp.zipAnyway")}</Button>{/if}
  </p>
{/if}

<p class="later" data-testid="java-helper-version">{t("settings.helpers.javaVersion")}</p>
<p class="later" data-testid="web-helper-version">{t("settings.helpers.webVersion")}</p>

<style>
  .list { list-style: none; margin: var(--space-4) 0 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
  .row { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) 0; font-size: var(--fs-14); line-height: var(--lh-ui); }
  .name { min-width: 0; flex: 0 1 12em; overflow-wrap: anywhere; color: var(--c-text); }
  .state { flex: 1; min-width: 0; overflow-wrap: anywhere; color: var(--c-text-muted); }
  .meta { flex: none; color: var(--c-text-faint); font-size: var(--fs-12); }
  .zip { margin-top: var(--space-4); }
  .line { display: flex; gap: var(--space-3); align-items: center; }
  .line :global(input) { flex: 1; }
  .help, .msg, .later { margin: var(--space-3) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
</style>
