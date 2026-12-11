<script lang="ts">
  import type { Snippet } from "svelte";
  /** The app mark on the accent tile. `mark`: the app's own drawing (an <svg>), else the five-petal sakura of Hana Harness. */
  interface Props { size?: "sm" | "md"; mark?: Snippet }
  let { size = "md", mark }: Props = $props();
  const angles = [0, 72, 144, 216, 288];
</script>

<span class="logo {size}" aria-hidden="true">
  {#if mark}{@render mark()}{:else}
  <svg viewBox="0 0 32 32" focusable="false">
    <!-- the five petals span y 3.6 to 27.1 (centre 15.35); 0.65 down puts the flower's bounding box in the middle of the tile -->
    <g class="flower" transform="translate(0 0.65)">
    {#each angles as a}
      <circle class="petal" cx="16" cy="9.2" r="5.6" transform="rotate({a} 16 16)" />
    {/each}
    <circle class="core" cx="16" cy="16" r="3.4" />
    </g>
  </svg>
  {/if}
</span>

<style>
  .logo { display: inline-flex; align-items: center; justify-content: center; flex: none; border-radius: var(--radius-md); background: var(--c-accent); }
  .md { width: var(--space-8); height: var(--space-8); }
  .sm { width: var(--space-6); height: var(--space-6); }
  .logo :global(svg) { width: 78%; height: 78%; }
  .flower { fill: none; }
  .petal { fill: var(--c-on-accent); }
  .core { fill: var(--c-dot-orange); }
</style>
