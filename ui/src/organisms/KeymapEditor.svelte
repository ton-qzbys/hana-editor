<script lang="ts">
  import { onDestroy } from "svelte";
  import Segmented from "../hana-ui/atoms/Segmented.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Kbd from "../hana-ui/atoms/Kbd.svelte";
  import { composing } from "../hana-ui/lib/keys";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";
  import { COMMANDS, GROUPS } from "../lib/keymap/commands";
  import { comboFromEvent, keymap, label, type Preset } from "../lib/keymap/keymap.svelte";

  /** The Keymap page: a preset (VS Code / IntelliJ), a search by command words or by key, every command with its key, one-key reset,
   *  reset all, and the keys that two commands share. Changing a key waits for the next key press (Esc cancels). */
  let query = $state("");
  let recording = $state<string | null>(null);
  /** a key that another command already uses: asks before taking it */
  let pending = $state<{ id: string; combo: string; others: string[] } | null>(null);
  const nameOf = (id: string) => t(COMMANDS.find((c) => c.id === id)!.word);
  const squash = (s: string) => s.toLowerCase().replace(/[\s+]/g, "");

  const rows = $derived.by(() => {
    const q = squash(query);
    return COMMANDS.filter((c) => !q || squash(t(c.word)).includes(q) || squash(label(keymap.keyOf(c.id))).includes(q) || squash(c.id).includes(q));
  });
  const conflicts = $derived(keymap.conflicts());
  const conflictIds = $derived(new Set([...conflicts.values()].flat()));

  function stop() { recording = null; window.removeEventListener("keydown", onrecord, true); }
  function start(id: string) { pending = null; recording = id; window.addEventListener("keydown", onrecord, true); }
  async function onrecord(e: KeyboardEvent) {
    if (composing(e)) return;
    e.preventDefault(); e.stopPropagation();
    if (e.key === "Escape") { stop(); return; }
    const combo = comboFromEvent(e);
    if (!combo || !recording) return;
    const id = recording;
    stop();
    const others = keymap.usedBy(combo, id);
    if (others.length) { pending = { id, combo, others }; return; }
    await keymap.setKey(id, combo);
  }
  async function useAnyway() { if (pending) { await keymap.setKey(pending.id, pending.combo); pending = null; } }
  onDestroy(stop);
</script>

<div class="keys" data-testid="keymap">
  <div class="top">
    <div class="what"><h2 id="preset-h">{t("keys.preset")}</h2><p>{t("keys.presetHelp")}</p></div>
    <Segmented label={t("keys.preset")} describedby="preset-h" testid="keymap-preset" value={keymap.preset}
      options={[{ id: "vscode", label: t("keys.vscode") }, { id: "intellij", label: t("keys.intellij") }]} onpick={(id) => keymap.setPreset(id as Preset, true)} />
  </div>

  <div class="tools">
    <label class="search"><Icon name="search" />
      <input type="search" bind:value={query} placeholder={t("keys.searchHint")} aria-label={t("keys.search")} spellcheck="false" data-testid="keymap-search" />
    </label>
    <span class="own" data-testid="keymap-own-count">{keymap.ownCount() ? t("keys.ownCount", { n: keymap.ownCount() }) : t("keys.resetAllNone")}</span>
    <Button size="sm" disabled={!keymap.ownCount()} disabledReason={t("keys.resetAllNone")} quietReason testid="keymap-reset-all" onclick={() => keymap.resetAll()}>{t("keys.resetAll")}</Button>
  </div>

  {#if conflicts.size}<p class="warn" role="status" data-testid="keymap-conflicts"><Icon name="info" size="sm" /> {t("keys.conflicts", { n: conflicts.size })}</p>{/if}
  {#if pending}
    <div class="ask" role="alert" data-testid="keymap-ask">
      <span>{t("keys.takenBy", { key: label(pending.combo), names: pending.others.map(nameOf).join(", ") })}</span>
      <Button size="sm" variant="primary" testid="keymap-use-anyway" onclick={useAnyway}>{t("keys.useAnyway")}</Button>
      <Button size="sm" variant="ghost" onclick={() => (pending = null)}>{t("keys.cancel")}</Button>
    </div>
  {/if}

  <div class="table" aria-label={t("keys.table")} role="region">
    {#each GROUPS as g (g.id)}
      {@const inGroup = rows.filter((c) => c.group === g.id)}
      {#if inGroup.length}
        <h3>{t(g.word)}</h3>
        <ul>
        {#each inGroup as c (c.id)}
          {@const key = keymap.keyOf(c.id)}
          <li class="line" data-testid="key-{c.id}" class:own={keymap.isOwn(c.id)}>
            <span class="name">{t(c.word)}</span>
            <span class="combo">
              {#if recording === c.id}<span class="press" data-testid="keymap-press">{t("keys.press")} <small>{t("keys.pressHelp")}</small></span>
              {:else if key}<Kbd>{label(key)}</Kbd>{:else}<span class="none">{t("keys.noKey")}</span>{/if}
              {#if conflictIds.has(c.id) && key}<span class="clash" data-testid="key-conflict-{c.id}"><Icon name="info" size="sm" />{t("keys.conflictRow", { names: (conflicts.get(key) ?? []).filter((x) => x !== c.id).map(nameOf).join(", ") })}</span>{/if}
              {#if keymap.isOwn(c.id)}<span class="badge">{t("keys.own")}</span>{/if}
            </span>
            <span class="acts">
              <Button size="sm" variant="ghost" icon="pencil" label={t("keys.editFor", { name: t(c.word) })} testid="key-edit-{c.id}" onclick={() => start(c.id)} />
              <Button size="sm" variant="ghost" icon="x" label={t("keys.removeFor", { name: t(c.word) })} disabled={!key} disabledReason={t("keys.noKey")} testid="key-remove-{c.id}" onclick={() => keymap.setKey(c.id, "")} />
              <Button size="sm" variant="ghost" icon="undo" label={t("keys.resetFor", { name: t(c.word) })} disabled={!keymap.isOwn(c.id)} disabledReason={t("keys.resetAllNone")} testid="key-reset-{c.id}" onclick={() => keymap.resetKey(c.id)} />
            </span>
          </li>
        {/each}
        </ul>
      {/if}
    {/each}
    {#if !rows.length}<p class="empty" data-testid="keymap-empty">{t("keys.noResults")}</p>{/if}
  </div>
</div>

<style>
  .keys { display: flex; flex-direction: column; gap: var(--space-4); }
  .top { display: flex; align-items: center; justify-content: space-between; gap: var(--space-6); padding-bottom: var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  h2 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .what p, .own, .empty { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .tools { display: flex; align-items: center; gap: var(--space-3); }
  .search { flex: 1; min-width: 0; display: flex; align-items: center; gap: var(--space-2); height: var(--h-control); padding: 0 var(--space-3); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-md); background: var(--c-surface); color: var(--c-text-muted); }
  .search:focus-within { border-color: var(--c-text-muted); }
  .search input { flex: 1; min-width: 0; border: 0; background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); outline: none; }
  .warn { display: flex; align-items: center; gap: var(--space-2); margin: 0; color: var(--c-warning-text, var(--c-text)); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .ask { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-3); padding: var(--space-3); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-md); background: var(--c-surface); font-size: var(--fs-13); line-height: var(--lh-ui); }
  h3 { margin: var(--space-5) 0 var(--space-1); color: var(--c-text-muted); font-size: var(--fs-13); font-weight: var(--fw-medium); }
  ul { margin: 0; padding: 0; list-style: none; }
  .line { display: flex; align-items: center; gap: var(--space-3); min-height: var(--h-control); padding: var(--space-1) 0; border-bottom: var(--border-w) solid var(--c-border); }
  .name { flex: 1; min-width: 0; font-size: var(--fs-14); line-height: var(--lh-ui); }
  .combo { flex: none; width: var(--w-key-col); display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); font-size: var(--fs-13); }
  .none { color: var(--c-text-faint); }
  .press { color: var(--c-accent-text); }
  .press small { color: var(--c-text-muted); font-size: var(--fs-12); }
  .badge { padding: 0 var(--space-2); border-radius: var(--radius-full); background: var(--c-accent-soft); color: var(--c-accent-text); font-size: var(--fs-12); line-height: var(--lh-ui); }
  .clash { display: inline-flex; align-items: center; gap: var(--space-1); color: var(--c-warning-text, var(--c-text-muted)); font-size: var(--fs-12); line-height: var(--lh-ui); }
  .acts { flex: none; display: flex; gap: var(--space-1); }
</style>
