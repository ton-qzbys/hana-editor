<script lang="ts">
  import { tip } from "../lib/tooltip";
  import Icon, { type IconName } from "./Icon.svelte";
  /** A view / choice switch: one of a few options, always one picked (radio group). Arrow keys move the pick. */
  interface Opt { id: string; label: string; /** with an icon the label is only the name and the tooltip */ icon?: IconName; testid?: string; disabled?: boolean; /** what the choice means, as its tooltip */ about?: string }
  interface Props { options: Opt[]; value: string; onpick: (id: string) => void; label: string; describedby?: string; testid?: string; /** stretch over the full width */ fill?: boolean }
  let { options, value, onpick, label, describedby, testid, fill = false }: Props = $props();
  let group: HTMLElement | undefined = $state();
  function onkeydown(e: KeyboardEvent) {
    if (!["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) return;
    const open = options.filter((o) => !o.disabled);
    const i = open.findIndex((o) => o.id === value);
    const next = e.key === "Home" ? open[0] : e.key === "End" ? open[open.length - 1] : open[(i + (e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1) + open.length) % open.length];
    if (!next) return;
    e.preventDefault();
    onpick(next.id);
    requestAnimationFrame(() => group?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  }
</script>

<div class="seg" class:fill role="radiogroup" aria-label={label} aria-describedby={describedby} tabindex="-1" data-testid={testid} bind:this={group} {onkeydown}>
  {#each options as o (o.id)}
    <button type="button" role="radio" class="opt" class:on={value === o.id} class:icon={!!o.icon} aria-checked={value === o.id} aria-label={o.icon ? o.label : undefined} use:tip={o.icon ? o.label : o.about} tabindex={value === o.id ? 0 : -1} disabled={o.disabled} data-testid={o.testid} onclick={() => onpick(o.id)}>
      {#if o.icon}<Icon name={o.icon} />{:else}{o.label}{/if}
    </button>
  {/each}
</div>

<style>
  .seg { display: inline-flex; align-self: flex-start; gap: var(--space-1); padding: var(--space-1); border-radius: var(--radius-md); background: var(--c-surface-sunken); }
  .fill { display: flex; align-self: stretch; }
  .fill .opt { flex: 1; }
  .opt { display: inline-flex; align-items: center; justify-content: center; min-height: var(--h-control-sm); padding: 0 var(--space-3); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-muted); font-size: var(--fs-13); font-weight: var(--fw-medium); line-height: var(--lh-ui); white-space: nowrap; transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease); }
  .opt.icon { padding: 0 var(--space-2); }
  .opt:hover:not(:disabled) { color: var(--c-text); }
  /* the picked option lifts a hairline above the track instead of a shadow */
  .opt.on { background: var(--c-surface); color: var(--c-text); box-shadow: 0 0 0 var(--border-w) var(--c-border); }
  .opt:disabled { opacity: 0.5; cursor: not-allowed; }
  .opt:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
</style>
