<script lang="ts">
  import { tx } from "../lib/uiText";
  import { formatNumber } from "../lib/i18n";
  /** A number the user types, with its unit on the right. The number is sent on every keystroke that is a valid number. */
  interface Props { label: string; value: number; unit?: string | null; min?: number | null; max?: number | null; onchange: (v: number) => void; id: string }
  let { label, value, unit = null, min = null, max = null, onchange, id }: Props = $props();
  let text = $state<string | null>(null); // what is typed while the field has focus
  const shown = $derived(text ?? formatNumber(value, value % 1 === 0 ? 0 : 2));

  function oninput(e: Event & { currentTarget: HTMLInputElement }) {
    text = e.currentTarget.value;
    const n = Number(text.replace(/,/g, ""));
    if (text.trim() !== "" && Number.isFinite(n)) onchange(n);
  }
</script>

<div class="field">
  <label for={id}>{label}</label>
  <div class="box">
    <input {id} type="text" inputmode="decimal" value={shown} {oninput} onblur={() => (text = null)} aria-describedby={min !== null || max !== null ? `${id}-range` : undefined} data-testid="number-input" />
    {#if unit}<span class="unit">{unit}</span>{/if}
  </div>
  {#if min !== null || max !== null}
    <span class="sr-only" id="{id}-range">{min !== null ? tx("ui.unit.min", { p1: formatNumber(min) }) : ""} {max !== null ? tx("ui.unit.max", { p1: formatNumber(max) }) : ""}</span>
  {/if}
</div>

<style>
  .field { min-width: 0; }
  label { display: block; font-size: var(--fs-13); color: var(--c-text-subtle); margin-bottom: var(--space-1); line-height: var(--lh-ui); }
  .box {
    display: flex; align-items: center; gap: var(--space-2); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-sm);
    padding: var(--space-1) var(--space-3); background: var(--c-surface);
  }
  .box:focus-within { outline: 2px solid var(--c-focus); outline-offset: 1px; }
  input { flex: 1; min-width: 0; border: 0; background: transparent; outline: none; font-size: var(--fs-14); line-height: var(--lh-ui); font-variant-numeric: tabular-nums; color: var(--c-text); }
  .unit { color: var(--c-text-subtle); font-size: var(--fs-14); white-space: nowrap; }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
</style>
