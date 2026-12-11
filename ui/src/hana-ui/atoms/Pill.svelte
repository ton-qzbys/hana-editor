<script lang="ts">
  import type { Snippet } from "svelte";
  /** `dot` puts the small status dot in front (the status tags of a thread). */
  interface Props { tone?: "accent" | "info" | "success" | "warning" | "danger" | "neutral"; dot?: boolean; children: Snippet }
  let { tone = "neutral", dot = false, children }: Props = $props();
</script>

<span class="pill {tone}">{#if dot}<i class="dot" aria-hidden="true"></i>{/if}{@render children()}</span>

<style>
  .pill {
    display: inline-flex; align-items: center; gap: var(--space-1); padding: 0 var(--space-2);
    border-radius: var(--radius-full); font-size: var(--fs-12); font-weight: var(--fw-medium); line-height: var(--lh-ui); white-space: nowrap;
  }
  .dot { width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: currentColor; }
  .accent { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .info { background: var(--c-info-soft); color: var(--c-info); }
  .success { background: var(--c-success-soft); color: var(--c-success-text); }
  .warning { background: var(--c-warning-soft); color: var(--c-warning-text); }
  .danger { background: var(--c-danger-soft); color: var(--c-danger); }
  .neutral { background: var(--c-surface-sunken); color: var(--c-text-muted); }
</style>
