<script lang="ts">
  interface Props {
    value: number; min: number; max: number; step?: number;
    /** Accessible name (the visible label sits beside it). */
    label: string;
    onchange: (v: number) => void;
    id?: string;
  }
  let { value, min, max, step = 1, label, onchange, id }: Props = $props();
  const fill = $derived(max > min ? Math.min(100, Math.max(0, ((value - min) / (max - min)) * 100)) : 0);
</script>

<input class="slider" type="range" {id} {min} {max} {step} {value} aria-label={label} style="--fill: {fill}%" oninput={(e) => onchange(Number(e.currentTarget.value))} data-testid="slider" />

<style>
  .slider {
    width: 100%; margin: var(--space-3) 0 var(--space-1); appearance: none; background: transparent; height: var(--space-5); cursor: pointer;
  }
  .slider::-webkit-slider-runnable-track {
    height: var(--space-1); border-radius: var(--radius-full);
    background: linear-gradient(to right, var(--c-accent) var(--fill), var(--c-border-strong) var(--fill));
  }
  .slider::-moz-range-track { height: var(--space-1); border-radius: var(--radius-full); background: var(--c-border-strong); }
  .slider::-moz-range-progress { height: var(--space-1); border-radius: var(--radius-full); background: var(--c-accent); }
  .slider::-webkit-slider-thumb {
    appearance: none; width: var(--space-5); height: var(--space-5); margin-top: calc(var(--space-2) * -1); border-radius: var(--radius-full);
    background: var(--c-surface); border: var(--space-1) solid var(--c-accent); box-sizing: border-box; box-shadow: var(--shadow-card);
  }
  .slider::-moz-range-thumb {
    width: var(--space-5); height: var(--space-5); border-radius: var(--radius-full);
    background: var(--c-surface); border: var(--space-1) solid var(--c-accent); box-sizing: border-box; box-shadow: var(--shadow-card);
  }
  .slider:focus-visible { outline: 2px solid var(--c-focus); outline-offset: var(--space-1); border-radius: var(--radius-full); }
</style>
