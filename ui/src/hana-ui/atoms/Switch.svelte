<script lang="ts">
  import { tip } from "../lib/tooltip";
  interface Props { checked: boolean; label: string; onchange: (v: boolean) => void; disabled?: boolean; disabledReason?: string; testid?: string }
  let { checked, label, onchange, disabled = false, disabledReason, testid }: Props = $props();
</script>

<!-- the button is the 40x32 hit area; the track inside is the small drawn switch (32x20) -->
<button type="button" class="switch" role="switch" aria-checked={checked} aria-label={label} use:tip={disabled && disabledReason ? disabledReason : label} {disabled} onclick={() => onchange(!checked)} data-testid={testid ?? "switch"}>
  <span class="track"><span class="knob"></span></span>
</button>

<style>
  .switch { flex-shrink: 0; display: inline-flex; align-items: center; justify-content: center; width: var(--space-10); height: var(--space-8); padding: 0; background: transparent; border: 0; border-radius: var(--radius-full); }
  .track { position: relative; width: var(--space-8); height: var(--space-5); border-radius: var(--radius-full); background: var(--c-border-strong); transition: background var(--dur-fast) var(--ease); }
  .switch[aria-checked="true"] .track { background: var(--c-accent-strong); }
  .knob {
    position: absolute; top: calc(var(--border-w) * 2); left: calc(var(--border-w) * 2); width: var(--space-4); height: var(--space-4); border-radius: var(--radius-full);
    background: var(--c-on-accent); transition: transform var(--dur-fast) var(--ease);
  }
  .switch[aria-checked="true"] .knob { background: var(--c-on-accent-strong); transform: translateX(var(--space-3)); }
  .switch:disabled { opacity: 0.5; cursor: not-allowed; }
  .switch:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  @media (prefers-reduced-motion: reduce) { .track, .knob { transition: none; } }
</style>
