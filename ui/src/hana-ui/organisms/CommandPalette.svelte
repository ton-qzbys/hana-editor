<script lang="ts" module>
  import type { IconName } from "../atoms/Icon.svelte";
  /** One row of the palette. `group` starts a small heading when it changes; `parts` marks the matched letters. */
  export interface PaletteItem {
    id: string;
    label: string;
    /** Quiet words after the label (where it lives). */
    detail?: string;
    /** Words on the right (the kind, a key). */
    hint?: string;
    icon?: IconName;
    group?: string;
    parts?: { text: string; hit: boolean }[];
    /** Set = the row stays in the list greyed and cannot be picked; this is why (its tooltip). From Hana Lens. */
    disabledReason?: string;
  }
</script>

<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { tx } from "../lib/uiText";
  import { dismiss } from "../lib/dismiss";
  import { composing, isMac } from "../lib/keys";
  import Icon from "../atoms/Icon.svelte";
  import PaletteRow from "../molecules/PaletteRow.svelte";

  /** The Ctrl K palette frame: a search box, the app's rows, a foot line. The app filters (`rows` follows `query`) and decides what
   *  a pick does. ↑ ↓ move, Enter picks, Ctrl Enter (⌘ Enter) picks "beside", Esc / outside click close and give the focus back. */
  interface Props {
    query: string;
    rows: PaletteItem[];
    onpick: (row: PaletteItem, beside: boolean) => void;
    onclose: () => void;
    placeholder?: string;
    /** The accessible name of the box and its search field (default "Search"): say what can be found. */
    label?: string;
    /** Under the search box: chips that narrow the search. */
    filters?: Snippet;
    foot?: string;
    empty?: string;
    /** The app draws the row's lead itself (a status icon, a coloured dot). */
    rowLead?: Snippet<[PaletteItem]>;
  }
  let { query = $bindable(), rows, onpick, onclose, placeholder, label, filters, foot, empty, rowLead }: Props = $props();
  let active = $state(0);
  let input: HTMLInputElement | undefined = $state();
  const before = typeof document !== "undefined" && document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
  const close = () => { onclose(); if (before?.isConnected) setTimeout(() => before.focus(), 0); };
  function pick(r: PaletteItem, beside: boolean) { if (r.disabledReason) return; onclose(); onpick(r, beside); }
  /** Page Up / Page Down move this many rows (from Hana Lens). */
  const PAGE = 8;
  function onkey(e: KeyboardEvent) {
    if (composing(e)) return;
    const n = rows.length;
    if (!n) return;
    const move = (to: number) => { e.preventDefault(); active = Math.max(0, Math.min(n - 1, to)); };
    if (e.key === "ArrowDown") { e.preventDefault(); active = (active + 1) % n; }
    else if (e.key === "ArrowUp") { e.preventDefault(); active = (active - 1 + n) % n; }
    else if (e.key === "PageDown") move(active + PAGE);
    else if (e.key === "PageUp") move(active - PAGE);
    else if (e.key === "Home" && (e.ctrlKey || e.metaKey)) move(0);
    else if (e.key === "End" && (e.ctrlKey || e.metaKey)) move(n - 1);
    else if (e.key === "Enter") { e.preventDefault(); pick(rows[Math.min(active, n - 1)], isMac() ? e.metaKey : e.ctrlKey); }
  }
  const uid = $props.id();
  const rowId = (i: number) => `${uid}-row-${i}`;
  $effect(() => { void query; active = 0; });
  void tick().then(() => input?.focus());
</script>

<div class="scrim">
  <div class="box" role="dialog" aria-modal="true" aria-label={label ?? tx("ui.palette.label")} use:dismiss={close} data-testid="palette">
    <div class="search">
      <Icon name="search" />
      <input bind:this={input} bind:value={query} class="q" placeholder={placeholder ?? tx("ui.palette.placeholder")} aria-label={label ?? tx("ui.palette.label")} role="combobox"
        aria-expanded="true" aria-controls="{uid}-list" aria-autocomplete="list" aria-activedescendant={rows.length ? rowId(Math.min(active, rows.length - 1)) : undefined}
        autocomplete="off" spellcheck="false" onkeydown={onkey} data-testid="palette-input" />
    </div>
    {#if filters}<div class="filters">{@render filters()}</div>{/if}
    <div class="list" id="{uid}-list" role="listbox" aria-label={tx("ui.palette.label")}>
      {#each rows as r, i (r.id)}
        {#if r.group && rows[i - 1]?.group !== r.group}<p class="group">{r.group}</p>{/if}
        <PaletteRow id={rowId(i)} active={i === active} hint={r.hint} disabledReason={r.disabledReason} onpick={() => pick(r, false)} onhover={() => (active = i)}>
          {#snippet lead()}{#if rowLead}{@render rowLead(r)}{:else}<Icon name={r.icon ?? "arrow-right"} />{/if}{/snippet}
          {#if r.parts}{#each r.parts as part, j (j)}{#if part.hit}<mark class="hit">{part.text}</mark>{:else}{part.text}{/if}{/each}{:else}{r.label}{/if}{#if r.detail}<span class="what">{" · "}{r.detail}</span>{/if}
        </PaletteRow>
      {:else}
        <p class="empty" role="status">{empty ?? tx("ui.palette.empty", { q: query })}</p>
      {/each}
    </div>
    <p class="foot">{foot ?? tx("ui.palette.hint")}</p>
  </div>
</div>

<style>
  .what { color: var(--c-text-muted); }
  .group { padding: var(--space-2) var(--space-4) 0; font-size: var(--fs-13); line-height: var(--lh-ui); color: var(--c-text-muted); }
  .hit { background: transparent; color: var(--c-accent-strong); font-weight: var(--fw-semibold); }
  .scrim { position: fixed; inset: 0; z-index: var(--z-overlay); display: flex; justify-content: center; align-items: flex-start; padding-top: var(--space-12); background: var(--c-scrim); }
  .box { width: var(--w-palette); max-width: calc(100% - var(--space-8)); display: flex; flex-direction: column; background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-xl); box-shadow: var(--shadow-raised); overflow: hidden; }
  .search { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-5); border-bottom: var(--border-w) solid var(--c-border-strong); color: var(--c-text-muted); }
  .q { flex: 1; min-width: 0; border: 0; background: transparent; padding: var(--space-2) 0; font-size: var(--fs-16); line-height: var(--lh-ui); color: var(--c-text); }
  .q:focus-visible { outline: 0; }
  .q::placeholder { color: var(--c-text-muted); }
  .filters { display: flex; flex-wrap: wrap; gap: var(--space-2); padding: var(--space-2) var(--space-5); border-bottom: var(--border-w) solid var(--c-border); }
  .list { display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-2); max-height: calc(var(--space-12) * 7); overflow-y: auto; }
  .empty { padding: var(--space-4); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .foot { padding: var(--space-2) var(--space-5); border-top: var(--border-w) solid var(--c-border); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
</style>
