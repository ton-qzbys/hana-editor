<script lang="ts">
  import { tick } from "svelte";
  import { tx } from "../lib/uiText";
  import { dismiss } from "../lib/dismiss";
  import { revealOnFocus } from "../lib/keepInView";
  import { tip } from "../lib/tooltip";
  import { menuItems, type MenuItem } from "../lib/contextMenu";

  /** The one right-click menu of the app, mounted once (App.svelte). The browser's own menu is always turned off; where this menu
   *  has nothing to offer, nothing opens. Rows come from `lib/contextMenu.ts` (field rows + the app's `addMenuSource`).
   *  Opens at the pointer, kept inside the window; arrows move, Enter picks, Esc and a click outside close it. */
  let at = $state<{ x: number; y: number } | null>(null);
  let rows = $state<MenuItem[]>([]);
  let menu: HTMLDivElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);
  let opener: HTMLElement | null = null;

  async function onContext(e: MouseEvent) {
    // whatever the app does for itself (a row with its own menu) has already run and said so
    if (e.defaultPrevented) return;
    e.preventDefault();
    const el = e.target instanceof Element ? e.target : null;
    const r = menuItems({ el, selection: window.getSelection()?.toString() ?? "" }, { cut: tx("ui.menu.cut"), copy: tx("ui.menu.copy"), paste: tx("ui.menu.paste"), selectAll: tx("ui.menu.selectAll") });
    if (!r.length) { close(false); return; }
    rows = r;
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    // a keyboard-opened menu (Menu key, Shift+F10) has no pointer: use the middle of what has focus
    const box = e.clientX === 0 && e.clientY === 0 && el ? el.getBoundingClientRect() : null;
    at = box ? { x: box.left + box.width / 2, y: box.top + box.height / 2 } : { x: e.clientX, y: e.clientY };
    left = at.x; top = at.y;
    await tick();
    place();
    items()[0]?.focus();
  }
  function place() {
    if (!menu || !at) return;
    const r = menu.getBoundingClientRect();
    const gap = 8;
    left = Math.max(gap, Math.min(at.x, window.innerWidth - r.width - gap));
    top = Math.max(gap, at.y + r.height > window.innerHeight - gap ? at.y - r.height : at.y);
  }
  function close(restore = true) {
    at = null; rows = [];
    if (restore) opener?.focus();
    opener = null;
  }
  const items = () => Array.from(menu?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? []);
  function onkey(e: KeyboardEvent) {
    const list = items();
    const i = list.indexOf(document.activeElement as HTMLElement);
    if (e.key === "ArrowDown") { e.preventDefault(); list[(i + 1) % list.length]?.focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); list[(i - 1 + list.length) % list.length]?.focus(); }
    else if (e.key === "Home") { e.preventDefault(); list[0]?.focus(); }
    else if (e.key === "End") { e.preventDefault(); list[list.length - 1]?.focus(); }
    else if (e.key === "Tab") { e.preventDefault(); close(); }
  }
  async function pick(r: MenuItem) {
    if (r.disabledReason) return;
    close(!r.id.startsWith("field."));
    await r.run();
  }
</script>

<svelte:window oncontextmenu={onContext} />

{#if at}
  <div class="menu" role="menu" aria-label={tx("ui.menu.label")} tabindex="-1" bind:this={menu} style:left="{left}px" style:top="{top}px" use:dismiss={() => close()} onkeydown={onkey} data-testid="context-menu">
    {#each rows as r (r.id)}
      {#if r.separatorBefore}<div class="sep" role="separator"></div>{/if}
      <button type="button" role="menuitem" class="item" use:revealOnFocus data-action={r.id} aria-disabled={r.disabledReason ? "true" : undefined} use:tip={r.disabledReason ?? ""} onclick={() => void pick(r)}>{r.label}</button>
    {/each}
  </div>
{/if}

<style>
  .menu { position: fixed; z-index: calc(var(--z-overlay) + 5); display: flex; flex-direction: column; min-width: calc(var(--w-sidebar) * 0.7); max-width: calc(calc(var(--vw) * 100) - var(--space-6)); padding: var(--space-1); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); }
  .menu:focus-visible { outline: 0; }
  .item { display: flex; align-items: baseline; padding: var(--space-1) var(--space-3); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); text-align: left; font-size: var(--fs-14); line-height: var(--lh-ui); white-space: nowrap; }
  .item:hover, .item:focus-visible { background: var(--c-surface-sunken); outline: 0; }
  .item[aria-disabled="true"] { color: var(--c-text-muted); }
  .sep { height: var(--border-w); margin: var(--space-1) 0; background: var(--c-border); }
</style>
