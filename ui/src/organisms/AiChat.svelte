<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Kbd from "../hana-ui/atoms/Kbd.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { ai } from "../lib/ai.svelte";
  import { harness } from "../lib/harness.svelte";
  import { app } from "../lib/state.svelte";
  import { parse } from "../lib/markdownLite";
  import { words } from "../lib/words";
  import { t } from "../lib/i18n";
  import { label as keyLabel, keymap } from "../lib/keymap/keymap.svelte";

  /** The AI side chat (picture 5): chat chips on top, the conversation, and the box with the context chips. The answer comes from Hana
   *  Harness; when Harness cannot be reached the panel says why and how to fix it, and the editor keeps working. */
  let list: HTMLDivElement | undefined = $state();
  let box: HTMLDivElement | undefined = $state();
  let copied = $state<string | null>(null);

  // a clock that ticks once a second while an answer is awaited: "Thinking… 3 s", then the "no answer yet" line
  let now = $state(Date.now());
  $effect(() => {
    if (!ai.active?.busy) return;
    now = Date.now();
    const id = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(id);
  });
  const waited = (m: { startedAt?: number }) => Math.max(0, Math.floor((now - (m.startedAt ?? now)) / 1000));

  const session = $derived(ai.active);
  const chips = $derived(ai.chips());
  const lastLength = $derived(session?.messages.at(-1)?.text.length ?? 0);
  const model = $derived(harness.status?.chat_model ?? null);
  const askKey = $derived(keyLabel(keymap.keyOf("ai.selection")));

  // stay at the bottom while an answer grows (unless the person scrolled up to read)
  $effect(() => {
    void lastLength; void session?.messages.length;
    if (list && list.scrollHeight - list.scrollTop - list.clientHeight < 80) list.scrollTop = list.scrollHeight;
  });
  // Ctrl L / the rail button: the box takes the focus
  $effect(() => { if (ai.focusN) box?.querySelector("textarea")?.focus(); });

  const chipName = (c: { name: string; from: number | null; to: number | null }) => (c.from ? t("ai.chipLines", { name: c.name, from: c.from, to: c.to ?? c.from }) : t("ai.chipFile", { name: c.name }));
  async function copy(code: string) {
    await navigator.clipboard.writeText(code).catch(() => {});
    copied = code;
    setTimeout(() => { if (copied === code) copied = null; }, 1500);
  }
  const canInsert = $derived(!!app.current && !app.current.content.read_only);
</script>

<div class="chat" data-testid="ai-chat" role="presentation" ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); ai.askAboutSelection(); }}>
  <div class="sessions" role="group" aria-label={t("ai.sessions")}>
    {#each ai.sessions as s (s.id)}
      <span class="chipw" class:on={s.id === ai.activeId}>
        <button type="button" class="pick" aria-pressed={s.id === ai.activeId} data-testid="ai-session-{s.id}" onclick={() => ai.pick(s.id)}>{s.title || t("ai.sessionUntitled")}</button>
        <button type="button" class="x" aria-label={t("ai.sessionClose", { name: s.title || t("ai.sessionUntitled") })} use:tip={t("ai.sessionClose", { name: s.title || t("ai.sessionUntitled") })} onclick={() => ai.close(s.id)}><Icon name="x" size="sm" /></button>
      </span>
    {/each}
    <Button variant="ghost" size="sm" icon="plus" label={t("ai.new")} testid="ai-new" onclick={() => { ai.newSession(); ai.focusN++; }} />
  </div>

  {#if !harness.running && harness.status}
    <div class="down" data-testid="ai-no-harness">
      <h3>{t("ai.noHarness.title")}</h3>
      <p>{harness.headline.body ? t(harness.headline.body) : words(harness.status.reason, "error.harness")}</p>
      <p class="rest">{t("ai.noHarness.rest")}</p>
      <div class="acts">
        <Button size="sm" testid="ai-open-settings" onclick={() => { app.page = "settings"; app.settingsSection = "harness"; }}>{t("ai.noHarness.open")}</Button>
        <Button size="sm" variant="ghost" testid="ai-recheck" onclick={() => harness.refresh()}>{t("ai.noHarness.recheck")}</Button>
      </div>
    </div>
  {/if}

  <div class="list" bind:this={list} data-testid="ai-list" aria-live="polite">
    {#if !session || !session.messages.length}
      <p class="empty" data-testid="ai-empty">{t("ai.empty")}</p>
    {:else}
      {#each session.messages as m, i (i)}
        {#if m.role === "user"}
          <div class="user" data-testid="ai-user">
            {#each m.chips as c (c.kind + c.path)}<span class="mchip">{chipName(c)}</span>{/each}
            <p>{m.text}</p>
          </div>
        {:else}
          <div class="answer" data-testid="ai-answer">
            {#if !m.text && !m.done}
              <p class="thinking" data-testid="ai-thinking" role="status">{waited(m) >= 2 ? t("ai.thinkingFor", { s: waited(m) }) : t("ai.thinking")}</p>
              {#if waited(m) * 1000 >= ai.slowAfterMs}
                <p class="err" data-testid="ai-slow">{t("ai.slow", { s: waited(m) })}</p>
                <div class="msgacts"><Button variant="ghost" size="sm" icon="refresh" testid="ai-retry" label={t("ai.retryTip")} onclick={() => ai.retry(i)}>{t("ai.retry")}</Button></div>
              {/if}
            {/if}
            {#each parse(m.text) as p, j (j)}
              {#if p.kind === "code"}
                <div class="code">
                  <pre><code>{p.code}</code></pre>
                  <div class="codeacts">
                    <Button variant="ghost" size="sm" icon={copied === p.code ? "check" : "copy"} testid="ai-copy" onclick={() => copy(p.code)}>{copied === p.code ? t("ai.copied") : t("ai.copy")}</Button>
                    <Button variant="ghost" size="sm" icon="code" testid="ai-insert" disabled={!canInsert} disabledReason={app.current ? t("ai.insertWhyReadOnly") : t("ai.insertWhyNoFile")} onclick={() => ai.insertIntoFile(p.code)}>{t("ai.insert")}</Button>
                  </div>
                </div>
              {:else}
                <p>{#each p.parts as part, k (k)}{#if part.code}<code>{part.text}</code>{:else}{part.text}{/if}{/each}</p>
              {/if}
            {/each}
            {#if m.error}
              <p class="err" data-testid="ai-error">{t(m.text ? "ai.answerFailed" : "ai.answerNone", { why: words(m.error, "error.harness") })}</p>
              <div class="msgacts"><Button variant="ghost" size="sm" icon="refresh" testid="ai-retry" label={t("ai.retryTip")} onclick={() => ai.retry(i)}>{t("ai.retry")}</Button></div>
            {/if}
            {#if m.done && m.text}
              <div class="msgacts">
                <Button variant="ghost" size="sm" icon="arrow-right" testid="ai-to-harness" label={t("ai.toHarnessTip")} disabled={!app.current && !session.messages[i - 1]?.chips.length} disabledReason={t("ai.toHarnessWhyNoFile")} onclick={() => ai.sendToHarness(session, i)}>{t("ai.toHarness")}</Button>
              </div>
            {/if}
          </div>
        {/if}
      {/each}
    {/if}
      {#if ai.handOff}
        <p class="handoff" data-testid="ai-handoff" role="status">
          {#if ai.handOff.busy}{t("ai.handOffBusy")}
          {:else if ai.handOff.error}{t("ai.handOffFailed", { why: words(ai.handOff.error, "error.harness") })}
          {:else}{t("ai.handOffSent")} {#if ai.handOff.link}<button type="button" class="link" data-testid="ai-handoff-open" onclick={() => ai.openHandOff()}>{t("ai.handOffOpen")}</button>{/if}{/if}
        </p>
      {/if}
  </div>

  <div class="composer" bind:this={box}>
    <div class="chips">
      {#each chips as c (c.kind + c.path)}
        <span class="cchip" data-testid="ai-chip-{c.kind}">
          <Icon name="file" size="sm" /><span class="cname">{chipName(c)}</span>
          <button type="button" class="x" aria-label={t("ai.removeChip", { name: chipName(c) })} use:tip={t("ai.removeChip", { name: chipName(c) })} onclick={() => (c.kind === "file" ? (ai.useFile = false) : (ai.selection = null))}><Icon name="x" size="sm" /></button>
        </span>
      {/each}
      {#if !ai.useFile}<Button variant="ghost" size="sm" testid="ai-add-file" disabled={!app.current} disabledReason={t("ai.addFileWhy")} onclick={() => (ai.useFile = true)}>{t("ai.addFile")}</Button>{/if}
      {#if !ai.selection}<Button variant="ghost" size="sm" testid="ai-add-selection" onclick={() => { const s = ai.readSelection(); if (s) ai.selection = s; }}>{t("ai.addSelection")}</Button>{/if}
    </div>
    <Input multiline grow bind:value={ai.draft} placeholder={t("ai.placeholder")} label={t("ai.box")} testid="ai-input" onsubmit={() => ai.send()} />
    <div class="foot">
      <span class="via">{model ? t("ai.viaHarness", { model }) : t("ai.viaHarnessOnly")}</span>
      {#if askKey}<Kbd>{askKey}</Kbd>{/if}
      {#if session?.busy}
        <Button variant="secondary" size="sm" icon="stop" label={t("ai.stop")} testid="ai-stop" onclick={() => ai.cancel()} />
      {:else}
        <Button variant="primary" size="sm" icon="send" label={t("ai.send")} testid="ai-send" disabled={!ai.draft.trim()} disabledReason={t("ai.sendWhyEmpty")} onclick={() => ai.send()} />
      {/if}
    </div>
  </div>
</div>

<style>
  .chat { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .sessions { flex: none; display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: var(--space-3) var(--space-3) var(--space-2); }
  .chipw { display: inline-flex; align-items: center; max-width: 100%; border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); color: var(--c-text-muted); }
  .chipw.on { border-color: var(--c-accent); background: var(--c-accent-soft); color: var(--c-accent-text); }
  .pick { max-width: var(--w-chat-chip); min-width: 0; padding: var(--space-1) var(--space-1) var(--space-1) var(--space-3); border: 0; background: transparent; color: inherit; font: inherit; font-size: var(--fs-13); line-height: var(--lh-ui); text-overflow: ellipsis; overflow: hidden; white-space: nowrap; cursor: pointer; }
  .x { display: inline-grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); border: 0; border-radius: var(--radius-full); background: transparent; color: inherit; cursor: pointer; }
  .x:hover { background: var(--c-surface-sunken); }
  .pick:focus-visible, .x:focus-visible, .link:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .down { flex: none; margin: var(--space-2) var(--space-3); padding: var(--space-3) var(--space-4); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface-sunken); }
  .down h3 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .down p { margin: var(--space-1) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-prose); }
  .acts { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-3); }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-4); padding: var(--space-3) var(--space-4); }
  .empty { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .user { align-self: flex-end; max-width: 92%; display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); padding: var(--space-3) var(--space-4); border-radius: var(--radius-lg); background: var(--c-surface-sunken); }
  .user p, .answer p { margin: 0; font-size: var(--fs-14); line-height: var(--lh-prose); white-space: pre-wrap; overflow-wrap: anywhere; }
  .mchip { padding: 0 var(--space-2); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-sm); font-family: var(--font-mono); font-size: var(--fs-12); color: var(--c-text-muted); }
  .answer { display: flex; flex-direction: column; gap: var(--space-3); }
  .answer code { font-family: var(--font-mono); font-size: var(--fs-13); }
  .thinking { color: var(--c-text-muted); }
  .code { border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); background: var(--c-surface-sunken); }
  .code pre { margin: 0; padding: var(--space-3) var(--space-4); overflow-x: auto; }
  .codeacts { display: flex; justify-content: flex-end; gap: var(--space-1); padding: 0 var(--space-2) var(--space-2); }
  .msgacts { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  .err { color: var(--c-danger); }
  .handoff { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-prose); }
  .link { padding: 0; border: 0; background: transparent; color: var(--c-accent-text); font: inherit; text-decoration: underline; cursor: pointer; }
  .composer { flex: none; display: flex; flex-direction: column; gap: var(--space-2); margin: var(--space-2) var(--space-3) var(--space-3); padding: var(--space-3); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); }
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1); }
  .cchip { display: inline-flex; align-items: center; max-width: 100%; gap: var(--space-1); padding: 0 0 0 var(--space-2); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); color: var(--c-text-muted); font-size: var(--fs-13); }
  .cname { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font-mono); font-size: var(--fs-12); }
  .foot { display: flex; align-items: center; gap: var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); }
  .via { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
