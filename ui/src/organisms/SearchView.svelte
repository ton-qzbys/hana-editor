<script lang="ts">
  import { tick } from "svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { search } from "../lib/search.svelte";
  import { keymap } from "../lib/keymap/keymap.svelte";
  import { badgeOf, baseName } from "../lib/files";
  import { folderOf, groupByFile, hitParts, trimHit } from "../lib/searchLogic";
  import { tip } from "../hana-ui/lib/tooltip";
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
  const summary = $derived([
    t(search.matchCase ? "search.sum.caseOn" : "search.sum.caseOff"),
    t(search.wholeWord ? "search.sum.wordOn" : "search.sum.wordOff"),
    ...(search.regex ? [t("search.sum.regex")] : []),
    t("search.sum.scope"),
  ].join(" · "));
  const words = (key: string) => (key.startsWith("engine.") ? t(key as MsgKey) : t("search.failed"));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="view" bind:this={box} {onkeydown} role="search" aria-label={t("search.query")} data-testid="search-view">
  <div class="form">
    <div class="line">
      <div class="grow" data-field="query" oninput={() => search.schedule()} role="presentation"><Input bind:value={search.query} placeholder={t("search.query")} label={t("search.query")} mono spellcheck={false} testid="search-query" /></div>
    </div>
    <div class="toggles" role="group" aria-label={t("search.options")}>
      <button type="button" class="pill" class:on={search.matchCase} aria-pressed={search.matchCase} data-testid="search-case" use:tip={t(search.matchCase ? "search.matchCaseOn" : "search.matchCaseOff")} aria-keyshortcuts="Alt+C" onclick={() => search.toggle("matchCase")}><b aria-hidden="true">Aa</b> {t("search.pill.case")}</button>
      <button type="button" class="pill" class:on={search.wholeWord} aria-pressed={search.wholeWord} data-testid="search-word" use:tip={t(search.wholeWord ? "search.wholeWordOn" : "search.wholeWordOff")} aria-keyshortcuts="Alt+W" onclick={() => search.toggle("wholeWord")}><b aria-hidden="true">ab</b> {t("search.pill.word")}</button>
      <button type="button" class="pill" class:on={search.regex} aria-pressed={search.regex} data-testid="search-regex" use:tip={t(search.regex ? "search.regexOn" : "search.regexOff")} aria-keyshortcuts="Alt+R" onclick={() => search.toggle("regex")}><b aria-hidden="true">.*</b> {t("search.pill.regex")}</button>
    </div>
    <p class="summary" data-testid="search-summary">{summary}</p>
    <div class="line">
      <Button size="sm" variant="ghost" icon={app.searchReplace ? "chevron-down" : "chevron-right"} keys={keymap.keyOf("replace.inFiles") || undefined} expanded={app.searchReplace} testid="search-replace-toggle" onclick={() => (app.searchReplace = !app.searchReplace)}>{t("search.toggleReplace")}</Button>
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
            <span class="txt">{#each hitParts(tr.text, tr.from, h, search) as p, k (k)}{#if p.hit}<mark>{p.text}</mark>{:else}{p.text}{/if}{/each}</span>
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
  .line { display: flex; align-items: center; gap: var(--space-1); }
  .toggles { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }
  /* on = filled accent, off = outline: the state reads without hovering */
  .pill { display: inline-flex; align-items: center; gap: var(--space-1); min-height: var(--h-control-sm); padding: 0 var(--space-3); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-full); background: transparent; color: var(--c-text-muted); font: inherit; font-size: var(--fs-13); line-height: var(--lh-ui); cursor: pointer; }
  .pill:hover { border-color: var(--c-border-strong); color: var(--c-text); }
  .pill.on { border-color: var(--c-accent); background: var(--c-accent-strong); color: var(--c-on-accent-strong); }
  .pill b { font-family: var(--font-mono); font-weight: var(--fw-medium); }
  .pill:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .summary { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-prose); }
  mark { background: var(--c-warning-soft); color: inherit; border-radius: var(--radius-sm); }
  .grow { flex: 1; min-width: 0; }
  .status { display: flex; align-items: center; gap: var(--space-2); min-height: var(--h-control-sm); padding: 0 var(--space-4); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .bad { color: var(--c-danger); }
  .results { flex: 1; min-height: 0; min-width: 0; overflow-x: hidden; overflow-y: auto; padding: 0 var(--space-2) var(--space-4); }
  .group { display: flex; flex-direction: column; min-width: 0; margin-bottom: var(--space-2); }
  .file, .hit { box-sizing: border-box; min-width: 0; display: flex; align-items: baseline; gap: var(--space-2); width: 100%; padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; text-align: left; cursor: pointer; }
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
