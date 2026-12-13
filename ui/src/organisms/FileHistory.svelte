<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import { i18n } from "../hana-ui/lib/i18n";
  import EmptyState from "../molecules/EmptyState.svelte";
  import DiffLines from "../molecules/DiffLines.svelte";
  import { app } from "../lib/state.svelte";
  import { graph } from "../lib/gitGraph.svelte";
  import { gitWords } from "../lib/git.svelte";
  import type { FileDiff, GraphCommit } from "../lib/contract";
  import { graphTime } from "../lib/graphTime";
  import { t } from "../lib/i18n";

  /** The history of one file, or of some lines of it: every commit that touched it (author, Bangkok time, message), and the diff of that
   *  file in the selected commit. "Open in the Git graph" shows the same commit among the others. `spec` is `path` or `path#from-to`. */
  interface Props { spec: string }
  let { spec }: Props = $props();
  const m = $derived(/^(.*)#(\d+)-(\d+)$/.exec(spec));
  const file = $derived(m ? m[1] : spec);
  const from = $derived(m ? Number(m[2]) : null);
  const to = $derived(m ? Number(m[3]) : null);

  let commits = $state<GraphCommit[] | null>(null);
  let sel = $state<string | null>(null);
  let diff = $state<FileDiff | null>(null);
  let err = $state("");
  const now = Math.floor(Date.now() / 1000);
  const locale = $derived(i18n.resolved === "th" ? "th-TH" : "en-GB");
  const when = (c: GraphCommit) => {
    const g = graphTime(c.at, now, locale);
    return g.day === "today" ? t("git.g.today", { time: g.time }) : g.day === "yesterday" ? t("git.g.yesterday", { time: g.time }) : `${g.date} ${g.time}`;
  };

  $effect(() => {
    const f = file, a = from, b = to;
    commits = null; sel = null; diff = null; err = "";
    app.api.gitHistory(f, a, b, 200).then((c) => { if (f === file) { commits = c; if (c.length) void pick(c[0].id); } }).catch((e) => { commits = []; err = gitWords(e); });
  });

  async function pick(id: string) {
    sel = id; diff = null;
    try { const d = await app.api.gitCommitDiff(id, file); if (sel === id) diff = d; } catch { /* a commit that did not touch the file itself */ }
  }
  function key(e: KeyboardEvent) {
    if (!commits?.length || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return;
    e.preventDefault();
    const i = commits.findIndex((c) => c.id === sel);
    const n = commits[Math.min(commits.length - 1, Math.max(0, i + (e.key === "ArrowDown" ? 1 : -1)))];
    if (n) void pick(n.id);
  }
</script>

<section class="hist" data-testid="file-history" aria-label={from ? t("git.h.titleLines", { from: from!, to: to!, path: file }) : t("git.h.titleFile", { path: file })}>
  <header>
    <h2>{from ? t("git.h.titleLines", { from: from!, to: to!, path: file }) : t("git.h.titleFile", { path: file })}</h2>
    {#if commits}<span class="n">{t("git.h.count", { n: commits.length })}</span>{/if}
    <Button size="sm" disabled={!sel} disabledReason={t("git.h.empty")} onclick={() => sel && void graph.showInGraph(sel)} testid="history-in-graph">{t("git.h.inGraph")}</Button>
  </header>
  {#if commits === null}
    <p class="note">{t("git.h.loading")}</p>
  {:else if !commits.length}
    <EmptyState title={t("git.h.empty")} body={err} />
  {:else}
    <div class="body">
      <!-- svelte-ignore a11y_no_noninteractive_element_to_interactive_role -->
      <ul class="list" role="listbox" tabindex="0" aria-label={t("git.h.listLabel")} aria-activedescendant={sel ? `hc-${sel}` : undefined} onkeydown={key} data-testid="history-list">
        {#each commits as c (c.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events (the list handles the arrows) -->
          <li id="hc-{c.id}" role="option" aria-selected={sel === c.id} class:on={sel === c.id} data-testid="history-row" onclick={() => pick(c.id)}>
            <span class="msg">{c.summary}</span>
            <span class="meta">{c.author} · {when(c)} · <code>{c.short}</code></span>
          </li>
        {/each}
      </ul>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (a scrollable region is reachable by keyboard) -->
      <div class="diff" role="region" tabindex="0" aria-label={t("git.h.diffLabel")}>
        {#if diff}<DiffLines hunks={diff.hunks} testid="history-diff" />{:else if sel}<p class="note">{t("git.h.noDiff")}</p>{/if}
      </div>
    </div>
  {/if}
</section>

<style>
  .hist { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--wb-editor, var(--c-surface)); }
  header { flex: none; display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  h2 { margin: 0; flex: 1; min-width: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .n, .note { color: var(--c-text-muted); font-size: var(--fs-13); }
  .note { margin: 0; padding: var(--space-4); }
  .body { flex: 1; min-height: 0; display: flex; }
  .list { flex: none; width: var(--w-graph-detail); margin: 0; padding: 0; list-style: none; overflow: auto; border-right: var(--border-w) solid var(--c-border); outline: none; }
  .list:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w-focus) * -1); }
  li { display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-2) var(--space-4); cursor: pointer; }
  li:hover { background: var(--c-surface-sunken); }
  li.on { background: var(--c-surface-sunken); box-shadow: var(--ring-graph-row); }
  .msg { font-size: var(--fs-14); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .meta { font-size: var(--fs-12); color: var(--c-text-muted); }
  .meta code { font-family: var(--font-mono); }
  .diff { flex: 1; min-width: 0; overflow: auto; }
</style>
