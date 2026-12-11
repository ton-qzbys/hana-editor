<script lang="ts">
  import { composing } from "../lib/keys";
  import { tick, type Snippet } from "svelte";
  import { dismiss } from "../lib/dismiss";
  import { keepInView } from "../lib/keepInView";
  import { portal } from "../lib/portal";
  import { nextByTyping } from "../lib/typeahead";
  import Icon from "./Icon.svelte";
  import { tip } from "../lib/tooltip";

  /** Our own drop-down (the browser's list is drawn by the operating system). A button that opens a listbox in our font, radius and shadow;
   *  the chosen row has a tick. Arrows, Home/End, typing a few letters, Enter and Esc work; Esc and a click outside close it (lib/dismiss.ts). */
  interface Opt { value: string; label: string; /** a second, quieter line under the label */ detail?: string; /** set = the row is greyed and cannot be picked; this is why (shown as its second line) */ reason?: string; /** a short word after the name, on the row and on the button while chosen (e.g. "can't be used right now") */ flag?: string }
  interface Props { value: string; options: Opt[]; label: string; onchange?: (v: string) => void; /** called each time the list opens (a caller can load the options then) */ onopen?: () => void; id?: string; fill?: boolean; disabled?: boolean; testid?: string; /** the list is wider than the button (rows with a second line) */ wide?: boolean; /** a round accent pill instead of a field (a quiet label that can be changed) */ chip?: boolean; /** words or an icon before the chosen name on the button */ lead?: Snippet; /** shown quietly on the button while nothing is chosen */ placeholder?: string; /** set = a search field at the top of the list filters the rows by their name; this is its label (long lists such as branches) */ search?: string; /** rows kept at the end of the list whatever is typed (e.g. "a new branch…") */ pinned?: string[] }
  let { value = $bindable(), options: all, label, onchange, onopen, id, fill = false, disabled = false, testid, wide = false, chip = false, lead, placeholder = "", search, pinned = [] }: Props = $props();
  let query = $state("");
  let searchEl: HTMLInputElement | undefined = $state();
  /** with a search field, only the rows whose name holds the typed words (pinned rows always stay) */
  const options = $derived(search && query.trim() ? all.filter((o) => pinned.includes(o.value) || o.label.toLowerCase().includes(query.trim().toLowerCase())) : all);

  const uid = `dd-${Math.random().toString(36).slice(2, 8)}`;
  let open = $state(false);
  let active = $state(0);
  let trigger: HTMLButtonElement | undefined = $state();
  let pos = $state({ left: 0, top: 0, width: 0, maxH: 0, up: false });
  let typed = "";
  let typedAt = 0;
  const current = $derived(all.find((o) => o.value === value));

  function place() {
    if (!trigger) return;
    const r = trigger.getBoundingClientRect();
    const gap = 4;
    const below = window.innerHeight - r.bottom - gap - 8;
    const above = r.top - gap - 8;
    const want = Math.min(options.length * 36 + 8, 320);
    const up = below < want && above > below;
    pos = { left: r.left, top: up ? r.top - gap : r.bottom + gap, width: r.width, maxH: Math.max(96, up ? above : below), up };
  }
  async function show() {
    if (disabled) return;
    place();
    active = Math.max(0, options.findIndex((o) => o.value === value));
    open = true;
    query = "";
    onopen?.();
    await tick();
    keepOnScreen();
    searchEl?.focus();
  }
  let pop: HTMLElement | undefined = $state();
  /** a wide list under a button near the right edge moves left so it stays inside the window */
  function keepOnScreen() {
    if (!pop) return;
    const w = pop.getBoundingClientRect().width;
    const room = window.innerWidth - 8;
    if (pos.left + w > room) pos = { ...pos, left: Math.max(8, room - w) };
  }
  function close(focusBack = true) { open = false; if (focusBack) trigger?.focus(); }
  function pick(i: number) {
    const o = options[i];
    if (!o || o.reason) return;
    const changed = o.value !== value;
    value = o.value;
    close();
    if (changed) onchange?.(o.value);
  }
  function key(e: KeyboardEvent) {
    if (composing(e)) return;
    const k = e.key;
    if (!open) {
      if (k === "ArrowDown" || k === "ArrowUp" || k === "Enter" || k === " ") { e.preventDefault(); void show(); }
      return;
    }
    // typing in the search field types; the arrows, Enter and Esc still move and pick in the list
    if (search && e.target instanceof HTMLInputElement && (k === " " || k.length === 1)) return;
    if (k === "ArrowDown") { e.preventDefault(); active = (active + 1) % options.length; }
    else if (k === "ArrowUp") { e.preventDefault(); active = (active - 1 + options.length) % options.length; }
    else if (k === "Home") { e.preventDefault(); active = 0; }
    else if (k === "End") { e.preventDefault(); active = options.length - 1; }
    else if (k === "Enter" || k === " ") { e.preventDefault(); pick(active); }
    else if (k === "Tab") close(false);
    else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const now = performance.now();
      typed = now - typedAt > 700 ? k : typed + k;
      typedAt = now;
      const i = nextByTyping(options.map((o) => o.label), typed, active);
      if (i >= 0) active = i;
    }
  }
  const outside = () => { const e = window.event; open = false; if (e?.type === "keydown") trigger?.focus(); };
</script>

<span class="dd" class:fill>
  <button type="button" class="trigger" class:chip bind:this={trigger} {id} role="combobox" aria-label={label} aria-haspopup="listbox" data-value={value} aria-expanded={open} aria-controls={open ? `${uid}-list` : undefined} aria-activedescendant={open ? `${uid}-${active}` : undefined} {disabled} onkeydown={key} onclick={() => (open ? close() : void show())} data-testid={testid}>
    {#if lead}<span class="lead">{@render lead()}</span>{/if}{#if current}<span class="cur truncate">{current.label}</span>{:else}<span class="cur ph truncate">{placeholder}</span>{/if}{#if current?.flag}<span class="flag-ico" use:tip={current.flag} data-testid="dropdown-flag" data-flag={current.flag}><Icon name="info" size="sm" /><span class="sr">{current.flag}</span></span>{/if}<Icon name="chevron-down" size="sm" />
  </button>
  {#if open}
    <div class="pop" bind:this={pop} id="{uid}-list" role="listbox" style:left="{pos.left}px" style:top="{pos.up ? "auto" : `${pos.top}px`}" style:bottom={pos.up ? `${window.innerHeight - pos.top}px` : "auto"} style:min-width={wide ? `max(${pos.width}px, calc(var(--space-12) * 8))` : `${pos.width}px`} style:max-height="{pos.maxH}px" style:max-width="calc(calc(var(--vw) * 100) - var(--space-4))" use:portal use:dismiss={outside} data-testid="dropdown-list">
      {#if search}
        <div class="find"><Icon name="search" size="sm" /><input bind:this={searchEl} type="text" bind:value={query} aria-label={search} placeholder={search} spellcheck="false" onkeydown={key} oninput={() => (active = 0)} data-testid="dropdown-search" /></div>
      {/if}
      {#each options as o, i (o.value)}
        {#if pinned.includes(o.value) && i > 0 && !pinned.includes(options[i - 1].value)}<hr class="sep" />{/if}
        <!-- svelte-ignore a11y_click_events_have_key_events (the keys are handled on the trigger, which keeps the focus) -->
        <div role="option" tabindex="-1" id="{uid}-{i}" class="opt" class:active={i === active} aria-selected={o.value === value} aria-disabled={o.reason ? true : undefined} class:off={!!o.reason} data-value={o.value} use:keepInView={i === active} onpointermove={() => (active = i)} onpointerdown={(e) => e.preventDefault()} onclick={() => pick(i)}>
          {#if o.detail || o.reason}
            <span class="two"><span class="t">{o.label}{#if o.flag}<span class="flag">{` · ${o.flag}`}</span>{/if}</span><span class="d">{o.reason ?? o.detail}</span></span>
          {:else}
            <span class="t">{o.label}{#if o.flag}<span class="flag">{` · ${o.flag}`}</span>{/if}</span>
          {/if}
          {#if o.value === value}<Icon name="check" size="sm" />{/if}
        </div>
      {/each}
    </div>
  {/if}
</span>

<style>
  .dd { display: inline-block; max-width: 100%; }
  .dd.fill { display: block; width: 100%; }
  .trigger {
    display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); width: 100%; min-height: var(--h-control-sm); padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-sm); background: var(--c-surface); color: var(--c-text-subtle); font-size: var(--fs-13); line-height: var(--lh-ui); text-align: left;
  }
  .fill .trigger { color: var(--c-text); font-size: var(--fs-14); padding-inline-start: var(--space-3); }
  .trigger:hover:not(:disabled) { border-color: var(--c-text-muted); }
  .trigger[aria-expanded="true"] { border-color: var(--c-text-muted); }
  .trigger:disabled { opacity: 0.5; cursor: not-allowed; }
  .cur { min-width: 0; flex: 1; }
  .lead { flex: none; display: inline-flex; align-items: center; gap: var(--space-1); }
  .trigger.chip { width: auto; justify-content: flex-start; border-color: var(--c-accent); border-radius: var(--radius-full); background: var(--c-accent-soft); color: var(--c-accent-text); font-weight: var(--fw-medium); }
  .trigger.chip:hover:not(:disabled), .trigger.chip[aria-expanded="true"] { border-color: var(--c-accent-strong); }
  .pop {
    position: fixed; z-index: var(--z-overlay); overflow-y: auto; overscroll-behavior: contain; padding: var(--space-1);
    background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised);
  }
  .opt { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); padding: var(--space-1) var(--space-3); border-radius: var(--radius-sm); font-size: var(--fs-14); line-height: var(--lh-ui); color: var(--c-text); cursor: pointer; }
  .opt.active { background: var(--c-surface-sunken); }
  .two { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; }
  .d { font-size: var(--fs-13); line-height: var(--lh-ui); color: var(--c-text-muted); font-weight: var(--fw-regular); }
  .flag-ico { flex: none; display: inline-flex; color: var(--c-warning-text); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
  .flag { color: var(--c-text-muted); font-weight: var(--fw-regular); }
  .opt.off { cursor: not-allowed; }
  .ph { color: var(--c-text-muted); }
  .find { position: sticky; top: calc(var(--space-1) * -1); z-index: var(--z-sticky); display: flex; align-items: center; gap: var(--space-2); margin: calc(var(--space-1) * -1) calc(var(--space-1) * -1) var(--space-1); padding: var(--space-2) var(--space-3); border-bottom: var(--border-w) solid var(--c-border); background: var(--c-surface); color: var(--c-text-muted); }
  .find input { flex: 1; min-width: 0; border: 0; background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); outline: none; }
  .find input::placeholder { color: var(--c-text-muted); }
  .sep { margin: var(--space-1) 0; border: 0; border-top: var(--border-w) solid var(--c-border); }
  .opt.off .t { color: var(--c-text-muted); }
  .opt[aria-selected="true"] { color: var(--c-accent-text); font-weight: var(--fw-medium); }
</style>
