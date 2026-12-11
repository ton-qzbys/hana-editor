<script lang="ts">
  import type { Snippet } from "svelte";
  import { tip } from "../lib/tooltip";
  import Icon, { type IconName } from "../atoms/Icon.svelte";
  /** One item of the status bar: an icon or a dot, words, and an optional short form (a number) shown when the bar is narrow.
   *  A button with `onclick`, a link with `href`, else plain text. `tone` colours the dot. */
  interface Props {
    words: string;
    short?: string;
    icon?: IconName;
    dot?: "ok" | "ask" | "warn" | "danger" | "off";
    tipText?: string;
    onclick?: () => void;
    href?: string;
    on?: boolean;
    testid?: string;
    /** Extra content after the words (a key chip). */
    trail?: Snippet;
  }
  let { words, short, icon, dot, tipText, onclick, href, on = false, testid, trail }: Props = $props();
</script>

{#snippet inner()}
  {#if icon}<Icon name={icon} size="sm" />{/if}{#if dot}<i class="dot {dot}"></i>{/if}<span class="w">{words}</span>{#if trail}<span class="k">{@render trail()}</span>{/if}{#if short}<span class="n" aria-hidden="true">{short}</span>{/if}
{/snippet}
{#if onclick}
  <button type="button" class="it" class:on aria-pressed={on || undefined} use:tip={tipText} data-testid={testid} {onclick}>{@render inner()}</button>
{:else if href}
  <a class="it" {href} use:tip={tipText} data-testid={testid}>{@render inner()}</a>
{:else}
  <span class="it plain" use:tip={tipText} data-testid={testid}>{@render inner()}</span>
{/if}

<style>
  .it { display: inline-flex; align-items: center; gap: var(--space-2); min-height: var(--h-statusbar); padding: 0 var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: inherit; font: inherit; text-decoration: none; }
  button.it:hover, a.it:hover { background: var(--c-surface-sunken); color: var(--c-text); }
  .it.on { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .dot { width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--c-text-faint); }
  .dot.ok { background: var(--c-success); }
  .dot.ask { background: var(--c-dot-pink); }
  .dot.warn { background: var(--c-warning); }
  .dot.danger { background: var(--c-danger); }
  .n { display: none; }
  @container statusbar (max-width: 45rem) {
    .it { position: relative; contain: paint; }
    .w, .k { position: absolute; width: var(--border-w); height: var(--border-w); clip-path: inset(50%); }
    .n { display: inline; }
  }
</style>
