<script lang="ts">
  import { composing } from "../lib/keys";
  import { tx } from "../lib/uiText";
  import { tip } from "../lib/tooltip";
  import Icon from "./Icon.svelte";
  interface Props {
    value: string;
    placeholder?: string;
    multiline?: boolean;
    type?: "text" | "password" | "number";
    label?: string;
    onsubmit?: () => void;
    id?: string;
    mono?: boolean;
    onchange?: (v: string) => void;
    /** Put the cursor here (at the end of the text) when the field appears, e.g. after "แก้". */
    autofocus?: boolean;
    /** A multi-line box that starts at two lines, grows with what is typed up to half the window, then scrolls, and shrinks back when the text is gone. */
    grow?: boolean;
    /** Red-line spell check. On by default for plain text; off in code and key fields and the message box (a typo in a key or a path is not a spelling mistake). */
    spellcheck?: boolean;
    testid?: string;
  }
  let { value = $bindable(), placeholder = "", multiline = false, type = "text", label, onsubmit, id, mono = false, onchange, autofocus = false, grow = false, spellcheck, testid }: Props = $props();
  const spell = $derived(spellcheck ?? !(mono || type === "password" || type === "number"));
  /** Our own eye button for key fields (the browser's is drawn by Edge and missing on Mac). */
  let shown = $state(false);
  let area: HTMLTextAreaElement | undefined = $state();
  /** Height = the text's own height (never below the two lines; the CSS max-height of half the window makes the rest scroll). */
  function fit() {
    if (!grow || !area) return;
    area.style.height = "auto";
    area.style.height = `${area.scrollHeight + area.offsetHeight - area.clientHeight}px`;
  }
  $effect(() => { void value; void area; fit(); });
  function focusOnMount(el: HTMLInputElement | HTMLTextAreaElement, on: boolean) {
    if (!on) return;
    el.focus();
    const end = el.value.length;
    try { el.setSelectionRange(end, end); } catch { /* number fields have no selection */ }
  }

  /** Esc in a field that saves itself on change only leaves the field: the typed text stays and nothing is saved
   *  (blind F3, the B3 rule). The held edit saves on the next Enter or the next time the field is left. */
  let escaping = false;
  let held = false;
  function lineKey(e: KeyboardEvent) {
    if (e.key === "Escape" && !composing(e)) escaping = true;
    // Enter on a held edit saves it (the browser sends no change when the text is the same as when the field was entered)
    else if (e.key === "Enter" && !composing(e) && held) { held = false; onchange?.(value); }
  }
  function lineChange() {
    if (escaping) { held = true; return; }
    held = false;
    onchange?.(value);
  }
  function lineBlur() {
    if (escaping) { escaping = false; return; }
    if (held) { held = false; onchange?.(value); }
  }
  function onkeydown(e: KeyboardEvent) {
    // Enter sends, Shift+Enter is a new line; never while an IME (Thai/Japanese) is composing
    if (multiline && e.key === "Enter" && !e.shiftKey && !composing(e) && onsubmit) {
      e.preventDefault();
      onsubmit();
    }
  }
</script>

<svelte:window onresize={fit} />

{#if multiline}
  <textarea bind:this={area} class="field" class:grow class:mono {id} rows="2" bind:value {placeholder} aria-label={label} spellcheck={spell} {onkeydown} data-testid={testid} use:focusOnMount={autofocus}></textarea>
{:else if type === "password"}
  <span class="secret">
    <input class="field" class:mono {id} type={shown ? "text" : "password"} bind:value {placeholder} aria-label={label} spellcheck="false" autocomplete="off" data-testid={testid} onkeydown={lineKey} onchange={lineChange} onblur={lineBlur} use:focusOnMount={autofocus} />
    <button type="button" class="eye" aria-label={shown ? tx("ui.input.hideSecret") : tx("ui.input.showSecret")} aria-pressed={shown} use:tip={shown ? tx("ui.input.hideSecret") : tx("ui.input.showSecret")} onclick={() => (shown = !shown)} data-testid="secret-eye"><Icon name={shown ? "eye-off" : "eye"} /></button>
  </span>
{:else}
  <input class="field" class:mono {id} {type} bind:value {placeholder} aria-label={label} spellcheck={spell} data-testid={testid} onkeydown={lineKey} onchange={lineChange} onblur={lineBlur} use:focusOnMount={autofocus} />
{/if}

<style>
  .field {
    width: 100%; border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-sm);
    background: var(--c-surface); padding: var(--space-1) var(--space-3); font-size: var(--fs-14); line-height: var(--lh-ui); resize: none;
    transition: border-color var(--dur-fast) var(--ease);
  }
  textarea.field { padding: var(--space-2) var(--space-3); }
  .field:focus-visible { outline: none; border-color: var(--c-text-muted); }
  .field::placeholder { color: var(--c-text-muted); }
  .mono { font-family: var(--font-mono); }
  .secret { position: relative; display: block; width: 100%; }
  .secret .field { padding-inline-end: var(--space-10); }
  .eye { position: absolute; top: 50%; right: var(--space-1); translate: 0 -50%; display: inline-flex; align-items: center; justify-content: center; width: var(--space-7); height: var(--space-7); padding: 0; border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-muted); }
  .eye:hover { color: var(--c-text); background: var(--c-surface-sunken); }
  .grow { max-height: calc(var(--vh) * 50); overflow-y: auto; }
</style>
