<script lang="ts">
  import { THEME_LIST, type ThemeEntry } from "../lib/themes/list";
  import { t } from "../lib/i18n";

  /** The editor themes as tiles, each painted with its own colours. Moving over a tile (or focusing it) shows it at once through
   *  `onpreview` (null when the pointer leaves); a click picks it. Dark themes first, then the light ones. */
  interface Props { value: string; onpick: (id: string) => void; onpreview?: (id: string | null) => void; /** only the dark themes (the first run: the light ones are in Settings) */ darkOnly?: boolean; /** only the light themes */ lightOnly?: boolean; testid?: string }
  let { value, onpick, onpreview, darkOnly = false, lightOnly = false, testid = "theme-grid" }: Props = $props();
  const themes = $derived(THEME_LIST.filter((x) => (!darkOnly || x.dark) && (!lightOnly || !x.dark)));
  const style = (x: ThemeEntry) => `--t-bg:${x.preview.bg};--t-fg:${x.preview.fg};--t-kw:${x.preview.keyword};--t-str:${x.preview.string};--t-ty:${x.preview.type};--t-fn:${x.preview.fn}`;
</script>

<div class="grid" role="radiogroup" aria-label={t("onboard.step.theme")} data-testid={testid}>
  {#each themes as x (x.id)}
    <button type="button" class="tile" class:on={value === x.id} role="radio" aria-checked={value === x.id} style={style(x)} data-testid="theme-{x.id}"
      onclick={() => onpick(x.id)} onmouseenter={() => onpreview?.(x.id)} onmouseleave={() => onpreview?.(null)} onfocus={() => onpreview?.(x.id)} onblur={() => onpreview?.(null)}>
      <span class="sample" aria-hidden="true">
        <span><b class="kw">public</b> <b class="ty">Order</b> <b class="fn">get</b>() {"{"}</span>
        <span>&nbsp;&nbsp;<b class="kw">return</b> <b class="str">"ok"</b>;</span>
        <span>{"}"}</span>
      </span>
      <span class="name">{x.name}</span>
    </button>
  {/each}
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(var(--w-theme-tile), 1fr)); gap: var(--space-3); }
  .tile { display: flex; flex-direction: column; padding: 0; overflow: hidden; border: var(--border-w) solid var(--c-border); border-radius: var(--radius-lg); background: var(--c-surface); color: var(--c-text); font: inherit; text-align: left; cursor: pointer; }
  .tile:hover { border-color: var(--c-border-strong); }
  .tile.on { border-color: var(--c-accent); box-shadow: 0 0 0 var(--border-w) var(--c-accent); }
  .tile:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .sample { display: flex; flex-direction: column; padding: var(--space-3); background: var(--t-bg); color: var(--t-fg); font-family: var(--font-term); font-size: var(--fs-12); line-height: var(--lh-ui); white-space: pre; }
  .sample b { font-weight: var(--fw-regular); }
  .kw { color: var(--t-kw); } .str { color: var(--t-str); } .ty { color: var(--t-ty); } .fn { color: var(--t-fn); }
  .name { padding: var(--space-2) var(--space-3); font-size: var(--fs-13); line-height: var(--lh-ui); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
