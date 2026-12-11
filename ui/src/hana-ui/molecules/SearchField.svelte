<script lang="ts">
  import { tip } from "../lib/tooltip";
  import Kbd from "../atoms/Kbd.svelte";
  import { tx } from "../lib/uiText";
  import Icon from "../atoms/Icon.svelte";
  import { ariaCombo, modLabel } from "../lib/keys";

  /** Looks like a search box but opens the Ctrl K palette, where the typing happens. */
  interface Props { onopen: () => void; /** The words inside the box (default "ค้นหา"). */ hint?: string; /** The tooltip (default: search everything). */ tipText?: string; /** `data-guide` anchor of the app map (Spotlight). */ guide?: string; /** The title bar version: 28px high so it sits inside the 40px bar with air above and below. */ compact?: boolean }
  let { onopen, compact = false, hint, tipText, guide }: Props = $props();
</script>

<!-- the visible words are the name (voice control says what it sees); the longer sentence is the tooltip/description -->
<button type="button" class="field" class:compact onclick={onopen} data-testid="search-field" data-guide={guide} use:tip={tipText ?? tx("ui.search.tip")} aria-keyshortcuts={ariaCombo("Mod+K")}>
  <Icon name="search" />
  <span class="hint">{hint ?? tx("ui.search.hint")}</span>
  <Kbd>{modLabel("K")}</Kbd>
</button>

<style>
  .field { display: flex; align-items: center; gap: var(--space-2); width: 100%; padding: var(--space-2) var(--space-3); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-md); background: var(--c-surface); color: var(--c-text-muted); text-align: left; }
  .field.compact { height: var(--h-control-sm); padding: 0 var(--space-3); }
  .field.compact .hint { font-size: var(--fs-13); }
  .field:hover { background: var(--c-surface-sunken); }
  .hint { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-14); line-height: var(--lh-ui); }
  /* the icon and the key stay whole; only the words give way when the bar is tight (130% text on a 1024 window) */
  .field > :global(:not(.hint)) { flex: none; }
</style>
