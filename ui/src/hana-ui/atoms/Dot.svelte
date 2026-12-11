<script lang="ts">
  interface Props { tone?: "pink" | "blue" | "green" | "orange" | "grey" }
  let { tone = "pink" }: Props = $props();
</script>

<span class="dot {tone}" aria-hidden="true"></span>

<style>
  .dot { display: inline-block; flex: none; width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); }
  .pink { background: var(--c-dot-pink); }
  .blue { background: var(--c-dot-blue); }
  .green { background: var(--c-dot-green); }
  .orange { background: var(--c-dot-orange); }
  .grey { background: var(--c-text-faint); }
</style>
