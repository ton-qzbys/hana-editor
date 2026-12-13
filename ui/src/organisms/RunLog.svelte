<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import { run } from "../lib/run.svelte";
  import { t } from "../lib/i18n";
  import { javaLabel, java } from "../lib/java.svelte";

  const sel = $derived(run.selected ? run.runs[run.selected] : undefined);
  const service = $derived(run.service(run.selected));
  /** A Gradle task run from the Gradle list ("bootJar · order-service"), not a service. */
  const task = $derived(run.taskTitle(run.selected));
  let box: HTMLElement | undefined = $state();
  // follow the end of the log unless the reader scrolled up
  $effect(() => {
    void sel?.lines.length;
    if (box && box.scrollHeight - box.scrollTop - box.clientHeight < 80) box.scrollTop = box.scrollHeight;
  });
</script>

<div class="log" data-testid="run-log">
  {#if task && sel}
    <div class="bar"><p class="head" data-testid="task-head">{task} · Gradle{sel.exited !== null ? ` · ${t("run.ended", { code: sel.exited })}` : ""}</p>
      {#if sel.exited === null}<Button variant="ghost" size="sm" icon="square" label={t("run.taskStop")} onclick={() => run.stop(run.selected!)} testid="task-stop" />{/if}</div>
    <div class="lines" bind:this={box} role="log" aria-label={t("run.logLabel")}>
      {#each sel.lines as l, i (i)}<div class="l {l.level}">{l.text}</div>{/each}
    </div>
  {:else if service && sel}
    <div class="bar"><p class="head">{service.name} · bootRun · {java.project ? `Java ${javaLabel(java.project)}` : ""}{service.chosen.length ? ` · ${t("run.profile", { names: service.chosen.join(", ") })}` : ""}{sel.exited !== null ? ` · ${t("run.ended", { code: sel.exited })}` : ""}</p>
      {#if sel.exited === null}<Button variant="ghost" size="sm" icon="square" label={t("run.stop", { name: service.name })} onclick={() => run.stop(service.id)} testid="log-stop" />{:else}<Button variant="ghost" size="sm" icon="play" label={t("run.start", { name: service.name })} onclick={() => run.start(service.id)} testid="log-start" />{/if}</div>
    <div class="lines" bind:this={box} role="log" aria-label={t("run.logLabel")}>
      {#each sel.lines as l, i (i)}<div class="l {l.level}">{l.text}</div>{/each}
    </div>
  {:else}
    <p class="empty">{t("run.logEmpty")}</p>
  {/if}
</div>

<style>
  .log { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; }
  .bar { display: flex; align-items: center; justify-content: space-between; padding-right: var(--space-2); }
  .head { margin: 0; padding: var(--space-1) var(--space-3); color: var(--c-text-muted); font-family: var(--font-mono); font-size: var(--fs-12); line-height: var(--lh-ui); }
  .lines { flex: 1; min-height: 0; overflow: auto; padding: 0 var(--space-3); font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .l { white-space: pre-wrap; overflow-wrap: anywhere; color: var(--c-text); }
  .l.error { color: var(--c-danger); }
  .l.warn { color: var(--c-warning-text); }
  .l.debug { color: var(--c-text-faint); }
  .empty { margin: 0; padding: var(--space-3); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
</style>
