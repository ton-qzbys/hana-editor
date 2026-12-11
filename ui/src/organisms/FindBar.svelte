<script lang="ts">
  import { tick } from "svelte";
  import { SearchQuery, setSearchQuery, findNext, findPrevious, replaceNext, replaceAll } from "@codemirror/search";
  import type { EditorView } from "@codemirror/view";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app } from "../lib/state.svelte";
  import { editorRef } from "../lib/editorView";
  import { composing, matches } from "../hana-ui/lib/keys";
  import { t } from "../lib/i18n";

  /** Find and replace inside the open file (Ctrl F, Ctrl H). The query, the matches and the replace are CodeMirror's own; this bar is
   *  ours, with the same three toggles as the project search (Match case Alt C, Whole word Alt W, Regular expression Alt R).
   *  Enter = next, Shift Enter = previous, Esc closes and gives the focus back to the code. */
  let find = $state("");
  let replace = $state("");
  let matchCase = $state(false);
  let wholeWord = $state(false);
  let regex = $state(false);
  let count = $state<number | null>(null);
  let bar: HTMLDivElement | undefined = $state();
  const mode = $derived(app.findBar);
  const readOnly = $derived(!!app.current?.content.read_only);

  const view = (): EditorView | undefined => editorRef.view;

  function count_(v: EditorView, q: SearchQuery): number {
    const cur = q.getCursor(v.state);
    let n = 0;
    while (n < 10000 && !cur.next().done) n++;
    return n;
  }
  function push() {
    const v = view();
    if (!v) { count = null; return; }
    const q = new SearchQuery({ search: find, caseSensitive: matchCase, wholeWord, regexp: regex, replace });
    v.dispatch({ effects: setSearchQuery.of(q) });
    count = !find || !q.valid ? null : count_(v, q);
  }
  $effect(() => { void [find, replace, matchCase, wholeWord, regex, app.active, mode]; if (mode) push(); });

  // opening (also pressing Ctrl F again while open): take a one-line selection as the text to find, and focus the box
  $effect(() => {
    void app.findN;
    if (!app.findBar) return;
    const v = view();
    if (v) {
      const s = v.state.selection.main;
      if (!s.empty && v.state.doc.lineAt(s.from).number === v.state.doc.lineAt(s.to).number) find = v.state.sliceDoc(s.from, s.to);
    }
    void tick().then(() => { const i = bar?.querySelector("input"); i?.focus(); i?.select(); });
  });

  function close() {
    app.findBar = null;
    const v = view();
    if (v) { v.dispatch({ effects: setSearchQuery.of(new SearchQuery({ search: "" })) }); v.focus(); }
  }
  const run = (cmd: (v: EditorView) => boolean) => { const v = view(); if (v) { cmd(v); push(); } };

  function onkeydown(e: KeyboardEvent) {
    if (composing(e)) return;
    if (matches(e, "Alt+C")) { e.preventDefault(); matchCase = !matchCase; }
    else if (matches(e, "Alt+W")) { e.preventDefault(); wholeWord = !wholeWord; }
    else if (matches(e, "Alt+R")) { e.preventDefault(); regex = !regex; }
    else if (e.key === "Enter") {
      e.preventDefault();
      const inReplace = (e.target as HTMLElement).closest("[data-field='replace']");
      if (inReplace && !readOnly) run(replaceNext); else run(e.shiftKey ? findPrevious : findNext);
    } 
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape" && app.findBar && !app.palette && !composing(e)) { e.preventDefault(); close(); } }} />

{#if mode}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div class="bar" bind:this={bar} role="search" aria-label={t("find.label")} data-testid="find-bar" {onkeydown}>
    <div class="row">
      <div class="field" data-field="find"><Input bind:value={find} placeholder={t("find.find")} label={t("find.find")} mono spellcheck={false} testid="find-input" /></div>
      <Button size="sm" variant="ghost" pressed={matchCase} label={t("search.matchCase")} keys="Alt+C" testid="find-case" onclick={() => (matchCase = !matchCase)}>Aa</Button>
      <Button size="sm" variant="ghost" pressed={wholeWord} label={t("search.wholeWord")} keys="Alt+W" testid="find-word" onclick={() => (wholeWord = !wholeWord)}>ab</Button>
      <Button size="sm" variant="ghost" pressed={regex} label={t("search.regex")} keys="Alt+R" testid="find-regex" onclick={() => (regex = !regex)}>.*</Button>
      <span class="count" role="status" data-testid="find-count">{#if count === null}{""}{:else if count === 0}{t("find.none")}{:else}{t("find.count", { n: count })}{/if}</span>
      <Button size="sm" variant="ghost" icon="arrow-up" label={t("find.prev")} keys="Shift+Enter" onclick={() => run(findPrevious)} />
      <Button size="sm" variant="ghost" icon="arrow-down" label={t("find.next")} keys="Enter" onclick={() => run(findNext)} />
      <Button size="sm" variant="ghost" icon="x" label={t("find.close")} keys="Escape" testid="find-close" onclick={close} />
    </div>
    {#if mode === "replace"}
      <div class="row">
        <div class="field" data-field="replace"><Input bind:value={replace} placeholder={t("find.replaceWith")} label={t("find.replaceWith")} mono spellcheck={false} testid="replace-input" /></div>
        <Button size="sm" variant="secondary" disabled={readOnly || !count} disabledReason={readOnly ? t("find.readOnly") : t("find.noMatchToReplace")} quietReason testid="replace-one" onclick={() => run(replaceNext)}>{t("find.replaceOne")}</Button>
        <Button size="sm" variant="secondary" disabled={readOnly || !count} disabledReason={readOnly ? t("find.readOnly") : t("find.noMatchToReplace")} quietReason testid="replace-all" onclick={() => run(replaceAll)}>{t("find.replaceAll")}</Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .bar { flex: none; display: flex; flex-direction: column; gap: var(--space-2); padding: var(--space-2) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); background: var(--c-surface); }
  .row { display: flex; align-items: center; gap: var(--space-2); }
  .field { flex: 1; min-width: 0; max-width: var(--w-find-field); }
  .count { flex: none; min-width: var(--space-12); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
</style>
