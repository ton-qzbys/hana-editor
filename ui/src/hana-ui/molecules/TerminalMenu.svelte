<script lang="ts">
  import { tick } from "svelte";
  import { dismiss } from "../lib/dismiss";
  import type { TerminalProfile } from "../lib/terminalTypes";
  import Icon from "../atoms/Icon.svelte";

  /** The shell list of the terminal's "⌄": every shell this computer may offer. One that is missing is greyed and says why.
   *  Opens upward (the panel sits at the bottom). ↑ ↓ move, Enter picks, Esc and a click outside close it (lib/dismiss.ts). */
  interface Props {
    profiles: TerminalProfile[];
    /** The shell the "+" button opens. */
    defaultId: string;
    onpick: (id: string) => void;
    onsettings: () => void;
    onclose: () => void;
    /** The app's words (`terminal.pick`, `terminal.default`, `terminal.settings`, `terminal.reason.*`). */
    tx: (key: string, vars?: Record<string, unknown>) => string;
  }
  let { profiles, defaultId, onpick, onsettings, onclose, tx }: Props = $props();
  let menu: HTMLDivElement;
  const items = () => Array.from(menu?.querySelectorAll<HTMLElement>("[role=menuitem]:not([aria-disabled=true])") ?? []);
  void tick().then(() => items()[0]?.focus());

  function why(p: TerminalProfile): string {
    return p.reason === "bad_path" ? tx("terminal.reason.bad_path") : tx("terminal.reason.not_found", { name: p.name });
  }
  function onkey(e: KeyboardEvent) {
    const list = items();
    const i = list.indexOf(document.activeElement as HTMLElement);
    if (e.key === "ArrowDown") { e.preventDefault(); list[(i + 1) % list.length]?.focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); list[(i - 1 + list.length) % list.length]?.focus(); }
    else if (e.key === "Tab") onclose();
  }
</script>

<div class="menu" role="menu" aria-label={tx("terminal.pick")} tabindex="-1" bind:this={menu} use:dismiss={onclose} onkeydown={onkey} data-testid="terminal-menu">
  {#each profiles as p (p.id)}
    <button type="button" role="menuitem" class="item" class:on={p.id === defaultId} class:off={!p.available} aria-disabled={!p.available} data-testid="terminal-profile-{p.id}" onclick={() => { if (p.available) { onclose(); onpick(p.id); } }}>
      <span class="txt">
        <span class="name">{p.name}{#if p.id === defaultId}&nbsp;<span class="badge">{tx("terminal.default")}</span>{/if}</span>
        <span class="sub">{p.available ? p.path : why(p)}</span>
      </span>
      {#if p.id === defaultId && p.available}<span class="ck"><Icon name="check" size="sm" /></span>{/if}
    </button>
  {/each}
  <div class="hr" role="separator"></div>
  <button type="button" role="menuitem" class="item" data-testid="terminal-settings" onclick={() => { onclose(); onsettings(); }}>
    <Icon name="gear" size="sm" />
    <span class="txt"><span class="name">{tx("terminal.settings")}</span></span>
  </button>
</div>

<style>
  .menu { position: absolute; left: var(--space-2); bottom: calc(100% + var(--space-1)); width: var(--w-menu-wide); max-width: calc(calc(var(--vw) * 100) - var(--space-8)); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); padding: var(--space-2); z-index: var(--z-overlay); display: flex; flex-direction: column; }
  .item { display: flex; align-items: flex-start; gap: var(--space-3); width: 100%; text-align: left; padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .item:hover:not([aria-disabled="true"]), .item:focus-visible { background: var(--c-surface-sunken); }
  .item.on { background: var(--c-accent-soft); }
  .item.off { color: var(--c-text-muted); cursor: not-allowed; }
  .txt { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .sub { color: var(--c-text-subtle); font-size: var(--fs-12); overflow-wrap: anywhere; }
  .item.off .sub { color: var(--c-text-muted); }
  .badge { font-size: var(--fs-12); color: var(--c-accent-text); background: var(--c-accent-soft); border-radius: var(--radius-full); padding: 0 var(--space-2); }
  .item.on .badge { background: var(--c-surface); }
  .ck { margin-left: auto; color: var(--c-accent-text); display: inline-flex; padding-top: var(--space-1); }
  .hr { height: var(--border-w); background: var(--c-border); margin: var(--space-2) 0; }
  .item:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w-focus) * -1); }
</style>
