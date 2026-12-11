<script lang="ts">
  import GeneralSection from "./settings/GeneralSection.svelte";
  import EditorSection from "./settings/EditorSection.svelte";
  import ThemeSection from "./settings/ThemeSection.svelte";
  import KeysSection from "./settings/KeysSection.svelte";
  import HelpersSection from "./settings/HelpersSection.svelte";
  import JavaSection from "./settings/JavaSection.svelte";
  import AiSection from "./settings/AiSection.svelte";
  import HarnessSection from "./settings/HarnessSection.svelte";
  import LaterSection from "./settings/LaterSection.svelte";
  import { t, type MsgKey } from "../lib/i18n";
  import { app } from "../lib/state.svelte";

  /** The settings frame: a list of sections on the left, the section on the right. Each section is its own file in `settings/`, so a lane
   *  fills its page without touching the others (Helpers: L3, Java: L4, AI + Harness: L6, Git + Terminal: L5; General, Editor, Themes,
   *  Keys: L8). */
  type Section = "general" | "editor" | "theme" | "keys" | "helpers" | "java" | "ai" | "harness" | "git" | "terminal";
  const SECTIONS: { id: Section; word: MsgKey }[] = [
    { id: "general", word: "settings.general" }, { id: "editor", word: "settings.editor" }, { id: "theme", word: "settings.theme" },
    { id: "keys", word: "settings.keys" }, { id: "helpers", word: "settings.helpers" }, { id: "java", word: "settings.java" },
    { id: "ai", word: "settings.ai" }, { id: "harness", word: "settings.harness" }, { id: "git", word: "settings.git" }, { id: "terminal", word: "settings.terminal" },
  ];
  let section = $state<Section>("general");
  $effect(() => { const want = app.settingsSection; if (want && SECTIONS.some((s) => s.id === want)) { section = want as Section; app.settingsSection = null; } });
</script>

<div class="settings" data-testid="settings-page">
  <nav class="list" aria-label={t("settings.sections")}>
    {#each SECTIONS as s (s.id)}
      <button type="button" class="item" class:on={section === s.id} aria-current={section === s.id ? "page" : undefined} data-testid="settings-{s.id}" onclick={() => (section = s.id)}>{t(s.word)}</button>
    {/each}
  </nav>
  <div class="content">
    <h1>{t(SECTIONS.find((s) => s.id === section)!.word)}</h1>
    {#if section === "general"}<GeneralSection />
    {:else if section === "editor"}<EditorSection />
    {:else if section === "theme"}<ThemeSection />
    {:else if section === "keys"}<KeysSection />
    {:else if section === "helpers"}<HelpersSection />
    {:else if section === "java"}<JavaSection />
    {:else if section === "ai"}<AiSection />
    {:else if section === "harness"}<HarnessSection />
    {:else if section === "git"}<LaterSection words={t("settings.git.later")} />
    {:else}<LaterSection words={t("settings.terminal.later")} />{/if}
  </div>
</div>

<style>
  .settings { flex: 1; min-height: 0; display: flex; overflow: auto; background: var(--c-bg); }
  .list { flex: none; width: var(--w-rail); display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-6) var(--space-4); border-right: var(--border-w) solid var(--c-border); }
  .item { height: var(--h-control); padding: 0 var(--space-3); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text-muted); font: inherit; font-size: var(--fs-14); text-align: left; cursor: pointer; }
  .item:hover { background: var(--c-surface-sunken); color: var(--c-text); }
  .item.on { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .item:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .content { flex: 1; min-width: 0; max-width: var(--w-settings); padding: var(--space-6) var(--space-8); }
  h1 { margin: 0 0 var(--space-6); font-size: var(--fs-20); font-weight: var(--fw-medium); }
</style>
