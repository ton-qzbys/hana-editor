<script lang="ts">
  import { onMount } from "svelte";
  import "@xterm/xterm/css/xterm.css";
  import { shortPath, TERM_MIN_H, type TerminalStore } from "../lib/terminal.svelte";
  import { tip } from "../lib/tooltip";
  import Button from "../atoms/Button.svelte";
  import Icon from "../atoms/Icon.svelte";
  import TerminalMenu from "../molecules/TerminalMenu.svelte";

  /** The terminal under the chat panes: tabs, a shell list, the folder, and the screen (xterm.js; the shell runs in the Rust core).
   *  It never says "ready": only a shell that is slow to start shows a "starting" chip. Colours are the `--t-*` tokens and follow the theme. */
  interface Props {
    terminal: TerminalStore;
    /** The app's key for "which folder": passed to `terminal.add`. */
    projectId: string | null;
    /** The app's words, keys `terminal.*` (title, resize, tabs, close, new, pick, starting, collapse, screen, waitnote, copied, helpFor, help, default, settings, reason.*). */
    tx: (key: string, vars?: Record<string, unknown>) => string;
    /** The terminal draws dark in a light app. */
    dark?: boolean;
    /** The profile the "+" button opens (the settings' choice if it is available). */
    defaultId: string;
    /** "Ask for help": why it cannot be used now (greyed, with this tooltip), or null. Omit `onhelp` for an app without it. */
    helpBlocked?: () => string | null;
    helpTip?: string;
    onhelp?: (tabId: string) => void;
    onsettings: () => void;
    /** The combos that collapse the panel ("Ctrl+J"), named in its tooltip. */
    collapseKeys?: string[];
    /** Rows of the page that stay above the panel when it is dragged tall. */
    chrome?: number;
    /** Put the keyboard in the screen when it is shown (a page with other things to type in turns it off). */
    autofocus?: boolean;
    /** Inside another panel (the Editor's bottom panel): no resize grip and no top border, the box fills its parent, and no collapse button. */
    embedded?: boolean;
  }
  let { terminal, projectId, tx, dark = false, defaultId, helpBlocked = () => null, helpTip = "", onhelp, onsettings, collapseKeys, chrome = 280, autofocus = true, embedded = false }: Props = $props();
  let body: HTMLDivElement;
  let menuOpen = $state(false);
  const starting = $derived(terminal.starting);
  const slowTab = $derived(!!starting);

  // the active tab's screen goes into the body (again after the panel was collapsed and opened)
  $effect(() => {
    const id = terminal.activeId;
    if (!id || !body) return;
    terminal.mount(id, body);
    if (autofocus) terminal.focus();
  });
  // the shell follows the box: a new window size, a new panel height
  onMount(() => {
    const ro = new ResizeObserver(() => { if (terminal.activeId) terminal.fit(terminal.activeId); });
    ro.observe(body);
    // the app's theme switch changes data-theme on the page: the terminal takes the new colours
    const mo = new MutationObserver(() => terminal.themeAll());
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    const mq = matchMedia("(prefers-color-scheme: dark)");
    const onScheme = () => terminal.themeAll();
    mq.addEventListener("change", onScheme);
    return () => { ro.disconnect(); mo.disconnect(); mq.removeEventListener("change", onScheme); };
  });

  function maxHeight() { return Math.max(TERM_MIN_H, window.innerHeight - chrome); }
  function dragDown(e: PointerEvent) {
    e.preventDefault();
    const y0 = e.clientY;
    const h0 = terminal.height;
    const move = (m: PointerEvent) => terminal.setHeight(h0 + (y0 - m.clientY), maxHeight());
    const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); window.removeEventListener("pointercancel", up); };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  }
  function gripKey(e: KeyboardEvent) {
    if (e.key === "ArrowUp") { e.preventDefault(); terminal.setHeight(terminal.height + 16, maxHeight()); }
    else if (e.key === "ArrowDown") { e.preventDefault(); terminal.setHeight(terminal.height - 16, maxHeight()); }
  }
  function onTabKey(e: KeyboardEvent) {
    if (!["ArrowRight", "ArrowLeft"].includes(e.key)) return;
    const i = terminal.tabs.findIndex((x) => x.id === terminal.activeId);
    const next = terminal.tabs[(i + (e.key === "ArrowRight" ? 1 : -1) + terminal.tabs.length) % terminal.tabs.length];
    if (!next) return;
    e.preventDefault();
    terminal.select(next.id);
    requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-testid="terminal-tab-${next.id}"]`)?.focus());
  }
  const tipOfHelp = $derived(helpBlocked() ?? helpTip);
</script>

<section class="term" class:embedded data-testid="terminal" data-terminal data-term={dark ? "dark" : undefined} style:height={embedded ? undefined : `${terminal.height}px`} aria-label={tx("terminal.title")}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  {#if !embedded}<div class="grip" role="separator" aria-orientation="horizontal" aria-label={tx("terminal.resize")} tabindex="0" aria-valuemin={TERM_MIN_H} aria-valuemax={maxHeight()} aria-valuenow={terminal.height} data-testid="terminal-resizer" onpointerdown={dragDown} onkeydown={gripKey}></div>{/if}
  <div class="th">
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (← → between the tab buttons inside it) -->
    <div class="tabs" role="group" aria-label={tx("terminal.tabs")} onkeydown={onTabKey}>
      {#each terminal.tabs as tab (tab.id)}
        <div class="tab" class:on={tab.id === terminal.activeId}>
          <button type="button" class="tabbtn" aria-pressed={tab.id === terminal.activeId} data-testid="terminal-tab-{tab.id}" onclick={() => terminal.select(tab.id)}>
            <Icon name="terminal" size="sm" /><span>{tab.name}</span>
          </button>
          {#if tab.failed !== null && onhelp}
            <!-- the last command failed: one quiet chip, gone on the next command or once used -->
            <button type="button" class="help" aria-label={tx("terminal.helpFor", { name: tab.name, code: tab.failed })} aria-disabled={helpBlocked() || terminal.asking ? "true" : undefined} use:tip={tipOfHelp} data-testid="terminal-help-{tab.id}" onclick={() => { if (!helpBlocked() && !terminal.asking) onhelp?.(tab.id); }}><Icon name="chat" size="sm" /><i></i></button>
          {/if}
          <button type="button" class="x" aria-label={tx("terminal.close")} use:tip={tx("terminal.close")} data-testid="terminal-close-{tab.id}" onclick={() => terminal.close(tab.id)}><Icon name="x" size="sm" /></button>
        </div>
      {/each}
    </div>
    <Button variant="ghost" size="sm" icon="plus" label={tx("terminal.new")} testid="terminal-new" onclick={() => terminal.add(projectId)} />
    <span class="pickwrap">
      <Button variant="ghost" size="sm" icon="chevron-down" label={tx("terminal.pick")} testid="terminal-pick" expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)} />
      {#if menuOpen}
        <TerminalMenu profiles={terminal.profiles} {defaultId} onpick={(id) => terminal.add(projectId, id)} {onsettings} {tx} onclose={() => (menuOpen = false)} />
      {/if}
    </span>
    <span class="sp"></span>
    {#if starting}<span class="chip wait" data-testid="terminal-starting"><i></i><span>{tx("terminal.starting", { name: starting.name, s: starting.seconds })}</span></span>{/if}
    {#if terminal.active}<span class="cwd" use:tip={terminal.active.cwd} data-testid="terminal-cwd">{shortPath(terminal.active.cwd)}</span>{/if}
    {#if !embedded}<Button variant="ghost" size="sm" icon="chevron-down" label={tx("terminal.collapse")} keys={collapseKeys} testid="terminal-collapse" onclick={() => (terminal.open = false)} />{/if}
  </div>
  <!-- right click opens the app's menu (copy, paste, ask for help: molecules/ContextMenu.svelte) -->
  <div class="screen" aria-label={tx("terminal.screen")} role="region" data-terminal-screen={terminal.activeId ?? ""} data-testid="terminal-screen">
    <div class="body" bind:this={body}></div>
    {#if slowTab}<p class="note" data-testid="terminal-waitnote">{tx("terminal.waitnote")}</p>{/if}
    {#if terminal.error}<p class="err" role="alert" data-testid="terminal-error">{terminal.error}</p>{/if}
    {#if terminal.copied}<span class="toast" role="status" data-testid="terminal-copied">{tx("terminal.copied")}</span>{/if}
  </div>
</section>

<style>
  .term { position: relative; flex: none; display: flex; flex-direction: column; min-height: 0; border-top: var(--border-w) solid var(--c-border); background: var(--c-surface); }
  .term.embedded { flex: 1; min-height: 0; border-top: 0; }
  .grip { position: absolute; left: 0; right: 0; top: calc(var(--w-handle) / -2); height: var(--w-handle); cursor: row-resize; z-index: var(--z-sticky); touch-action: none; }
  .grip::after { content: ""; position: absolute; left: 0; right: 0; top: 50%; height: var(--border-w); background: transparent; transition: background var(--dur-fast) var(--ease); }
  .grip:hover::after, .grip:focus-visible::after { background: var(--c-accent); }
  .grip:focus-visible { outline: none; }
  .th { min-height: var(--space-10); flex: none; display: flex; align-items: center; gap: var(--space-1); padding: 0 var(--space-3); border-bottom: var(--border-w) solid var(--c-border); background: var(--c-surface); white-space: nowrap; }
  .tabs { display: flex; gap: var(--space-1); min-width: 0; overflow: hidden; }
  .tab { display: flex; align-items: center; border-radius: var(--radius-sm); color: var(--c-text-muted); font-size: var(--fs-13); }
  .tab.on { background: var(--c-surface-sunken); color: var(--c-text); font-weight: var(--fw-medium); }
  .tabbtn { display: flex; align-items: center; gap: var(--space-2); height: var(--h-control-sm); padding: 0 var(--space-2) 0 var(--space-3); border: 0; background: transparent; color: inherit; font: inherit; border-radius: var(--radius-sm); }
  .x { display: grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); padding: 0; border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-muted); }
  .x:hover { background: var(--c-border); color: var(--c-text); }
  .help { position: relative; display: grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); padding: 0; border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-muted); }
  .help:hover { background: var(--c-border); color: var(--c-text); }
  .help[aria-disabled="true"] { cursor: default; }
  .help i { position: absolute; top: var(--space-1); right: var(--space-1); width: calc(var(--space-1) * 1.5); height: calc(var(--space-1) * 1.5); border-radius: var(--radius-full); background: var(--c-danger); }
  .tabbtn:focus-visible, .x:focus-visible, .help:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w-focus) * -1); }
  .pickwrap { position: relative; display: inline-flex; }
  .sp { flex: 1; }
  .chip { display: flex; align-items: center; gap: var(--space-2); font-size: var(--fs-12); color: var(--c-text-muted); padding: 0 var(--space-2); }
  .chip i { width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--c-warning); display: block; }
  .cwd { font-family: var(--font-mono); font-size: var(--fs-12); color: var(--c-text-muted); padding: var(--space-1) var(--space-2); border-radius: var(--radius-sm); background: var(--c-surface-sunken); overflow: hidden; text-overflow: ellipsis; max-width: 40%; }
  .screen { position: relative; flex: 1; min-height: 0; background: var(--t-bg); color: var(--t-fg); padding: var(--space-3) 0 0 var(--space-4); display: flex; }
  .body { flex: 1; min-width: 0; min-height: 0; overflow: hidden; }
  .note { position: absolute; left: var(--space-4); bottom: var(--space-3); margin: 0; color: var(--t-dim); font-size: var(--fs-12); line-height: var(--lh-ui); pointer-events: none; }
  .err { position: absolute; left: var(--space-4); top: var(--space-3); margin: 0; color: var(--t-red); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .toast { position: absolute; right: var(--space-4); bottom: var(--space-3); background: var(--c-surface); color: var(--c-text); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); padding: var(--space-1) var(--space-3); font-size: var(--fs-12); box-shadow: var(--shadow-raised); }
  /* xterm draws its own rows: give them the terminal's font and let the screen fill the box */
  .body :global(.term-host) { width: 100%; height: 100%; }
  .body :global(.xterm) { height: 100%; }
  .body :global(.xterm-viewport) { background-color: var(--t-bg) !important; }
  /* the selection is a layer: the letters are drawn above it, so a selected word stays readable */
  .body :global(.xterm-rows) { position: relative; z-index: var(--z-sticky); }
</style>
