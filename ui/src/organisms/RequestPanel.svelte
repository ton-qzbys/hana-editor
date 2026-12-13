<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Dropdown from "../hana-ui/atoms/Dropdown.svelte";
  import Pill from "../hana-ui/atoms/Pill.svelte";
  import { app } from "../lib/state.svelte";
  import { tools } from "../lib/tools.svelte";
  import { t } from "../lib/i18n";
  import { tt } from "../lib/toolsWords";

  /** The bottom Request tab: the request to send (a draft from "Try", or a saved one from a `.http` file), the profile whose variables
   *  it uses, and the answer: status, time, size, headers and the body (JSON is laid out). */
  const res = $derived(tools.response);
  const pretty = $derived.by(() => {
    if (!res) return "";
    try { return JSON.stringify(JSON.parse(res.body), null, 2); } catch { return res.body; }
  });
  const tone = $derived(!res ? "neutral" : res.status < 300 ? "success" : res.status < 400 ? "info" : res.status < 500 ? "warning" : "danger");
  const size = (n: number) => (n < 1024 ? `${n} B` : `${(n / 1024).toFixed(1)} KB`);
  const profileOptions = $derived([{ value: "", label: t("run.noProfile") }, ...tools.profiles.map((p) => ({ value: p, label: p }))]);
  const serviceOptions = $derived(tools.services.map((s) => ({ value: s.id, label: s.name })));
  let showHeaders = $state(false);
  const copy = () => void navigator.clipboard?.writeText(pretty);
</script>

<div class="req" data-testid="request-panel">
  <div class="left">
    <div class="bar">
      {#if serviceOptions.length}<Dropdown value={tools.current?.id ?? ""} options={serviceOptions} label={tt("request.service")} onchange={(v) => (tools.service = v)} testid="request-service" />{/if}
      <Dropdown value={tools.profile} options={profileOptions} label={tt("request.profile")} onchange={(v) => (tools.profile = v)} testid="request-profile" />
      <Button variant="primary" size="sm" icon="play" disabled={tools.sending || (!tools.source && !tools.draft.trim())} disabledReason={tools.sending ? tt("request.sending") : tt("request.needsText")} onclick={() => void tools.send()} testid="request-send">{tools.sending ? tt("request.sending") : tt("request.send")}</Button>
    </div>
    {#if tools.source}
      <div class="from" data-testid="request-source">
        <Pill tone="info">{tools.source.method}</Pill>
        <span class="url dw-ellipsis">{tools.source.url}</span>
        <p class="hint">{tt("request.fromFile", { path: tools.source.path, line: tools.source.line })}</p>
        <Button variant="ghost" size="sm" icon="file" onclick={() => void app.openAt(tools.source!.path, tools.source!.line)} testid="request-open-file">{tt("request.openFile")}</Button>
      </div>
    {:else}
      <Input bind:value={tools.draft} multiline grow mono label={tt("request.draftLabel")} placeholder={tt("request.draftHelp")} testid="request-draft" />
      <div class="save">
        <Button variant="ghost" size="sm" icon="download" disabled={!tools.draft.trim()} disabledReason={tt("request.needsText")} onclick={() => void tools.saveDraft()} testid="request-save">{tt("request.save")}</Button>
        {#if tools.saved}<span class="hint" data-testid="request-saved">{tt("request.saved", { path: tools.saved })}</span>{/if}
      </div>
    {/if}
  </div>
  <div class="right" aria-live="polite">
    {#if tools.sendError}
      <p class="err" data-testid="request-error">{tools.sendError}</p>
    {:else if tools.sending}
      <p class="hint">{tt("request.sending")}</p>
    {:else if res}
      <div class="head" data-testid="response-head">
        <Pill tone={tone}>{res.status} {res.status_text}</Pill>
        <span class="meta">{tt("request.meta", { ms: res.millis, size: size(res.size) })}</span>
        <Button variant="ghost" size="sm" icon="copy" label={tt("request.copy")} onclick={copy} testid="response-copy" />
        <Button variant="ghost" size="sm" onclick={() => (showHeaders = !showHeaders)} testid="response-headers-toggle">{tt("request.headers", { n: res.headers.length })}</Button>
      </div>
      {#if showHeaders}<dl class="headers" data-testid="response-headers">{#each res.headers as h, i (i)}<dt>{h.name}</dt><dd>{h.value}</dd>{/each}</dl>{/if}
      {#if res.truncated}<p class="hint">{tt("request.truncated")}</p>{/if}
      {#if res.body}<pre class="body" data-testid="response-body">{pretty}</pre>{:else}<p class="hint">{tt("request.bodyEmpty")}</p>{/if}
    {:else}
      <p class="hint" data-testid="request-empty">{tt("request.empty")}</p>
    {/if}
  </div>
</div>

<style>
  .req { display: flex; gap: var(--space-4); height: 100%; min-height: 0; }
  .left { flex: 0 0 40%; min-width: 0; display: flex; flex-direction: column; gap: var(--space-2); }
  .right { flex: 1; min-width: 0; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: var(--space-2); }
  .bar { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
  .from { display: flex; flex-direction: column; gap: var(--space-1); align-items: flex-start; }
  .url { max-width: 100%; font-family: var(--font-mono); font-size: var(--fs-13); }
  .save { display: flex; align-items: center; gap: var(--space-2); }
  .head { display: flex; align-items: center; gap: var(--space-2); }
  .meta, .hint { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .err { margin: 0; color: var(--c-danger); font-size: var(--fs-14); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .headers { display: grid; grid-template-columns: max-content 1fr; gap: 0 var(--space-3); margin: 0; font-family: var(--font-mono); font-size: var(--fs-12); line-height: var(--lh-ui); }
  .headers dt { color: var(--c-text-muted); }
  .headers dd { margin: 0; overflow-wrap: anywhere; }
  .body { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); }
</style>
