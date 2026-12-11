<script lang="ts">
  import { tx } from "../lib/uiText";
  import StatusItem from "./StatusItem.svelte";
  import { pageZoom } from "../lib/pageZoom.svelte";
  /** The status-bar chip "Zoom N%": only while the whole window is not at 100%; a click puts it back. */
</script>

{#if pageZoom.level !== 1}
  <StatusItem icon="search" words={tx("ui.zoom.chip", { pct: pageZoom.pct })} short={`${pageZoom.pct}%`} tipText={tx("ui.zoom.tip", { pct: pageZoom.pct })} testid="statusbar-zoom" onclick={() => pageZoom.reset()} />
{/if}
