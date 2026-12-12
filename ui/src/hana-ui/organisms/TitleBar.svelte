<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { tip, splitKeys } from "../lib/tooltip";
  import { tx } from "../lib/uiText";
  import type { Layout } from "../lib/layout.svelte";
  import { closeWindow, detectOs, minimize, toggleMaximize, watchMaximized } from "../lib/window";
  import { report } from "../lib/report.svelte";
  import Icon from "../atoms/Icon.svelte";
  import Logo from "../atoms/Logo.svelte";
  import SearchField from "../molecules/SearchField.svelte";

  /** The custom window bar (40 px) shared by the Hana apps: logo, sidebar fold, back / forward, where you are (crumb slot),
   *  the Ctrl K search pinned to the middle, the app's own right-side items and the caption buttons.
   *  Windows draws our caption buttons; the Mac keeps its traffic lights (the bar leaves room on the left, no logo). */
  interface Props {
    layout: Layout;
    /** The app's name, for the logo's link and the crumb's first part. */
    appName: string;
    /** The app's own mark inside the logo tile (an <svg>); default the Harness sakura. */
    mark?: Snippet;
    /** Where you are, after the app name. */
    crumb?: Snippet;
    /** Opens the Ctrl K palette; leave out for no search box. */
    onsearch?: () => void;
    searchHint?: string;
    /** The search box's tooltip (default: search everything). */
    searchTip?: string;
    /** Items before the caption buttons (status words, a chip). */
    right?: Snippet;
    onback?: () => void;
    onforward?: () => void;
    /** Where the logo leads; "" = the logo is only a picture (an app without routes). */
    brandHref?: string;
    /** Shows the flag button (Report a problem) left of the caption buttons; the app opens its dialog (`report.open()`). Leave out for no flag. */
    onreport?: () => void;
  }
  let { layout, appName, mark, crumb, onsearch, searchHint, searchTip, right, onback, onforward, brandHref = "#/", onreport }: Props = $props();
  const os = detectOs();
  let maximized = $state(false);
  onMount(() => {
    let stop = () => {};
    watchMaximized((m) => (maximized = m)).then((f) => (stop = f));
    return () => stop();
  });
  const sidebarLabel = $derived(layout.sidebarFloat && !layout.peek ? tx("ui.sidebar.hide") : layout.autoFolded ? tx("ui.sidebar.foldedForRoom") : layout.collapsed ? tx("ui.sidebar.show") : tx("ui.sidebar.hide"));
</script>

<header class="bar" class:mac={os === "mac"} data-testid="titlebar" data-os={os} data-tauri-drag-region aria-label={tx("ui.titlebar.label")}>
  <div class="left" data-tauri-drag-region>
    <div class="ctl" data-tauri-drag-region>
      {#if os !== "mac"}{#if brandHref}<a class="brand" href={brandHref} data-testid="brand" aria-label={appName}><Logo size="sm" {mark} /></a>{:else}<span class="brand" data-testid="brand"><Logo size="sm" {mark} /></span>{/if}{/if}
      <!-- folded, resting the pointer on the button slides the sidebar out over the page for a moment (Tab onto it does not: Enter pins it) -->
      <span class="fold" role="presentation" data-tip-off={layout.peek ? "" : undefined} onpointerenter={(e) => { if (e.pointerType !== "touch") layout.peekEnter(); }} onpointerleave={(e) => { if (e.pointerType !== "touch") layout.peekLeave(); }}>
        <button type="button" class="cap" aria-label={splitKeys(sidebarLabel).words} aria-expanded={!layout.collapsed || layout.sidebarFloat} aria-keyshortcuts="Control+B Meta+B" use:tip={sidebarLabel} data-testid="sidebar-toggle" onclick={() => layout.toggleSidebar()}><Icon name="sidebar" size="sm" /></button>
      </span>
      {#if onback}<button type="button" class="cap" aria-label={tx("ui.titlebar.back")} use:tip={tx("ui.titlebar.back")} data-testid="nav-back" onclick={onback}><Icon name="chevron-left" size="sm" /></button>{/if}
      {#if onforward}<button type="button" class="cap" aria-label={tx("ui.titlebar.forward")} use:tip={tx("ui.titlebar.forward")} data-testid="nav-forward" onclick={onforward}><Icon name="chevron-right" size="sm" /></button>{/if}
    </div>
    <nav class="crumb" aria-label={tx("ui.titlebar.crumb")} data-testid="breadcrumb" data-tauri-drag-region>
      <span class="app">{appName}</span>
      {#if crumb}<span class="sep" aria-hidden="true">/</span>{@render crumb()}{/if}
    </nav>
  </div>

  <!-- pinned to the window's centre: the two side columns are the same width, so the search never moves between pages -->
  <div class="search">{#if onsearch}<SearchField compact guide="search" hint={searchHint} tipText={searchTip} onopen={onsearch} />{/if}</div>

  <div class="right" data-tauri-drag-region>
    {#if right}{@render right()}{/if}
    {#if onreport}<button type="button" class="cap" aria-label={tx("ui.report.flag")} use:tip={tx("ui.report.flag")} aria-busy={report.phase === "capturing"} data-testid="report-flag" onclick={onreport}><Icon name="flag" size="sm" /></button>{/if}
    {#if os !== "mac"}
      <div class="caption" data-testid="caption-buttons">
        <button type="button" class="cap" aria-label={tx("ui.titlebar.minimize")} use:tip={tx("ui.titlebar.minimize")} data-testid="win-minimize" onclick={minimize}><Icon name="minus" size="sm" /></button>
        <button type="button" class="cap" aria-label={maximized ? tx("ui.titlebar.restore") : tx("ui.titlebar.maximize")} use:tip={maximized ? tx("ui.titlebar.restore") : tx("ui.titlebar.maximize")} data-testid="win-maximize" onclick={toggleMaximize}><Icon name={maximized ? "restore" : "square"} size="sm" /></button>
        <button type="button" class="cap close" aria-label={tx("ui.titlebar.close")} use:tip={tx("ui.titlebar.close")} data-testid="win-close" onclick={closeWindow}><Icon name="x" size="sm" /></button>
      </div>
    {/if}
  </div>
</header>

<style>
  .bar { flex: none; container: titlebar / inline-size; display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); align-items: center; height: var(--h-titlebar); background: var(--c-titlebar); border-bottom: var(--border-w) solid var(--c-border); user-select: none; }
  .left { display: flex; align-items: center; gap: var(--space-3); min-width: 0; padding-left: var(--space-2); }
  .bar.mac .left { padding-left: var(--pad-traffic); }
  .ctl { flex: none; display: flex; align-items: center; gap: var(--space-1); }
  .fold { display: inline-flex; }
  .brand { display: inline-flex; align-items: center; justify-content: center; min-width: var(--space-7); min-height: var(--space-7); padding: 0; }
  .crumb { flex: 1; display: flex; align-items: center; gap: var(--space-2); min-width: 0; font-size: var(--fs-13); line-height: var(--lh-ui); color: var(--c-text-muted); white-space: nowrap; }
  .crumb > :global(*) { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .app { flex: none; }
  .sep { flex: none; color: var(--c-text-faint); }
  .crumb :global(.here) { color: var(--c-text); font-weight: var(--fw-medium); }
  /* a third of the bar at most, so the right side never runs over it */
  .search { width: min(calc(var(--w-sidebar) * 1.2), 32cqi); }
  .right { display: flex; align-items: center; justify-content: flex-end; gap: var(--space-2); min-width: 0; padding-left: var(--space-3); }
  .bar.mac .right { padding-right: var(--space-3); }
  .caption { display: flex; align-items: center; gap: var(--space-1); padding-right: var(--space-2); }
  /* the same small rounded hover box as every other icon button in the bar */
  .cap { display: inline-flex; align-items: center; justify-content: center; width: var(--space-7); height: var(--space-7); padding: 0; border: 0; border-radius: var(--radius-md); background: transparent; color: var(--c-text-muted); }
  .cap:hover { background: var(--c-surface-sunken); color: var(--c-text); }
  .cap.close:hover { background: var(--c-danger-soft); color: var(--c-danger); }
</style>
