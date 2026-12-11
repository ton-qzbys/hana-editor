<script lang="ts">
  import Icon, { type IconName } from "../hana-ui/atoms/Icon.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { app, type SideView } from "../lib/state.svelte";
  import { t, type MsgKey } from "../lib/i18n";

  /** The thin rail on the far left: Files, Search, Git, Run, then the AI panel and Settings at the bottom. */
  const VIEWS: { id: SideView; icon: IconName; word: MsgKey }[] = [
    { id: "explorer", icon: "file", word: "nav.explorer" },
    { id: "search", icon: "search", word: "nav.search" },
    { id: "git", icon: "branch", word: "nav.git" },
    { id: "run", icon: "play", word: "nav.run" },
  ];
  function pick(id: SideView) { app.side = id; app.page = "editor"; }
</script>

<nav class="rail" aria-label={t("app.name")} data-testid="activity-rail">
  {#each VIEWS as v (v.id)}
    <button type="button" class="btn" class:on={app.page === "editor" && app.side === v.id} aria-label={t(v.word)} aria-pressed={app.page === "editor" && app.side === v.id} use:tip={t(v.word)} data-testid="rail-{v.id}" onclick={() => pick(v.id)}><Icon name={v.icon} /></button>
  {/each}
  <span class="gap"></span>
  <button type="button" class="btn" class:on={app.rightOpen} aria-label={t("nav.ai")} aria-pressed={app.rightOpen} use:tip={t("nav.ai")} data-testid="rail-ai" onclick={() => (app.rightOpen = !app.rightOpen)}><Icon name="spark" /></button>
  <button type="button" class="btn" class:on={app.page === "settings"} aria-label={t("nav.settings")} aria-pressed={app.page === "settings"} use:tip={t("nav.settings")} data-testid="rail-settings" onclick={() => (app.page = app.page === "settings" ? "editor" : "settings")}><Icon name="gear" /></button>
</nav>

<style>
  .rail { flex: none; width: var(--w-activity); display: flex; flex-direction: column; align-items: center; gap: var(--space-1); padding: var(--space-2) 0; background: var(--c-surface); border-right: var(--border-w) solid var(--c-border); }
  .gap { flex: 1; }
  .btn { display: grid; place-items: center; width: var(--h-control); height: var(--h-control); border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text-muted); cursor: pointer; }
  .btn:hover { background: var(--c-surface-sunken); color: var(--c-text); }
  .btn.on { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .btn:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
</style>
