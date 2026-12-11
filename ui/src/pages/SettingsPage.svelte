<script lang="ts">
  import Segmented from "../hana-ui/atoms/Segmented.svelte";
  import TextSizeSwitch from "../hana-ui/molecules/TextSizeSwitch.svelte";
  import McpCard from "../organisms/mcp/McpCard.svelte";
  import { app } from "../lib/state.svelte";
  import { t, type MsgKey } from "../lib/i18n";

  /** The settings frame: a list of sections on the left, the section on the right. General is real; every other section is a page
   *  that arrives with its lane (Editor + Themes + Keys: L1/L8, Helpers: L3, Java: L4, AI + Harness: L6, Git + Terminal: L5). */
  type Section = "general" | "editor" | "theme" | "keys" | "helpers" | "java" | "ai" | "harness" | "git" | "terminal";
  const SECTIONS: { id: Section; word: MsgKey }[] = [
    { id: "general", word: "settings.general" }, { id: "editor", word: "settings.editor" }, { id: "theme", word: "settings.theme" },
    { id: "keys", word: "settings.keys" }, { id: "helpers", word: "settings.helpers" }, { id: "java", word: "settings.java" },
    { id: "ai", word: "settings.ai" }, { id: "harness", word: "settings.harness" }, { id: "git", word: "settings.git" }, { id: "terminal", word: "settings.terminal" },
  ];
  let section = $state<Section>("general");
  let dataDir = $state("");
  $effect(() => { void app.api.appInfo().then((i) => (dataDir = i.data_dir)); });
</script>

<div class="settings" data-testid="settings-page">
  <nav class="list" aria-label={t("settings.sections")}>
    {#each SECTIONS as s (s.id)}
      <button type="button" class="item" class:on={section === s.id} aria-current={section === s.id ? "page" : undefined} data-testid="settings-{s.id}" onclick={() => (section = s.id)}>{t(s.word)}</button>
    {/each}
  </nav>
  <div class="content">
    <h1>{t(SECTIONS.find((s) => s.id === section)!.word)}</h1>
    {#if section === "general"}
      <div class="row">
        <div class="what"><h2 id="lang-h">{t("settings.language")}</h2><p>{t("settings.languageHelp")}</p></div>
        <Segmented label={t("settings.language")} describedby="lang-h" testid="setting-language" value={app.settings.language}
          options={[{ id: "th", label: t("settings.thai") }, { id: "en", label: t("settings.english") }]} onpick={(id) => app.saveSettings({ language: id })} />
      </div>
      <div class="row">
        <div class="what"><h2 id="theme-h">{t("settings.themeLabel")}</h2></div>
        <Segmented label={t("settings.themeLabel")} describedby="theme-h" testid="setting-theme" value={app.settings.theme}
          options={[{ id: "dark", label: t("settings.themeDark") }, { id: "light", label: t("settings.themeLight") }, { id: "system", label: t("settings.themeSystem") }]} onpick={(id) => app.saveSettings({ theme: id })} />
      </div>
      <div class="row">
        <div class="what"><h2 id="size-h">{t("settings.textSize")}</h2></div>
        <TextSizeSwitch describedby="size-h" />
      </div>
      <p class="meta" data-testid="settings-version">{t("settings.version", { version: app.version })}</p>
      <p class="meta">{t("settings.dataDir")}: <code>{dataDir}</code></p>
    {:else if section === "ai"}
      <!-- lane L7; lane L6 adds its own parts above this card -->
      <McpCard />
    {:else}
      <p class="later">{t("settings.later")}</p>
    {/if}
  </div>
</div>

<style>
  .settings { flex: 1; min-height: 0; display: flex; overflow: auto; background: var(--c-bg); }
  .list { flex: none; width: var(--w-rail); display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-6) var(--space-4); border-right: var(--border-w) solid var(--c-border); }
  .item { height: var(--h-control); padding: 0 var(--space-3); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text-muted); font: inherit; font-size: var(--fs-14); text-align: left; cursor: pointer; }
  .item:hover { background: var(--c-surface-sunken); color: var(--c-text); }
  .item.on { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .item:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .content { flex: 1; min-width: 0; max-width: var(--w-content); padding: var(--space-6) var(--space-8); }
  h1 { margin: 0 0 var(--space-6); font-size: var(--fs-20); font-weight: var(--fw-medium); }
  h2 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: var(--space-6); padding: var(--space-4) 0; border-bottom: var(--border-w) solid var(--c-border); }
  .what p { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .meta, .later { margin: var(--space-4) 0 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  code { font-family: var(--font-mono); }
</style>
