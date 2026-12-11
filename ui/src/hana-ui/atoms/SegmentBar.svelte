<script lang="ts">
  /** A plan as one short bar per step: done = green, the step in progress = half blue, the rest = line grey.
   *  Over 12 steps one continuous bar is easier to read, so it falls back to a plain fill. */
  interface Props { total: number; done: number; /** the current step is running */ running?: boolean; label?: string }
  let { total, done, running = true, label }: Props = $props();
  const MAX = 12;
  const pct = $derived(total ? Math.min(100, (done / total) * 100) : 0);
</script>

<div class="bar" role="progressbar" aria-valuenow={Math.round(pct)} aria-valuemin="0" aria-valuemax="100" aria-label={label}>
  {#if total > MAX}
    <i class="long"><b style:width="{pct}%"></b></i>
  {:else}
    {#each Array.from({ length: total }, (_, k) => k) as k (k)}
      <i class:ok={k < done} class:now={running && k === done}></i>
    {/each}
  {/if}
</div>

<style>
  .bar { display: flex; gap: var(--space-1); }
  i { flex: 1; height: var(--space-1); border-radius: var(--radius-sm); background: var(--c-border); overflow: hidden; }
  .ok { background: var(--c-success); }
  .now { background: linear-gradient(90deg, var(--c-info) 40%, var(--c-border) 40%); }
  .long b { display: block; height: 100%; background: var(--c-success); transition: width var(--dur) var(--ease); }
</style>
