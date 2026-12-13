<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Checkbox from "../hana-ui/atoms/Checkbox.svelte";
  import Dot from "../hana-ui/atoms/Dot.svelte";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import { run } from "../lib/run.svelte";
  import { t } from "../lib/i18n";

  /** The Spring Boot services of the open folder (screen 4 / 4b): state dot, name, port, the profiles chosen for it, Run / Stop. */
  const profileWords = (id: string) => { const c = run.service(id)?.chosen ?? []; return c.length ? c.join(", ") : t("run.noProfile"); };
</script>

<div class="list" data-testid="service-list">
  <h3>{t("run.services")}</h3>
  {#if run.error}
    <p class="note" data-testid="run-error">{run.error === "engine.alreadyRunning" ? t("engine.alreadyRunning") : run.error === "engine.gradleStart" ? t("engine.gradleStart") : t("run.failed")}</p>
  {:else if !run.services.length}
    <p class="note" data-testid="run-empty">{t("run.none")}</p>
  {/if}
  <ul>
    {#each run.services as s (s.id)}
      <li class:sel={run.selected === s.id} data-testid="service-{s.id}">
        <button type="button" class="row" onclick={() => (run.selected = s.id)}>
          <Dot tone={run.running(s.id) ? "green" : "grey"} />
          <span class="name dw-ellipsis">{s.name}</span>
          {#if s.port}<span class="port">:{s.port}</span>{/if}
        </button>
        <div class="acts">
          <button type="button" class="prof dw-ellipsis" onclick={() => (run.profileFor = run.profileFor === s.id ? null : s.id)} aria-expanded={run.profileFor === s.id} data-testid="profile-{s.id}">{t("run.profile", { names: profileWords(s.id) })}</button>
          {#await import("./DebugStartButton.svelte") then m}<m.default service={s} busy={run.running(s.id)} />{/await}
          {#if run.running(s.id)}
            <Button variant="ghost" size="sm" icon="square" label={t("run.stop", { name: s.name })} onclick={() => run.stop(s.id)} testid="stop-{s.id}" />
          {:else}
            <Button variant="ghost" size="sm" icon="play" label={t("run.start", { name: s.name })} onclick={() => run.start(s.id)} testid="start-{s.id}" />
          {/if}
        </div>
        {#if run.profileFor === s.id}
          <div class="pop" use:dismiss={() => (run.profileFor = null)} role="dialog" aria-label={t("run.profileTitle", { name: s.name })} data-testid="profile-pop">
            <p class="hint">{t("run.profileTitle", { name: s.name })}</p>
            {#if s.profiles.length}
              {#each s.profiles as p (p)}
                <div class="opt"><Checkbox checked={s.chosen.includes(p)} onchange={() => run.toggleProfile(s.id, p)} testid="profile-opt-{p}">{p}</Checkbox></div>
              {/each}
            {:else}<p class="hint">{t("run.noProfiles")}</p>{/if}
            <p class="hint">{t("run.profileHelp")}</p>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .list { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; }
  h3 { margin: 0; padding: var(--space-1) var(--space-2); font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  ul { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--space-1); }
  li { position: relative; border-radius: var(--radius-md); }
  li.sel { background: var(--c-surface-sunken); }
  .row { width: 100%; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2); border: 0; background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .name { flex: 1; min-width: 0; }
  .port { color: var(--c-text-muted); font-family: var(--font-mono); font-size: var(--fs-12); }
  .acts { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); padding: 0 var(--space-2) var(--space-1) var(--space-6); }
  .prof { flex: 1; min-width: 0; border: 0; background: transparent; padding: 0; color: var(--c-text-muted); font: inherit; font-size: var(--fs-12); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .prof:hover { color: var(--c-text); }
  .pop { position: absolute; left: var(--space-6); top: 100%; z-index: var(--z-overlay); width: var(--w-profile-pop); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); }
  .hint { margin: 0; color: var(--c-text-muted); font-size: var(--fs-12); line-height: var(--lh-ui); }
  .opt { font-size: var(--fs-14); }
  .note { margin: 0; padding: var(--space-1) var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
</style>
