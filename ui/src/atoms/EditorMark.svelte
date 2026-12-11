<script lang="ts">
  /** Hana Editor's mark on hana-ui's Logo tile (placeholder until the icon pack): a pair of code brackets in one cream line with
   *  a small sakura between them, the same family language as Base and Lens. */
  const angles = [0, 72, 144, 216, 288];
</script>

<svg viewBox="0 0 32 32" focusable="false" aria-hidden="true">
  <g class="line" fill="none" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
    <path d="M10 8L3.5 16 10 24" />
    <path d="M22 8l6.5 8L22 24" />
  </g>
  <g transform="translate(16 16) scale(0.12)">
    {#each angles as a (a)}<ellipse class="petal" cx="0" cy="-17" rx="12" ry="14" transform="rotate({a})" />{/each}
    <circle class="core" r="8" />
  </g>
</svg>

<style>
  .line { stroke: var(--c-on-accent); }
  .petal { fill: var(--c-on-accent); }
  .core { fill: var(--c-dot-orange); }
</style>
