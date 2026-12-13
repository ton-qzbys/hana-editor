<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import type { ConflictBlock, ConflictFile } from "../lib/contract";
  import { app } from "../lib/state.svelte";
  import { git, gitWords } from "../lib/git.svelte";
  import { graph } from "../lib/gitGraph.svelte";
  import { t } from "../lib/i18n";

  /** One conflicted file in three columns: what is coming in (theirs), the result that will be saved, and what is already here (ours).
   *  Each conflict is chosen with one click (take theirs, take ours, take both, or write it yourself); the result updates as you go.
   *  Nothing is written until "Mark as resolved". */
  interface Props { file: string }
  let { file }: Props = $props();
  type Pick = "theirs" | "ours" | "both" | "custom" | null;
  let doc = $state<ConflictFile | null>(null);
  let picks = $state<Pick[]>([]);
  let custom = $state<string[]>([]);
  let err = $state("");
  let busy = $state(false);
  let allDone = $state(false);
  let opened = $state<Set<number>>(new Set());
  let host = $state<HTMLDivElement | null>(null);

  $effect(() => {
    const f = file;
    doc = null; err = ""; allDone = false;
    void app.api.gitConflictFile(f).then((d) => {
      if (f !== file) return;
      doc = d;
      const n = d.blocks.filter((b) => b.kind === "conflict").length;
      picks = Array<Pick>(n).fill(null);
      custom = Array<string>(n).fill("");
    }).catch((e) => (err = gitWords(e)));
  });

  const conflicts = $derived(doc?.blocks.filter((b) => b.kind === "conflict") ?? []);
  const done = $derived(picks.filter((p) => p !== null).length);
  const lines = (b: ConflictBlock, k: number): string[] => {
    const p = picks[k];
    return p === "ours" ? b.ours : p === "theirs" ? b.theirs : p === "both" ? [...b.theirs, ...b.ours] : p === "custom" ? custom[k].split("\n") : [];
  };

  /** The rows to draw: for each block its lines per column with numbers; long unchanged stretches fold to one row. */
  interface Row { kind: "same" | "fold" | "head" | "pick"; k: number; block: number; theirs: (string | null)[]; ours: (string | null)[]; result: (string | null)[]; tn: number[]; on: number[]; rn: number[]; hidden?: number }
  const rows = $derived.by((): Row[] => {
    if (!doc) return [];
    const out: Row[] = [];
    let tn = 1, on = 1, rn = 1, k = -1;
    doc.blocks.forEach((b, bi) => {
      if (b.kind === "same") {
        const ls = b.lines;
        const head = bi === 0 ? 0 : 3, tail = bi === doc!.blocks.length - 1 ? 0 : 3;
        const show = opened.has(bi) || ls.length <= head + tail + 2;
        const push = (from: number, to: number) => { for (let i = from; i < to; i++) out.push({ kind: "same", k: -1, block: bi, theirs: [ls[i]], ours: [ls[i]], result: [ls[i]], tn: [tn++], on: [on++], rn: [rn++] }); };
        if (show) push(0, ls.length);
        else {
          push(0, head);
          const hidden = ls.length - head - tail;
          out.push({ kind: "fold", k: -1, block: bi, theirs: [], ours: [], result: [], tn: [], on: [], rn: [], hidden });
          tn += hidden; on += hidden; rn += hidden;
          push(ls.length - tail, ls.length);
        }
        return;
      }
      k++;
      const res = picks[k] ? lines(b, k) : [];
      out.push({ kind: "head", k, block: bi, theirs: [], ours: [], result: [], tn: [], on: [], rn: [] });
      out.push({
        kind: "pick", k, block: bi,
        theirs: b.theirs, ours: b.ours, result: res,
        tn: b.theirs.map((_, i) => tn + i), on: b.ours.map((_, i) => on + i), rn: res.map((_, i) => rn + i),
      });
      tn += b.theirs.length; on += b.ours.length; rn += res.length;
    });
    return out;
  });

  const resultText = $derived(doc ? doc.blocks.flatMap((b, bi) => (b.kind === "same" ? b.lines : lines(b, doc!.blocks.slice(0, bi).filter((x) => x.kind === "conflict").length))).join("\n") : "");
  let current = $state(0);
  function jump(delta: number) {
    const total = conflicts.length;
    if (!total) return;
    current = (current + delta + total) % total;
    host?.querySelector<HTMLElement>(`[data-conflict="${current}"]`)?.scrollIntoView({ block: "center" });
  }
  const pick = (k: number, p: Pick) => { picks[k] = picks[k] === p ? null : p; if (p === "custom" && picks[k] === "custom" && !custom[k]) { const b = conflicts[k]; custom[k] = [...b.theirs, ...b.ours].join("\n"); } };

  function closeTab() { app.closeFile(`conflict:${file}`); }
  async function save() {
    busy = true; err = "";
    try {
      await app.api.gitResolve(file, resultText);
      await git.refresh();
      await graph.loadOp();
      if (graph.op && graph.op.files.length) closeTab(); else allDone = true;
      void graph.load();
    } catch (e) { err = gitWords(e); } finally { busy = false; }
  }
  async function wholeFile(side: "theirs" | "ours") {
    busy = true; err = "";
    try {
      await app.api.gitAction("resolve_side", { path: file, side });
      await git.refresh();
      await graph.loadOp();
      if (graph.op && graph.op.files.length) closeTab(); else allDone = true;
    } catch (e) { err = gitWords(e); } finally { busy = false; }
  }
  async function carryOn() {
    if (!graph.op) return;
    const op = graph.op.operation.replace("-", "_");
    closeTab();
    await graph.run(`${op}_continue` as never, {}, t("git.c.finished", { op: graph.opWord(graph.op.operation) }));
    graph.open();
  }
  const why = $derived(done < conflicts.length ? t("git.c.chooseAll", { n: conflicts.length - done }) : "");
</script>

<section class="cv" aria-label={t("git.c.label", { file })} data-testid="conflict-view">
  {#if err && !doc}
    <p class="err" role="alert">{err}</p>
  {:else if !doc}
    <p class="load">{t("git.c.loading")}</p>
  {:else if allDone}
    <div class="finish" data-testid="conflict-finished">
      <Icon name="check" />
      <h2>{t("git.c.allFixed")}</h2>
      <p>{t("git.c.allFixedAbout", { op: graph.opWord(graph.op?.operation ?? "merge") })}</p>
      <div class="acts">
        <Button variant="primary" onclick={carryOn} testid="conflict-continue">{t("git.c.carryOn")}</Button>
        <Button variant="ghost" onclick={() => { closeTab(); graph.open(); }}>{t("git.c.toGraph")}</Button>
      </div>
    </div>
  {:else}
    <div class="bar">
      <Icon name="info" size="sm" />
      <span class="count" data-testid="conflict-count">{t("git.c.count", { n: conflicts.length, done })}</span>
      <Button size="sm" variant="ghost" icon="chevron-up" onclick={() => jump(-1)} testid="conflict-prev">{t("git.c.prev")}</Button>
      <Button size="sm" variant="ghost" icon="chevron-down" onclick={() => jump(1)} testid="conflict-next">{t("git.c.next")}</Button>
      <span class="grow"></span>
      <Button size="sm" disabled={busy} onclick={() => wholeFile("theirs")} testid="conflict-all-theirs">{t("git.c.allTheirs")}</Button>
      <Button size="sm" disabled={busy} onclick={() => wholeFile("ours")} testid="conflict-all-ours">{t("git.c.allOurs")}</Button>
      <Button size="sm" variant="primary" disabled={busy || !!why} disabledReason={why} onclick={save} testid="conflict-save">{t("git.c.save")}</Button>
    </div>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    <div class="cols head" aria-hidden="true">
      <div class="th"><span class="tag theirs">{doc.theirs_label || t("git.c.theirs")}</span><em>{t("git.c.theirsAbout")}</em></div>
      <div class="th"><strong>{t("git.c.result")}</strong><em>{t("git.c.resultAbout")}</em></div>
      <div class="th"><span class="tag ours">{doc.ours_label || t("git.c.ours")}</span><em>{t("git.c.oursAbout")}</em></div>
    </div>
    <div class="scroll" bind:this={host} data-testid="conflict-body">
      {#each rows as r, i (i)}
        {#if r.kind === "same"}
          <div class="cols line"><code><b>{r.tn[0]}</b>{r.theirs[0]}</code><code><b>{r.rn[0]}</b>{r.result[0]}</code><code><b>{r.on[0]}</b>{r.ours[0]}</code></div>
        {:else if r.kind === "fold"}
          <button type="button" class="fold" onclick={() => (opened = new Set([...opened, r.block]))}>{t("git.c.fold", { n: r.hidden ?? 0 })}</button>
        {:else if r.kind === "head"}
          <div class="cols chead" data-conflict={r.k}>
            <div class="cell"><span class="ttl">{t("git.c.point", { n: r.k + 1 })}</span><Button size="sm" variant="ghost" onclick={() => pick(r.k, "theirs")} testid="conflict-theirs-{r.k}">{picks[r.k] === "theirs" ? t("git.c.undoPick") : t("git.c.takeThis")}</Button></div>
            <div class="cell mid">
              <span class="ttl">{picks[r.k] ? t("git.c.fixed", { n: r.k + 1 }) : t("git.c.notYet", { n: r.k + 1 })}</span>
              {#if picks[r.k]}<span class="how">{t(`git.c.how.${picks[r.k]}` as never)}</span><Button size="sm" variant="ghost" onclick={() => (picks[r.k] = null)}>{t("git.c.undoPick")}</Button>
              {:else}
                <Button size="sm" onclick={() => pick(r.k, "theirs")} testid="conflict-mid-theirs-{r.k}">Theirs</Button>
                <Button size="sm" onclick={() => pick(r.k, "ours")} testid="conflict-mid-ours-{r.k}">Ours</Button>
                <Button size="sm" onclick={() => pick(r.k, "both")} testid="conflict-mid-both-{r.k}">{t("git.c.both")}</Button>
                <Button size="sm" variant="ghost" onclick={() => pick(r.k, "custom")} testid="conflict-mid-custom-{r.k}">{t("git.c.custom")}</Button>
              {/if}
            </div>
            <div class="cell"><span class="ttl">{t("git.c.point", { n: r.k + 1 })}</span><Button size="sm" variant="ghost" onclick={() => pick(r.k, "ours")} testid="conflict-ours-{r.k}">{picks[r.k] === "ours" ? t("git.c.undoPick") : t("git.c.takeThis")}</Button></div>
          </div>
        {:else}
          <div class="cols pickrow" class:fixed={picks[r.k] !== null}>
            <div class="side theirs" class:chosen={picks[r.k] === "theirs" || picks[r.k] === "both"}>{#each r.theirs as l, j (j)}<code><b>{r.tn[j]}</b>{l}</code>{/each}</div>
            <div class="side mid">
              {#if picks[r.k] === "custom"}
                <textarea bind:value={custom[r.k]} aria-label={t("git.c.customLabel", { n: r.k + 1 })} rows={Math.max(2, custom[r.k].split("\n").length)} spellcheck="false" data-testid="conflict-custom-{r.k}"></textarea>
              {:else if picks[r.k]}
                {#each r.result as l, j (j)}<code><b>{r.rn[j]}</b>{l}</code>{/each}
              {:else}<p class="wait">{t("git.c.chooseHere")}</p>{/if}
            </div>
            <div class="side ours" class:chosen={picks[r.k] === "ours" || picks[r.k] === "both"}>{#each r.ours as l, j (j)}<code><b>{r.on[j]}</b>{l}</code>{/each}</div>
          </div>
        {/if}
      {/each}
    </div>
  {/if}
</section>

<style>
  .cv { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-bg); }
  .bar { flex: none; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); font-size: var(--fs-14); }
  .grow { flex: 1; }
  .count { margin-right: var(--space-2); }
  .err { margin: 0; padding: var(--space-2) var(--space-4); color: var(--c-danger); font-size: var(--fs-13); overflow-wrap: anywhere; }
  .load { margin: 0; padding: var(--space-5); color: var(--c-text-muted); }
  .cols { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .cols.head { flex: none; border-bottom: var(--border-w) solid var(--c-border); }
  .th { display: flex; align-items: baseline; gap: var(--space-2); padding: var(--space-2) var(--space-4); font-size: var(--fs-13); min-width: 0; }
  .th em { font-style: normal; color: var(--c-text-muted); font-size: var(--fs-12); }
  .tag { padding: 0 var(--space-2); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-sm); font-size: var(--fs-12); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 14em; }
  .tag.theirs { border-color: var(--c-graph-3); }
  .tag.ours { border-color: var(--c-graph-1); }
  .scroll { flex: 1; min-height: 0; overflow: auto; font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); }
  code { display: block; font: inherit; white-space: pre; overflow: hidden; text-overflow: ellipsis; padding-right: var(--space-3); min-width: 0; }
  code b { display: inline-block; width: var(--w-line-gutter); padding-right: var(--space-3); text-align: right; font-weight: var(--fw-regular); color: var(--c-text-muted); user-select: none; }
  .line > code { border-right: var(--border-w) solid var(--c-border); }
  .fold { width: 100%; padding: var(--space-1) var(--space-4); border: 0; background: var(--c-surface-sunken); color: var(--c-text-muted); font: inherit; font-size: var(--fs-12); text-align: center; cursor: pointer; }
  .fold:hover { color: var(--c-text); }
  .chead { font-family: var(--font-ui); }
  .chead .cell { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-4); background: var(--c-surface-sunken); font-size: var(--fs-13); min-width: 0; flex-wrap: wrap; }
  .ttl { font-weight: var(--fw-medium); }
  .how { color: var(--c-text-muted); font-size: var(--fs-12); }
  .pickrow .side { min-width: 0; padding: var(--space-1) 0; border-right: var(--border-w) solid var(--c-border); }
  .side.theirs.chosen { background: var(--c-diff-add); }
  .side.ours.chosen { background: var(--c-diff-add); }
  .side.theirs:not(.chosen) { background: color-mix(in srgb, var(--c-graph-3) 10%, transparent); }
  .side.ours:not(.chosen) { background: color-mix(in srgb, var(--c-graph-1) 10%, transparent); }
  .side.mid { background: var(--c-surface-sunken); }
  .wait { margin: 0; padding: var(--space-2) var(--space-4); color: var(--c-text-muted); font-family: var(--font-ui); font-size: var(--fs-13); }
  textarea { box-sizing: border-box; width: 100%; padding: var(--space-2) var(--space-3); border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-sm); background: var(--c-bg); color: var(--c-text); font: inherit; resize: vertical; }
  textarea:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); }
  .finish { margin: auto; max-width: var(--w-content); display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); padding: var(--space-6); }
  .finish h2 { margin: 0; font-size: var(--fs-16); font-weight: var(--fw-medium); }
  .finish p { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .acts { display: flex; gap: var(--space-3); margin-top: var(--space-3); }
</style>
