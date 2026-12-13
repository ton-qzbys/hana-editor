<script lang="ts">
  import { tick } from "svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { search } from "../lib/search.svelte";
  import { keymap } from "../lib/keymap/keymap.svelte";
  import { badgeOf, baseName } from "../lib/files";
  import { folderOf, groupByFile, trimHit } from "../lib/searchLogic";
  import { composing, matches } from "../hana-ui/lib/keys";
  import { t, type MsgKey } from "../lib/i18n";
  import ReplaceReview from "./ReplaceReview.svelte";

  /** The Search view (Ctrl Shift F): text in the project with Match case (Alt C), Whole word (Alt W), Regular expression (Alt R),
   *  files to include / leave out, results grouped by file, and Replace (Ctrl Shift H) that shows every change before it writes. */
  let box: HTMLDivElement | undefined = $state();
  const groups = $derived(groupByFile(search.hits));
  const reason = $derived(
    !search.query ? t("replace.needQuery")
    : search.status === "bad" ? t("search.badPattern")
    : !search.hits.length ? t("replace.noHits") : "",
  );

  $effect(() => {
    void app.searchFocus;
    void tick().then(() => { const i = box?.querySelector("input"); i?.focus(); i?.select(); });
  });

  function onkeydown(e: KeyboardEvent) {
    if (composing(e)) return;
    if (matches(e, "Alt+C")) { e.preventDefault(); search.toggle("matchCase"); }
    else if (matches(e, "Alt+W")) { e.preventDefault(); search.toggle("wholeWord"); }
    else if (matches(e, "Alt+R")) { e.preventDefault(); search.toggle("regex"); }
    else if (e.key === "Enter" && (e.target as HTMLElement).closest("[data-field='query']")) { e.preventDefault(); void search.run(); }
  }
  const words = (key: string) => (key.startsWith("engine.") ? t(key as MsgKey) : t("search.failed"));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="view" bind:this={box} {onkeydown} role="search" aria-label={t("search.query")} data-testid="search-view">
  <div class="form">
    <div class="line">
      <div class="grow" data-field="query" oninput={() => search.schedule()} role="presentation"><Input bind:value={search.query} placeholder={t("search.query")} label={t("search.query")} mono spellcheck={false} testid="search-query" /></div>
    </div>
    <div class="toggles">
      <Button size="sm" variant="ghost" pressed={search.matchCase} label={t("search.matchCase")} keys="Alt+C" testid="search-case" onclick={() => search.toggle("matchCase")}>Aa</Button>
      <Button size="sm" variant="ghost" pressed={search.wholeWord} label={t("search.wholeWord")} keys="Alt+W" testid="search-word" onclick={() => search.toggle("wholeWord")}>ab</Button>
      <Button size="sm" variant="ghost" pressed={search.regex} label={t("search.regex")} keys="Alt+R" testid="search-regex" onclick={() => search.toggle("regex")}>.*</Button>
      <span class="gap"></span>
      <Button size="sm" variant="ghost" icon={app.searchReplace ? "chevron-up" : "chevron-down"} label={t("search.toggleReplace")} keys={keymap.keyOf("replace.inFiles") || undefined} expanded={app.searchReplace} testid="search-replace-toggle" onclick={() => (app.searchReplace = !app.searchReplace)} />
    </div>
    {#if app.searchReplace}
      <div class="line">
        <div class="grow"><Input bind:value={search.replacement} placeholder={t("search.replaceWith")} label={t("search.replaceWith")} mono spellcheck={false} testid="search-replacement" /></div>
      </div>
      <div class="line">
        <Button size="sm" variant="secondary" disabled={!!reason} disabledReason={reason} testid="search-review" onclick={() => search.review()}>{t("replace.review")}</Button>
      </div>
    {/if}
    <div class="line" oninput={() => search.schedule()} role="presentation"><div class="grow"><Input bind:value={search.include} placeholder={t("search.include")} label={t("search.include")} mono spellcheck={false} testid="search-include" /></div></div>
    <div class="line" oninput={() => search.schedule()} role="presentation"><div class="grow"><Input bind:value={search.exclude} placeholder={t("search.exclude")} label={t("search.exclude")} mono spellcheck={false} testid="search-exclude" /></div></div>
  </div>

  <div class="status" role="status" data-testid="search-status">
    {#if search.done}
      <span>{t("replace.done", { n: search.done.changes, f: search.done.files })}</span>
      <Button size="sm" variant="ghost" icon="undo" testid="replace-undo" onclick={() => search.undo()}>{t("replace.undo")}</Button>
    {:else if search.undone}<span>{t("replace.undone")}</span>
    {:else if search.status === "bad"}<span class="bad">{t("search.badPattern")}</span>
    {:else if search.status === "failed"}<span class="bad">{words(search.reason)}</span>
    {:else if search.status === "searching"}<span>{t("search.searching")}</span>
    {:else if search.status === "done"}
      {#if search.hits.length}<span>{t("search.count", { n: search.hits.length, f: search.fileCount })}{search.limited ? ` · ${t("search.limited", { n: search.hits.length })}` : ""}</span>{:else}<span>{t("search.noResults")}</span>{/if}
    {/if}
  </div>

  <div class="results" data-testid="search-results">
    {#each groups as g (g.path)}
      <section class="group">
        <button type="button" class="file" onclick={() => app.openAt(g.path, g.hits[0].line, g.hits[0].col)} data-testid="result-file-{g.path}">
          <span class="badge" aria-hidden="true">{badgeOf(baseName(g.path))}</span>
          <span class="name">{baseName(g.path)}</span>
          <span class="dir">{folderOf(g.path)}</span>
          <span class="n">{g.hits.length}</span>
        </button>
        {#each g.hits as h (h.line + ":" + h.col)}
          {@const tr = trimHit(h)}
          <button type="button" class="hit" onclick={() => app.openAt(h.path, h.line, h.col)} data-testid="result-hit-{h.path}:{h.line}">
            <span class="ln">{h.line}</span>
            <span class="txt">{tr.from > 15 ? "…" + tr.text.slice(tr.from - 12) : tr.text}</span>
          </button>
        {/each}
      </section>
    {/each}
  </div>
</div>
<ReplaceReview />

<style>
  .view { display: flex; flex-direction: column; min-height: 0; min-width: 0; flex: 1; width: 100%; }
  .form { display: flex; flex-direction: column; gap: var(--space-2); padding: 0 var(--space-4) var(--space-2); }
  .line, .toggles { display: flex; align-items: center; gap: var(--space-1); }
  .grow { flex: 1; min-width: 0; }
  .gap { flex: 1; }
  .status { display: flex; align-items: center; gap: var(--space-2); min-height: var(--h-control-sm); padding: 0 var(--space-4); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .bad { color: var(--c-danger); }
  .results { flex: 1; min-height: 0; min-width: 0; overflow-y: auto; overflow-x: hidden; padding: 0 var(--space-2) var(--space-4); }
  .group { display: flex; flex-direction: column; min-width: 0; margin-bottom: var(--space-2); }
  .file, .hit { display: flex; align-items: baseline; gap: var(--space-2); width: 100%; padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; text-align: left; cursor: pointer; }
  .file { font-size: var(--fs-14); line-height: var(--lh-ui); font-weight: var(--fw-medium); }
  .hit { font-size: var(--fs-13); line-height: var(--lh-ui); padding-left: var(--space-6); }
  .file:hover, .hit:hover { background: var(--c-surface-sunken); }
  .file:focus-visible, .hit:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .badge { flex: none; width: var(--space-4); text-align: center; font-size: var(--fs-12); color: var(--c-text-muted); }
  .name { flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dir { flex: 1 100 0; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--c-text-muted); font-weight: var(--fw-regular); font-size: var(--fs-13); }
  .n { flex: none; color: var(--c-text-muted); font-size: var(--fs-12); }
  .ln { flex: none; min-width: var(--space-6); color: var(--c-text-faint); text-align: right; font-family: var(--font-mono); }
  .txt { flex: 1; min-width: 0; font-family: var(--font-mono); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
