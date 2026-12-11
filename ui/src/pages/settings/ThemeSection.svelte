<script lang="ts">
  import ThemeGrid from "../../organisms/ThemeGrid.svelte";
  import { app } from "../../lib/state.svelte";
  import { t } from "../../lib/i18n";
  import { THEME_LIST } from "../../lib/themes/list";
  let preview = $state<string | null>(null);
  const shown = $derived(THEME_LIST.find((x) => x.id === (preview ?? app.settings.editor_theme)) ?? THEME_LIST[0]);
</script>

<p class="help">{t("settings.theme.help")}</p>
<h2>{t("settings.theme.dark")}</h2>
<ThemeGrid value={app.settings.editor_theme} onpick={(id) => app.saveSettings({ editor_theme: id })} onpreview={(id) => (preview = id)} darkOnly testid="theme-grid-dark" />
<h2>{t("settings.theme.light")}</h2>
<ThemeGrid value={app.settings.editor_theme} onpick={(id) => app.saveSettings({ editor_theme: id })} onpreview={(id) => (preview = id)} lightOnly testid="theme-grid-light" />
<h2>{t("settings.theme.sample")} · {shown.name}</h2>
<pre class="code" data-testid="theme-sample" style="--t-bg:{shown.preview.bg};--t-fg:{shown.preview.fg};--t-kw:{shown.preview.keyword};--t-str:{shown.preview.string};--t-ty:{shown.preview.type};--t-fn:{shown.preview.fn}"><code><b class="kw">@RestController</b>
<b class="kw">public class</b> <b class="ty">OrderController</b> {"{"}
  <b class="kw">public</b> <b class="ty">Order</b> <b class="fn">create</b>(<b class="ty">CreateOrderRequest</b> request) {"{"}
    <b class="kw">return</b> service.<b class="fn">create</b>(request, <b class="str">"web"</b>);
  {"}"}
{"}"}</code></pre>

<style>
  .help { margin: 0 0 var(--space-4); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  h2 { margin: var(--space-6) 0 var(--space-3); color: var(--c-text-muted); font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .code { margin: 0; padding: var(--space-4); border-radius: var(--radius-lg); border: var(--border-w) solid var(--c-border); background: var(--t-bg); color: var(--t-fg); font-family: var(--font-term); font-size: var(--fs-13); line-height: var(--lh-ui); overflow: auto; }
  .code b { font-weight: var(--fw-regular); }
  .kw { color: var(--t-kw); } .str { color: var(--t-str); } .ty { color: var(--t-ty); } .fn { color: var(--t-fn); }
</style>
