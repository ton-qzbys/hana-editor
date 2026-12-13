<script lang="ts">
  import "../lib/debugIcons";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { debug } from "../lib/debug.svelte";
  import { dt } from "../lib/debugWords";
  import { keymap } from "../lib/keymap/keymap.svelte";

  /** The row above the code while a session is open (screen 6): Continue / Pause, Step over, Step into, Step out, Restart, Stop. */
  const s = $derived(debug.state);
  const paused = $derived(debug.paused);
  const needPaused = $derived(paused ? undefined : dt("debug.needPaused"));
  const keys = (id: string) => keymap.keyOf(id) || undefined;
</script>

{#if debug.active}
  <div class="bar" role="toolbar" aria-label={dt("debug.titleIdle")} data-testid="debug-toolbar">
    <span class="state" data-testid="debug-state" role="status">{debug.headline()}</span>
    <span class="sep"></span>
    {#if s.status === "running"}
      <Button variant="ghost" size="sm" icon="pause" label={dt("debug.pause")} onclick={() => debug.control("pause")} keys={keys("debug.pause")} testid="debug-pause" />
    {:else}
      <Button variant="ghost" size="sm" icon="play" label={dt("debug.continue")} disabled={!paused} disabledReason={needPaused} onclick={() => debug.control("continue")} keys={keys("debug.start")} testid="debug-continue" />
    {/if}
    <Button variant="ghost" size="sm" icon="step-over" label={dt("debug.stepOver")} disabled={!paused} disabledReason={needPaused} onclick={() => debug.control("next")} keys={keys("debug.stepOver")} testid="debug-step-over" />
    <Button variant="ghost" size="sm" icon="step-into" label={dt("debug.stepInto")} disabled={!paused} disabledReason={needPaused} onclick={() => debug.control("step_in")} keys={keys("debug.stepInto")} testid="debug-step-into" />
    <Button variant="ghost" size="sm" icon="step-out" label={dt("debug.stepOut")} disabled={!paused} disabledReason={needPaused} onclick={() => debug.control("step_out")} keys={keys("debug.stepOut")} testid="debug-step-out" />
    <Button variant="ghost" size="sm" icon="refresh" label={dt("debug.restart")} onclick={() => debug.control("restart")} keys={keys("debug.restart")} testid="debug-restart" />
    <Button variant="ghost" size="sm" icon="square" label={dt("debug.stop")} onclick={() => debug.control("stop")} keys={keys("run.stop")} testid="debug-stop" />
  </div>
{/if}

<style>
  .bar { flex: none; display: flex; align-items: center; gap: var(--space-1); padding: var(--space-1) var(--space-4); background: var(--c-surface); border-bottom: var(--border-w) solid var(--c-border); }
  .state { color: var(--c-text); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .sep { width: var(--border-w); align-self: stretch; margin: var(--space-1) var(--space-2); background: var(--c-border); }
</style>
