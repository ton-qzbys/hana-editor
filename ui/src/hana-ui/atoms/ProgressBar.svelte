<script lang="ts">
  interface Props { value: number; tone?: "accent" | "success" | "info" | "warning" | "danger" | "neutral"; label?: string }
  let { value, tone = "accent", label }: Props = $props();
  const pct = $derived(Math.max(0, Math.min(100, value)));
</script>

<div class="track" role="progressbar" aria-valuenow={pct} aria-valuemin="0" aria-valuemax="100" aria-label={label}>
  <div class="fill {tone}" style:width="{pct}%"></div>
</div>

<style>
  .track { height: var(--space-1); background: var(--c-border); border-radius: var(--radius-full); overflow: hidden; }
  .fill { height: 100%; border-radius: var(--radius-full); transition: width var(--dur) var(--ease); }
  .accent { background: var(--c-accent); }
  .success { background: var(--c-dot-green); }
  .info { background: var(--c-dot-blue); }
  .warning { background: var(--c-dot-orange); }
  .danger { background: var(--c-danger); }
  /* a share, not a limit: grey so it never reads as a warning */
  .neutral { background: var(--c-text-muted); }
</style>
