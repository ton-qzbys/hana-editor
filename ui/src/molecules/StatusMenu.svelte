<script lang="ts">
  import StatusItem from "../hana-ui/molecules/StatusItem.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import { portal } from "../hana-ui/lib/portal";

  /** A status-bar item that opens a short list above itself (the file's encoding, its line ending). Esc and a click outside close it;
   *  arrows move, Enter picks; the chosen row has a tick. */
  interface Props { words: string; tipText: string; label: string; options: { value: string; label: string }[]; value: string; onpick: (v: string) => void; testid: string }
  let { words, tipText, label, options, value, onpick, testid }: Props = $props();
  let open = $state(false);
  let list: HTMLUListElement | undefined = $state();
  let wrap: HTMLSpanElement | undefined = $state();
  /** The list sits above the item, in <body>: the status bar clips what is drawn outside it. */
  let at = $state({ right: 0, bottom: 0 });
  function toggle() {
    if (!open && wrap) { const r = wrap.getBoundingClientRect(); at = { right: window.innerWidth - r.right, bottom: window.innerHeight - r.top }; }
    open = !open;
  }

  $effect(() => { if (open) list?.querySelector<HTMLElement>('[aria-checked="true"], button')?.focus(); });
  function key(e: KeyboardEvent) {
    const items = [...(list?.querySelectorAll<HTMLElement>("button") ?? [])];
    const i = items.indexOf(document.activeElement as HTMLElement);
    if (e.key === "ArrowDown") { e.preventDefault(); items[(i + 1) % items.length]?.focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); items[(i - 1 + items.length) % items.length]?.focus(); }
  }
</script>

<span class="wrap" bind:this={wrap}>
  <StatusItem {words} {tipText} on={open} onclick={toggle} {testid} />
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys move between the rows; the rows are the buttons) -->
    <ul class="pop" role="listbox" use:portal style:right="{at.right}px" style:bottom="{at.bottom}px" aria-label={label} use:dismiss={() => (open = false)} onkeydown={key} data-testid="{testid}-list">
      {#each options as o (o.value)}
        <li role="presentation"><button type="button" role="option" aria-selected={o.value === value} aria-checked={o.value === value} data-testid="{testid}-{o.value}" onclick={() => { onpick(o.value); open = false; }}>
          <span class="tick">{#if o.value === value}<Icon name="check" size="sm" />{/if}</span>{o.label}
        </button></li>
      {/each}
    </ul>
  {/if}
</span>

<style>
  .wrap { position: relative; display: inline-flex; }
  .pop { position: fixed; margin-bottom: var(--space-2); z-index: var(--z-overlay); min-width: max-content; padding: var(--space-1); list-style: none; background: var(--c-surface); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); }
  button { display: flex; align-items: center; gap: var(--space-2); width: 100%; min-height: var(--h-control-sm); padding: 0 var(--space-3) 0 var(--space-1); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-13); white-space: nowrap; cursor: pointer; }
  button:hover { background: var(--c-surface-sunken); }
  button:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .tick { display: inline-grid; place-items: center; width: var(--space-4); }
</style>
