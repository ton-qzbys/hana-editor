<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Kbd from "../hana-ui/atoms/Kbd.svelte";
  import Dropdown from "../hana-ui/atoms/Dropdown.svelte";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import type { ApplyPlan } from "../lib/ai.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { ai } from "../lib/ai.svelte";
  import { harness } from "../lib/harness.svelte";
  import { app } from "../lib/state.svelte";
  import { parse } from "../lib/markdownLite";
  import { words } from "../lib/words";
  import { t } from "../lib/i18n";
  import { intlTag } from "../hana-ui/lib/i18n";
  import { label as keyLabel, keymap } from "../lib/keymap/keymap.svelte";

  /** The AI side chat (picture 5): chat chips on top, the conversation, and the box with the context chips. The answer comes from Hana
   *  Harness; when Harness cannot be reached the panel says why and how to fix it, and the editor keeps working. */
  let list: HTMLDivElement | undefined = $state();
  let box: HTMLDivElement | undefined = $state();
  let copied = $state<string | null>(null);

  // a chat always exists (its model can be chosen before the first question)
  $effect(() => { if (!ai.active) ai.newSession(); });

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

  function focusSelect(n: HTMLInputElement) { n.focus(); n.select(); }
  const chipName = (c: { name: string; from: number | null; to: number | null }) => (c.from ? t("ai.chipLines", { name: c.name, from: c.from, to: c.to ?? c.from }) : t("ai.chipFile", { name: c.name }));
  async function copy(code: string) {
    await navigator.clipboard.writeText(code).catch(() => {});
    copied = code;
    setTimeout(() => { if (copied === code) copied = null; }, 1500);
  }
  const canInsert = $derived(!!app.current && !app.current.content.read_only);

  // ---- sessions list (title, Bangkok time, count; rename, delete)
  let listOpen = $state(false);
  let renaming = $state<string | null>(null);
  let renameText = $state("");
  const clock = (ms: number) => new Intl.DateTimeFormat(intlTag(), { hour: "2-digit", minute: "2-digit", hour12: false, timeZone: "Asia/Bangkok" }).format(ms);
  const day = (ms: number) => new Intl.DateTimeFormat(intlTag(), { day: "numeric", month: "short", timeZone: "Asia/Bangkok" }).format(ms);
  const when = (ms: number) => (day(ms) === day(Date.now()) ? clock(ms) : `${day(ms)} ${clock(ms)}`);
  const count = (s: { messages: unknown[] }) => t("ai.messageCount", { n: s.messages.length });
  const nameOf = (s: { title: string }) => s.title || t("ai.sessionUntitled");
  function startRename(id: string, title: string) { renaming = id; renameText = title; }
  function endRename(ok: boolean) { if (ok && renaming) ai.rename(renaming, renameText); renaming = null; }

  // ---- model of this chat (from Harness /v1/status; the chip is a plain label when Harness lists none)
  const models = $derived(harness.status?.models ?? []);
  const modelValue = $derived(session?.model ?? models.find((m) => model && m.label === model.replace(/ \d.*$/, ""))?.id ?? models[0]?.id ?? "");
  const modelOptions = $derived(models.map((m) => ({ value: m.id, label: m.label })));

  // ---- Apply to file: preview of the change first, then one change that one undo takes back
  let plan = $state<ApplyPlan | null>(null);
  let applied = $state<string | null>(null);
  function preview(code: string) { applied = null; plan = ai.planApply(code); }
  function confirm() { if (!plan) return; const code = plan.code; if (ai.applyToFile(code)) applied = code; plan = null; }
  async function undoApplied() { await ai.undoApply(); applied = null; }
</script>

<div class="chat" data-testid="ai-chat" role="presentation" ondragover={(e) => e.preventDefault()} ondrop={(e) => { e.preventDefault(); ai.askAboutSelection(); }}>
  <div class="top">
    <div class="titlebox" use:dismiss={() => (listOpen = false)}>
      <button type="button" class="title" aria-haspopup="listbox" aria-expanded={listOpen} data-testid="ai-session-menu" onclick={() => (listOpen = !listOpen)}>
        <span class="tname">{session ? nameOf(session) : t("ai.sessionUntitled")}</span><Icon name="chevron-down" size="sm" />
      </button>
      {#if listOpen}
        <div class="menu" role="listbox" aria-label={t("ai.sessions")} data-testid="ai-sessions">
          {#each [...ai.sessions].reverse() as s (s.id)}
            <div class="row" class:on={s.id === ai.activeId}>
              {#if renaming === s.id}
                <input class="rename" bind:value={renameText} aria-label={t("ai.renameBox")} data-testid="ai-rename-input" onkeydown={(e) => { if (e.key === "Enter") endRename(true); else if (e.key === "Escape") { e.stopPropagation(); endRename(false); } }} onblur={() => endRename(true)} use:focusSelect />
              {:else}
                <button type="button" class="pickrow" role="option" aria-selected={s.id === ai.activeId} data-testid="ai-session-{s.id}" onclick={() => { ai.pick(s.id); listOpen = false; }}>
                  <span class="rname">{nameOf(s)}</span>
                  <span class="rmeta">{when(s.createdAt)} · {count(s)}</span>
                </button>
                <Button variant="ghost" size="sm" icon="pencil" label={t("ai.rename", { name: nameOf(s) })} testid="ai-rename-{s.id}" onclick={() => startRename(s.id, nameOf(s))} />
                <Button variant="ghost" size="sm" icon="trash" label={t("ai.sessionDelete", { name: nameOf(s) })} testid="ai-delete-{s.id}" onclick={() => ai.close(s.id)} />
              {/if}
            </div>
          {:else}
            <p class="none">{t("ai.noSessions")}</p>
          {/each}
        </div>
      {/if}
    </div>
    <Button variant="secondary" size="sm" icon="plus" testid="ai-new" onclick={() => { ai.newSession(); ai.focusN++; listOpen = false; }}>{t("ai.new")}</Button>
  </div>
  <div class="meta">
    <span class="status" class:ok={harness.running}><i aria-hidden="true"></i>{harness.running ? t("ai.harnessOn") : t("ai.harnessOff")}</span>
    {#if models.length > 1 && session}
      <Dropdown chip value={modelValue} options={modelOptions} label={t("ai.model")} testid="ai-model" onchange={(v) => ai.setModel(session.id, v)} />
    {:else if model}
      <span class="modelchip" data-testid="ai-model-label">{model}</span>
    {/if}
    <span class="count">{session ? count(session) : ""}</span>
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
      <div class="empty" data-testid="ai-empty">
        <p>{t("ai.empty")}</p>
        {#if app.current}
          <p class="try">{t("ai.tryAsking", { name: app.current.name })}</p>
          <div class="suggest">
            {#each ai.suggestions() as k (k)}<button type="button" class="sug" data-testid="ai-suggest" onclick={() => ai.askSuggestion(k)}>{t(k as never, { name: app.current.name })}</button>{/each}
          </div>
        {/if}
      </div>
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
                    <Button variant="secondary" size="sm" icon="code" testid="ai-insert" disabled={!canInsert} disabledReason={app.current ? t("ai.insertWhyReadOnly") : t("ai.insertWhyNoFile")} onclick={() => preview(p.code)}>{t("ai.insert")}</Button>
                  </div>
                  {#if plan && plan.code === p.code}
                    <div class="diff" data-testid="ai-diff" role="group" aria-label={t("ai.diffTitle", { name: app.current?.name ?? "" })}>
                      <p class="dhead">{plan.removed.length ? t("ai.diffReplace", { name: app.current?.name ?? "", n: plan.removed.length }) : t("ai.diffInsert", { name: app.current?.name ?? "", line: plan.line })}</p>
                      <pre>{#each plan.removed as l, i (i)}<span class="del">{"- " + l}{"\n"}</span>{/each}{#each plan.added as l, i (i)}<span class="add">{"+ " + l}{"\n"}</span>{/each}</pre>
                      <div class="dacts">
                        <Button variant="primary" size="sm" testid="ai-diff-apply" onclick={confirm}>{t("ai.diffApply")}</Button>
                        <Button variant="ghost" size="sm" testid="ai-diff-cancel" onclick={() => (plan = null)}>{t("ai.diffCancel")}</Button>
                      </div>
                    </div>
                  {:else if applied === p.code}
                    <p class="applied" role="status" data-testid="ai-applied">{t("ai.applied")} <button type="button" class="link" data-testid="ai-undo-apply" onclick={undoApplied}>{t("ai.undoApply")}</button></p>
                  {/if}
                </div>
              {:else}
                <p>{#each p.parts as part, k (k)}{#if part.code}<code>{part.text}</code>{:else}{part.text}{/if}{/each}</p>
              {/if}
            {/each}
            {#if m.error}
              <div class="errrow" data-testid="ai-error" role="alert">
                <Icon name="info" size="sm" /><span>{t(m.text ? "ai.answerFailed" : "ai.answerNone", { why: words(m.error, "error.harness") })}</span>
                {#if i === session.messages.length - 1}<Button variant="secondary" size="sm" testid="ai-retry" onclick={() => ai.retry(i)}>{t("ai.retry")}</Button>{/if}
              </div>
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
  .top { flex: none; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-3) var(--space-1); }
  .titlebox { position: relative; flex: 1; min-width: 0; }
  .title { display: flex; align-items: center; gap: var(--space-1); max-width: 100%; padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); cursor: pointer; }
  .title:hover { background: var(--c-surface-sunken); }
  .tname { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .menu { position: absolute; z-index: var(--z-overlay); top: 100%; left: 0; width: 100%; min-width: var(--w-chat-menu); max-height: var(--h-chat-menu); overflow-y: auto; margin-top: var(--space-1); padding: var(--space-1); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); box-shadow: var(--shadow-raised); }
  .row { display: flex; align-items: center; gap: var(--space-1); border-radius: var(--radius-md); }
  .row.on { background: var(--c-accent-soft); }
  .pickrow { flex: 1; min-width: 0; display: flex; flex-direction: column; align-items: flex-start; padding: var(--space-1) var(--space-2); border: 0; background: transparent; color: var(--c-text); font: inherit; text-align: left; cursor: pointer; }
  .rname { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-14); line-height: var(--lh-ui); }
  .rmeta { color: var(--c-text-muted); font-size: var(--fs-12); line-height: var(--lh-ui); }
  .rename { flex: 1; min-width: 0; margin: var(--space-1); padding: var(--space-1) var(--space-2); border: var(--border-w) solid var(--c-accent); border-radius: var(--radius-md); background: var(--c-surface); color: var(--c-text); font: inherit; font-size: var(--fs-14); }
  .none { margin: 0; padding: var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); }
  .pickrow:focus-visible, .title:focus-visible, .sug:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .meta { flex: none; display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: 0 var(--space-3) var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); }
  .status { display: inline-flex; align-items: center; gap: var(--space-1); padding: 0 var(--space-2); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); }
  .status i { width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--c-text-faint); }
  .status.ok i { background: var(--c-success); }
  .modelchip { padding: 0 var(--space-2); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); }
  .count { margin-left: auto; font-size: var(--fs-12); }
  .x { display: inline-grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); border: 0; border-radius: var(--radius-full); background: transparent; color: inherit; cursor: pointer; }
  .x:hover { background: var(--c-surface-sunken); }
  .x:focus-visible, .link:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .suggest { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); margin-top: var(--space-2); }
  .sug { max-width: 100%; padding: var(--space-1) var(--space-3); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-13); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .sug:hover { border-color: var(--c-accent); background: var(--c-accent-soft); }
  .try { margin-top: var(--space-3) !important; }
  .err { color: var(--c-danger); }
  .errrow { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: var(--space-2) var(--space-3); border: var(--border-w) solid var(--c-danger); border-radius: var(--radius-md); background: var(--c-danger-soft); color: var(--c-danger); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .errrow span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .diff { margin: 0 var(--space-2) var(--space-2); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); background: var(--c-surface); }
  .diff .dhead { margin: 0; padding: var(--space-2) var(--space-3); color: var(--c-text-muted); font-size: var(--fs-13); }
  .diff pre { margin: 0; padding: 0; overflow-x: auto; font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .diff .add, .diff .del { display: block; padding: 0 var(--space-3); white-space: pre; }
  .diff .add { background: var(--c-success-soft); color: var(--c-success-text); }
  .diff .del { background: var(--c-danger-soft); color: var(--c-danger); }
  .dacts { display: flex; gap: var(--space-2); padding: var(--space-2) var(--space-3); }
  .applied { margin: 0 var(--space-3) var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); }
  .down { flex: none; margin: var(--space-2) var(--space-3); padding: var(--space-3) var(--space-4); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface-sunken); }
  .down h3 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .down p { margin: var(--space-1) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-prose); }
  .acts { display: flex; flex-wrap: wrap; gap: var(--space-2); margin-top: var(--space-3); }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: var(--space-4); padding: var(--space-3) var(--space-4); }
  .empty p { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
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
  .handoff { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-prose); }
  .link { padding: 0; border: 0; background: transparent; color: var(--c-accent-text); font: inherit; text-decoration: underline; cursor: pointer; }
  .composer { flex: none; display: flex; flex-direction: column; gap: var(--space-2); margin: var(--space-2) var(--space-3) var(--space-3); padding: var(--space-3); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); }
  .chips { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1); }
  .cchip { display: inline-flex; align-items: center; max-width: 100%; gap: var(--space-1); padding: 0 0 0 var(--space-2); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); color: var(--c-text-muted); font-size: var(--fs-13); }
  .cname { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--font-mono); font-size: var(--fs-12); }
  .foot { display: flex; align-items: center; gap: var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); }
  .via { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
