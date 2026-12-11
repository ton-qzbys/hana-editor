<script lang="ts">
  import type { Snippet } from "svelte";
  import { tip } from "../lib/tooltip";
  import Icon from "./Icon.svelte";

  /** Our own tick box (the browser's is drawn by the operating system). It is still a real `<input type="checkbox">`, so keyboard, label and screen reader work as usual.
   *  Wrap words in `children` and the whole line is the click target. A disabled box says why with `disabledReason`. */
  interface Props {
    checked?: boolean;
    onchange?: (v: boolean) => void;
    disabled?: boolean;
    disabledReason?: string;
    label?: string;
    testid?: string;
    children?: Snippet;
  }
  let { checked = $bindable(false), onchange, disabled = false, disabledReason, label, testid, children }: Props = $props();
</script>

<label class="cb" class:disabled use:tip={disabled ? disabledReason : undefined}>
  <span class="box">
    <input type="checkbox" bind:checked {disabled} aria-label={children ? undefined : label} onchange={() => onchange?.(checked)} data-testid={testid} />
    <span class="mark" aria-hidden="true"><Icon name="check" size="sm" /></span>
  </span>
  {#if children}<span class="words">{@render children()}</span>{/if}
</label>

<style>
  .cb { display: inline-flex; align-items: flex-start; gap: var(--space-2); cursor: pointer; }
  .cb.disabled { cursor: not-allowed; }
  .box { position: relative; flex: none; width: var(--space-4); height: var(--space-4); margin-top: var(--space-1); }
  input { position: absolute; inset: 0; margin: 0; width: 100%; height: 100%; opacity: 0; cursor: inherit; }
  .mark {
    position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; pointer-events: none; color: transparent;
    background: var(--c-surface); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-sm);
    transition: background var(--dur-fast) var(--ease), border-color var(--dur-fast) var(--ease);
  }
  input:checked + .mark { background: var(--c-accent-strong); border-color: var(--c-accent-strong); color: var(--c-on-accent-strong); }
  input:hover:not(:disabled) + .mark { border-color: var(--c-text-muted); }
  input:checked:hover:not(:disabled) + .mark { background: var(--c-accent-strong-hover); border-color: var(--c-accent-strong-hover); }
  input:focus-visible + .mark { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  input:disabled + .mark { opacity: 0.5; }
  .words { font-size: inherit; line-height: var(--lh-ui); min-width: 0; }
  @media (prefers-reduced-motion: reduce) { .mark { transition: none; } }
</style>
