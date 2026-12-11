<script lang="ts" module>
  export type StatusShape = "working" | "waiting" | "done" | "failed" | "queued";
</script>

<script lang="ts">
  import { tx } from "../lib/uiText";
  import Icon from "./Icon.svelte";

  /** One shape per state, so colour is never the only signal: ring = working, dot with halo = waits for the person, ✓ = done,
   *  dashed = queued or stopped, ✕ = failed. `label` is the spoken state (the app's own words win over hana-ui's). */
  interface Props { status: StatusShape; label?: string }
  let { status, label }: Props = $props();
  const shape = $derived(status === "working" ? "ring" : status === "waiting" ? "halo" : status === "done" ? "check" : status === "failed" ? "x" : "dashed");
</script>

<span class="status {shape}" role="img" aria-label={label ?? tx(`ui.status.${status}`)} data-shape={shape}>
  {#if shape === "halo"}<span class="core"></span>{:else if shape === "check"}<Icon name="check" />{:else if shape === "x"}<Icon name="x" />{/if}
</span>

<style>
  .status { flex: none; display: inline-flex; align-items: center; justify-content: center; width: var(--space-4); height: var(--space-4); border-radius: var(--radius-full); box-sizing: border-box; }
  .ring { border: calc(var(--border-w) * 2) solid var(--c-border-strong); border-top-color: var(--c-info); animation: spin var(--dur-spin) var(--ease-linear) infinite; }
  .dashed { border: calc(var(--border-w) * 2) dashed var(--c-text-faint); }
  .halo { background: var(--c-accent-soft); }
  .core { width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--c-accent); }
  .check { color: var(--c-success); }
  .x { color: var(--c-danger); }
  @media (prefers-reduced-motion: reduce) { .ring { animation: none; } }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
