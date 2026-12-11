<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import { portal } from "../hana-ui/lib/portal";
  import { java, javaLabel, major } from "../lib/java.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";

  const useWords = (w: string) => (w === "helper" ? t("java.use.helper") : w === "run" ? t("java.use.run") : w === "terminal" ? t("java.use.terminal") : t("java.use.outside_terminal"));
  let choosing = $state(false);
  const o = $derived(java.overview);
  const project = $derived(java.project);
  const rows = $derived((o?.uses ?? []).filter((u) => u.what !== "gradle"));
  const outside = $derived(o?.uses.find((u) => u.what === "outside_terminal"));
  const foundLine = $derived((o?.jdks ?? []).map((j) => `${major(j.version)} (${j.vendor})`).join(", "));

  function close() { java.open = false; choosing = false; }
  function openTerminal() { app.bottom = "terminal"; close(); }
</script>

<div class="card" use:portal use:dismiss={close} role="dialog" aria-label={t("java.title")} data-testid="java-card">
  {#if o && project}
    <h2>{t("java.heading", { java: javaLabel(project) })}</h2>
    <p class="sub">{o.wants ? t("java.fromBuild", { n: o.wants }) : t("java.noWish")} · {t("java.oneForAll")}</p>
  {:else}
    <h2>{t("java.none")}</h2>
    <p class="sub">{o?.wants ? t("java.wantsMissing", { n: o.wants }) : t("java.noneHint")}</p>
  {/if}

  {#if o}
    <ul class="rows">
      {#each rows as u (u.what)}
        <li data-testid="java-use-{u.what}">
          <span class="what">{useWords(u.what)}</span>
          <span class="val">{u.java ? t("java.version", { version: u.java }) : t("java.unknown")}</span>
          <span class="ok" class:bad={!u.ok}><Icon name={u.ok ? "check" : "alert"} size="sm" />{u.ok ? t("java.match") : t("java.mismatch")}</span>
        </li>
      {/each}
    </ul>
    {#if outside && !outside.ok}
      <div class="warn" data-testid="java-outside-warning">
        <Icon name="alert" size="sm" />
        <p>{outside.java ? t("java.outsideWarn", { version: outside.java }) : t("java.outsideNone")}</p>
        <Button variant="secondary" size="sm" onclick={openTerminal} testid="java-open-terminal">{t("java.openTerminal")}</Button>
      </div>
    {/if}
    <div class="foot">
      <span>{t("java.found", { list: foundLine || t("java.noneFound") })}</span>
      <Button variant="ghost" size="sm" onclick={() => (choosing = !choosing)} expanded={choosing} testid="java-change">{t("java.change")}</Button>
    </div>
    {#if choosing}
      <ul class="pick" data-testid="java-pick">
        {#each o.jdks as j (j.path)}
          <li>
            <button type="button" class:on={j.path === o.project_java} onclick={async () => { await java.choose(j.path); choosing = false; }} data-testid="java-pick-{major(j.version)}">
              <span class="n">{javaLabel(j)}</span><span class="p">{j.path}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .card { position: fixed; left: var(--w-activity); bottom: var(--h-statusbar); z-index: var(--z-overlay); width: var(--w-java-card); max-width: calc(100vw - var(--w-activity)); max-height: 80vh; overflow: auto; padding: var(--pad-card); display: flex; flex-direction: column; gap: var(--gap-card); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); box-shadow: var(--shadow-raised); }
  h2 { margin: 0; font-size: var(--fs-16); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .sub { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .rows { margin: 0; padding: 0; list-style: none; border-top: var(--border-w) solid var(--c-border); }
  .rows li { display: grid; grid-template-columns: 1fr 1.4fr auto; gap: var(--space-3); align-items: center; padding: var(--space-2) 0; border-bottom: var(--border-w) solid var(--c-border); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .what { color: var(--c-text); }
  .val { color: var(--c-text-muted); font-family: var(--font-mono); font-size: var(--fs-13); }
  .ok { display: inline-flex; align-items: center; gap: var(--space-1); color: var(--c-success-text); }
  .ok.bad { color: var(--c-warning-text); }
  .warn { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3); border-radius: var(--radius-md); background: var(--c-warning-soft); color: var(--c-warning-text); }
  .warn p { flex: 1; margin: 0; font-size: var(--fs-14); line-height: var(--lh-ui); }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .pick { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--space-1); }
  .pick button { width: 100%; display: flex; justify-content: space-between; gap: var(--space-3); padding: var(--space-2) var(--space-3); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); cursor: pointer; text-align: left; }
  .pick button:hover { background: var(--c-surface-sunken); }
  .pick button.on { border-color: var(--c-accent); background: var(--c-accent-soft); color: var(--c-accent-text); }
  .p { color: var(--c-text-muted); font-family: var(--font-mono); font-size: var(--fs-12); overflow-wrap: anywhere; }
</style>
