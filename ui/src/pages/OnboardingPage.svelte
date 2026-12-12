<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Checkbox from "../hana-ui/atoms/Checkbox.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Segmented from "../hana-ui/atoms/Segmented.svelte";
  import ThemeGrid from "../organisms/ThemeGrid.svelte";
  import HarnessLink from "../molecules/HarnessLink.svelte";
  import EmptyState from "../molecules/EmptyState.svelte";
  import { app } from "../lib/state.svelte";
  import { t, type MsgKey } from "../lib/i18n";
  import type { ImportResult } from "../lib/contract";
  import { THEME_LIST } from "../lib/themes/list";

  /** The first run (picture 8): 1 where you come from (VS Code is read, IntelliJ and fresh only pick the shortcut set), 2 the theme with a live
   *  look, 3 the app language and Java, 4 Hana Harness. Nothing is written until the last button; "skip" keeps the defaults. */
  type From = "vscode" | "intellij" | "fresh";
  const STEPS: { id: number; word: MsgKey }[] = [
    { id: 1, word: "onboard.step.from" }, { id: 2, word: "onboard.step.theme" }, { id: 3, word: "onboard.step.java" }, { id: 4, word: "onboard.step.harness" },
  ];
  // A new language reloads the window (hana-ui's rule), so the choices made so far wait in sessionStorage and come back here once.
  const KEEP = "editor.onboarding";
  type Ticks = { keys: boolean; font: boolean; tab: boolean; theme: boolean; recent: boolean };
  type Kept = { step: number; from: From; tick: Ticks; theme: string };
  let kept: Partial<Kept> = {};
  try { kept = JSON.parse(sessionStorage.getItem(KEEP) ?? "{}"); sessionStorage.removeItem(KEEP); } catch { kept = {}; }
  let step = $state(typeof kept.step === "number" && kept.step >= 1 && kept.step <= 4 ? kept.step : 1);
  let from = $state<From>(kept.from === "intellij" || kept.from === "fresh" ? kept.from : "vscode");
  let found = $state<ImportResult | null>(null);
  let tick = $state<Ticks>({ keys: true, font: true, tab: true, theme: true, recent: true, ...(kept.tick ?? {}) });
  let theme = $state(kept.theme ?? app.settings.editor_theme);
  const themeKept = kept.theme !== undefined;
  function pickLanguage(id: string) {
    try { sessionStorage.setItem(KEEP, JSON.stringify({ step, from, tick, theme } satisfies Kept)); } catch { /* the reload starts at step 1 */ }
    void app.saveSettings({ language: id });
  }
  let preview = $state<string | null>(null);
  $effect(() => { void app.api.importVscode("vscode").then((r) => { found = r; if (r.editor_theme && tick.theme && !themeKept) theme = r.editor_theme; }).catch(() => (found = null)); });

  const hasImport = $derived(from === "vscode" && !!found?.found);
  const nextWord = $derived(step < 4 ? t("onboard.next", { step: t(STEPS[step].word) }) : t("onboard.finish"));
  const themeName = (id: string | null) => THEME_LIST.find((x) => x.id === id)?.name ?? id ?? "";

  async function finish() {
    const patch: Parameters<typeof app.saveSettings>[0] = { onboarded: true, keymap: from === "intellij" ? "intellij" : "vscode", editor_theme: theme };
    if (hasImport && found) {
      if (tick.keys) patch.keys = Object.fromEntries(found.keys.map((k) => [k.command, k.key]));
      if (tick.font) { if (found.font_size) patch.font_size = found.font_size; if (found.font_family) patch.font_family = found.font_family; }
      if (tick.tab && found.tab_size) patch.tab_size = found.tab_size;
      if (tick.recent) patch.imported_recent = found.recent;
    }
    await app.saveSettings(patch);
    app.page = "editor";
  }
  async function skip() { await app.saveSettings({ onboarded: true }); app.page = "editor"; }
</script>

<div class="first" data-testid="onboarding">
  <div class="col">
    <ol class="steps" aria-label={t("onboard.steps")}>
      {#each STEPS as s (s.id)}
        <li class:done={step > s.id} class:on={step === s.id} aria-current={step === s.id ? "step" : undefined} data-testid="onboard-step-{s.id}">
          {#if step > s.id}<Icon name="check" size="sm" />{/if}<span>{s.id} {t(s.word)}</span>{#if s.id < 4}<Icon name="chevron-right" size="sm" />{/if}
        </li>
      {/each}
    </ol>

    <h1>{t("onboard.title")}</h1>
    <p class="sub">{t("onboard.sub")}</p>

    {#if step === 1}
      <div class="cards" role="radiogroup" aria-label={t("onboard.step.from")}>
        {#each [{ id: "vscode", title: "onboard.from.vscode", body: found?.found ? "onboard.from.vscodeFound" : "onboard.from.vscodeNone" }, { id: "intellij", title: "onboard.from.intellij", body: "onboard.from.intellijBody" }, { id: "fresh", title: "onboard.from.fresh", body: "onboard.from.freshBody" }] as c (c.id)}
          <button type="button" class="card" class:on={from === c.id} role="radio" aria-checked={from === c.id} data-testid="from-{c.id}" onclick={() => (from = c.id as From)}>
            <strong>{t(c.title as MsgKey)}</strong><span>{t(c.body as MsgKey)}</span>
          </button>
        {/each}
      </div>

      {#if from === "vscode" && found?.found}
        <h2>{t("onboard.import.title")}</h2>
        <div class="ticks" data-testid="import-list">
          <Checkbox bind:checked={tick.keys} testid="tick-keys"><span>{t("onboard.import.keys", { n: found.keys.length })}</span>{#if found.keys_skipped}<small>{t("onboard.import.keysSkipped", { n: found.keys_skipped })}</small>{/if}</Checkbox>
          <Checkbox bind:checked={tick.font} testid="tick-font" disabled={!found.font_size && !found.font_family} disabledReason={t("onboard.import.nothing")}><span>{t("onboard.import.font")}</span><small>{[found.font_family, found.font_size].filter(Boolean).join(" ")}</small></Checkbox>
          <Checkbox bind:checked={tick.tab} testid="tick-tab" disabled={!found.tab_size} disabledReason={t("onboard.import.nothing")}><span>{t("onboard.import.tab")}</span>{#if found.tab_size}<small>{t("onboard.import.tabDetail", { n: found.tab_size })}</small>{/if}</Checkbox>
          <Checkbox bind:checked={tick.theme} testid="tick-theme" disabled={!found.editor_theme} disabledReason={t("onboard.import.nothing")} onchange={(v) => { if (v && found?.editor_theme) theme = found.editor_theme; }}><span>{t("onboard.import.theme")}</span>{#if found.theme_name && found.editor_theme}<small>{found.theme_name} → {themeName(found.editor_theme)}</small>{/if}</Checkbox>
          <Checkbox bind:checked={tick.recent} testid="tick-recent" disabled={!found.recent.length} disabledReason={t("onboard.import.nothing")}><span>{t("onboard.import.recent")}</span><small>{t("onboard.import.recentDetail", { n: found.recent.length })}</small></Checkbox>
          <Checkbox checked={false} disabled disabledReason={t("onboard.import.extensionsWhy")} testid="tick-extensions"><span>{t("onboard.import.extensions", { n: found.extensions })}</span><small>{t("onboard.import.extensionsWhy")}</small></Checkbox>
        </div>
      {/if}
    {:else if step === 2}
      <h2>{t("onboard.themes.title")}</h2>
      <ThemeGrid value={theme} darkOnly onpick={(id) => { theme = id; tick.theme = true; }} onpreview={(id) => (preview = id)} />
      <p class="note">{t("onboard.themes.light")}</p>
    {:else if step === 3}
      <h2>{t("onboard.java.title")}</h2>
      <p class="note">{t("onboard.java.body")}</p>
      <Segmented label={t("settings.language")} testid="onboard-language" value={app.settings.language}
        options={[{ id: "th", label: t("settings.thai") }, { id: "en", label: t("settings.english") }]} onpick={pickLanguage} />
    {:else}
      <h2>{t("onboard.harness.title")}</h2>
      {#if app.harnessRunning}
        <EmptyState testid="onboard-harness" title={t("pair.allowed")} body={t("onboard.harness.running")} />
      {:else}
        <HarnessLink testid="onboard-harness" />
        <p class="note">{t("onboard.harness.none")}</p>
      {/if}
    {/if}

    <div class="foot">
      <Button variant="ghost" testid="onboard-skip" onclick={skip}>{t("onboard.skip")}</Button>
      <span class="spacer"></span>
      {#if step > 1}<Button testid="onboard-back" onclick={() => (step -= 1)}>{t("onboard.back")}</Button>{/if}
      <Button variant="primary" testid="onboard-next" onclick={() => (step < 4 ? (step += 1) : finish())}>{nextWord}</Button>
    </div>
  </div>
</div>

<style>
  .first { flex: 1; min-height: 0; overflow: auto; background: var(--c-bg); }
  .col { max-width: var(--w-first-run); margin: 0 auto; padding: var(--space-8) var(--space-6); display: flex; flex-direction: column; gap: var(--space-4); }
  .steps { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); margin: 0; padding: 0; list-style: none; color: var(--c-text-faint); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .steps li { display: inline-flex; align-items: center; gap: var(--space-2); }
  .steps li.on, .steps li.done { color: var(--c-accent-text); }
  h1 { margin: var(--space-4) 0 0; font-size: var(--fs-24); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .sub { margin: 0; color: var(--c-text-muted); font-size: var(--fs-16); line-height: var(--lh-prose); }
  h2 { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-14); font-weight: var(--fw-regular); line-height: var(--lh-ui); }
  .cards { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--space-4); margin-top: var(--space-4); }
  .card { display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-5); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); color: var(--c-text); font: inherit; text-align: left; cursor: pointer; }
  .card strong { font-size: var(--fs-16); font-weight: var(--fw-medium); }
  .card span { color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .card:hover { border-color: var(--c-border-strong); }
  .card.on { border-color: var(--c-accent); box-shadow: 0 0 0 var(--border-w) var(--c-accent); }
  .card:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .ticks { display: grid; grid-template-columns: 1fr 1fr; gap: var(--space-3) var(--space-8); font-size: var(--fs-14); }
  .ticks small { margin-left: var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); }
  .note { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .foot { display: flex; align-items: center; gap: var(--space-3); margin-top: var(--space-6); }
  .spacer { flex: 1; }
  @media (max-width: 800px) { .cards { grid-template-columns: 1fr; } .ticks { grid-template-columns: 1fr; } }
</style>
