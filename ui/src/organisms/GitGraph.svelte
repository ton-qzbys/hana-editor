<script lang="ts">
  import { onMount, tick } from "svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Dropdown from "../hana-ui/atoms/Dropdown.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { addMenuSource, copyText } from "../hana-ui/lib/contextMenu";
  import { i18n } from "../hana-ui/lib/i18n";
  import EmptyState from "../molecules/EmptyState.svelte";
  import DiffLines from "../molecules/DiffLines.svelte";
  import GitDialogs from "./GitDialogs.svelte";
  import { app } from "../lib/state.svelte";
  import { git } from "../lib/git.svelte";
  import { graph } from "../lib/gitGraph.svelte";
  import type { GraphCommit, GraphRef } from "../lib/contract";
  import { graphTime } from "../lib/graphTime";
  import { baseName, dirName } from "../lib/files";
  import { t, type MsgKey } from "../lib/i18n";

  /** The Git graph tab (lane B3): every branch as lanes, one row per commit with its branch and tag labels, and on the right the
   *  selected commit with its files and diff. The toolbar does the everyday actions; the right-click menus do the rest. */
  let list = $state<HTMLDivElement | null>(null);
  let rowH = $state(36);
  let laneW = $state(18);
  let viewH = $state(600);
  let top = $state(0);
  onMount(() => {
    const cs = getComputedStyle(document.documentElement);
    rowH = parseFloat(cs.getPropertyValue("--h-graph-row")) || 36;
    laneW = parseFloat(cs.getPropertyValue("--w-graph-lane")) || 18;
    void graph.load();
    return addMenuSource(({ el }) => {
      const chip = el?.closest<HTMLElement>("[data-ref]");
      const row = el?.closest<HTMLElement>("[data-commit]");
      if (!row) return null;
      const c = graph.page?.commits.find((x) => x.id === row.dataset.commit);
      if (!c) return null;
      void graph.select(c.id);
      if (chip) return refMenu(chip.dataset.ref!, chip.dataset.kind!, chip.dataset.current === "true");
      return commitMenu(c);
    });
  });

  const lay = $derived(graph.layout);
  const start = $derived(Math.max(0, Math.floor(top / rowH) - 6));
  const end = $derived(Math.min(lay.rows.length, Math.ceil((top + viewH) / rowH) + 6));
  const slice = $derived(lay.rows.slice(start, end));
  const laneBox = $derived(Math.max(lay.lanes, 2) * laneW);
  const now = Math.floor(Date.now() / 1000);
  const locale = $derived(i18n.resolved === "th" ? "th-TH" : "en-GB");
  const when = (c: GraphCommit) => {
    const g = graphTime(c.at, now, locale);
    return g.day === "today" ? t("git.g.today", { time: g.time }) : g.day === "yesterday" ? t("git.g.yesterday", { time: g.time }) : `${g.date} ${g.time}`;
  };
  const headRow = $derived(graph.page?.commits.find((c) => c.refs.some((r) => r.current)) ?? null);

  const branchOptions = $derived([
    { value: "", label: t("git.g.allBranches") },
    ...graph.refs.filter((r) => r.kind === "branch" || r.kind === "remote").map((r) => ({ value: r.name, label: r.name, detail: r.kind === "remote" ? t("git.remoteBranch") : undefined })),
  ]);
  const pullOptions = $derived((["ff", "merge", "rebase"] as const).map((m) => ({ value: m, label: t(`git.g.pull.${m}` as MsgKey), detail: t(`git.g.pull.${m}.about` as MsgKey) })));
  const noCommit = $derived(graph.selected ? "" : t("git.g.pickCommit"));

  let authorQ = $state("");
  let textQ = $state("");
  let timer: ReturnType<typeof setTimeout> | null = null;
  function typed() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => graph.setFilter({ author: authorQ, text: textQ }), 250);
  }

  function onscroll() {
    if (!list) return;
    top = list.scrollTop;
    viewH = list.clientHeight;
    if (graph.page?.more && list.scrollTop + list.clientHeight > list.scrollHeight - rowH * 20) void graph.more();
  }
  $effect(() => { if (list) viewH = list.clientHeight; });

  async function key(e: KeyboardEvent) {
    const cs = graph.page?.commits ?? [];
    const i = cs.findIndex((c) => c.id === graph.selected);
    let j = i;
    if (e.key === "ArrowDown") j = Math.min(cs.length - 1, i + 1);
    else if (e.key === "ArrowUp") j = Math.max(0, i - 1);
    else if (e.key === "Home") j = 0;
    else if (e.key === "End") j = cs.length - 1;
    else if (e.key === "PageDown") j = Math.min(cs.length - 1, i + 10);
    else if (e.key === "PageUp") j = Math.max(0, i - 10);
    else return;
    e.preventDefault();
    if (j < 0 || j === i) return;
    await graph.select(cs[j].id);
    await tick();
    if (list) {
      if (j * rowH < list.scrollTop) list.scrollTop = j * rowH;
      else if ((j + 1) * rowH > list.scrollTop + list.clientHeight) list.scrollTop = (j + 1) * rowH - list.clientHeight;
    }
  }

  const path = (s: { x1: number; y1: number; x2: number; y2: number }) => {
    const x1 = s.x1 * laneW + laneW / 2, x2 = s.x2 * laneW + laneW / 2, y1 = s.y1 * rowH, y2 = s.y2 * rowH;
    if (x1 === x2) return `M${x1} ${y1}L${x2} ${y2}`;
    const m = (y1 + y2) / 2;
    return `M${x1} ${y1}C${x1} ${m} ${x2} ${m} ${x2} ${y2}`;
  };

  const ask = (d: NonNullable<typeof graph.dialog>) => { graph.dialog = d; };
  function commitMenu(c: GraphCommit) {
    const cur = git.branch;
    const isHead = headRow?.id === c.id;
    return [
      { id: "branch", label: t("git.g.menu.branchHere"), run: () => ask({ kind: "branch", from: c.id, fromLabel: c.short }) },
      { id: "cherry", label: t("git.g.menu.cherryPick", { branch: cur }), run: () => void graph.cherryPick(c.id, c.short), disabledReason: isHead ? t("git.g.why.isHead") : c.parents.length > 1 ? t("git.g.why.isMerge") : null },
      { id: "revert", label: t("git.g.menu.revert"), run: () => void graph.revert(c.id, c.short), disabledReason: c.parents.length > 1 ? t("git.g.why.isMerge") : null },
      { id: "tag", label: t("git.g.menu.tag"), run: () => ask({ kind: "tag", id: c.id, short: c.short }), separatorBefore: true },
      { id: "reset-soft", label: t("git.g.menu.resetSoft"), run: () => ask({ kind: "reset", id: c.id, short: c.short, mode: "soft" }), separatorBefore: true, disabledReason: isHead ? t("git.g.why.isHead") : null },
      { id: "reset-mixed", label: t("git.g.menu.resetMixed"), run: () => ask({ kind: "reset", id: c.id, short: c.short, mode: "mixed" }), disabledReason: isHead ? t("git.g.why.isHead") : null },
      { id: "reset-hard", label: t("git.g.menu.resetHard"), run: () => ask({ kind: "reset", id: c.id, short: c.short, mode: "hard" }), disabledReason: isHead ? t("git.g.why.isHead") : null },
      { id: "copy", label: t("git.g.menu.copyHash"), run: () => void copyText(c.id), separatorBefore: true },
    ];
  }
  function refMenu(name: string, kind: string, current: boolean) {
    const cur = git.branch;
    if (kind === "tag") return [{ id: "tag-del", label: t("git.g.menu.deleteTag", { name }), run: () => void graph.run("tag_delete", { name, confirm: true }, t("git.g.did.tagDeleted", { name })) }];
    const isRemote = kind === "remote";
    return [
      { id: "checkout", label: t("git.g.menu.checkout", { name }), run: () => void graph.checkout(name), disabledReason: current ? t("git.g.why.already") : null },
      { id: "merge", label: t("git.g.menu.mergeInto", { name, branch: cur }), run: () => ask({ kind: "merge", source: name, target: cur, how: "merge" }), disabledReason: current ? t("git.g.why.already") : null, separatorBefore: true },
      { id: "rebase", label: t("git.g.menu.rebaseOnto", { branch: cur, name }), run: () => ask({ kind: "merge", source: name, target: cur, how: "rebase" }), disabledReason: current ? t("git.g.why.already") : null },
      { id: "rename", label: t("git.g.menu.rename"), run: () => ask({ kind: "rename", name }), disabledReason: isRemote ? t("git.g.why.remoteRename") : null, separatorBefore: true },
      { id: "delete", label: t("git.g.menu.deleteBranch"), run: () => ask({ kind: "delete", name, remote: isRemote }), disabledReason: current ? t("git.g.why.deleteCurrent") : null },
    ];
  }

  /** A label being dragged (a branch, local or remote) and the local branch it is over. */
  let dragName = $state("");
  let dropOn = $state("");
  const canDrop = (r: GraphRef) => !!dragName && r.kind === "branch" && r.name !== dragName && r.name !== "HEAD";
  const chipTip = (r: GraphRef) => t(`git.g.chip.${r.kind}` as MsgKey, { name: r.name });
  const fileTone = (s: string) => (s === "A" ? "add" : s === "D" ? "del" : "mod");
  const conflictOp = $derived(graph.op);
  /** Narrow window: Rebase, Stash and Cherry-pick move into one "More" menu (the same actions, the same reasons when greyed). */
  const cherryWhy = $derived(noCommit || (headRow?.id === graph.selected ? t("git.g.why.isHead") : (graph.commit?.parents.length ?? 0) > 1 ? t("git.g.why.isMerge") : ""));
  const moreOptions = $derived([
    { value: "rebase", label: t("git.g.rebase"), reason: graph.busy ? t("git.g.busy") : undefined },
    { value: "stash", label: `${t("git.g.stash")}${graph.stashes.length ? ` ${graph.stashes.length}` : ""}`, reason: graph.busy ? t("git.g.busy") : undefined },
    { value: "cherry", label: t("git.g.cherry"), reason: graph.busy ? t("git.g.busy") : cherryWhy || undefined },
  ]);
  /** The menu keeps nothing chosen, so the same row works again next time. */
  let moreValue = $state("");
  function moreDo(v: string) {
    moreValue = "";
    if (v === "rebase") graph.dialog = { kind: "merge", source: "", target: git.branch, how: "rebase" };
    else if (v === "stash") graph.dialog = { kind: "stash" };
    else if (v === "cherry" && graph.commit) graph.cherryPick(graph.commit.id, graph.commit.short);
  }
</script>

<section class="graph" aria-label={t("git.g.tab")} data-testid="git-graph">
  {#if git.noRepo}
    <div class="center"><EmptyState title={t("git.noRepo")} body={t("git.g.noRepoBody")} /></div>
  {:else}
    <div class="bar" role="toolbar" aria-label={t("git.g.toolbar")}>
      <Button size="sm" icon="refresh" disabled={!!graph.busy} onclick={() => graph.fetch()} testid="graph-fetch" label={t("git.g.fetchTip")}><span class="lab">{t("git.g.fetch")}</span></Button>
      <Button size="sm" disabled={!!graph.busy} onclick={() => graph.pull()} testid="graph-pull" label={t("git.g.pullTip")}><span class="ic"><Icon name="arrow-down" size="sm" /></span><span class="lab">{t("git.pull")}{git.status?.behind ? ` ↓${git.status.behind}` : ""}</span>{#if git.status?.behind}<span class="num">{git.status.behind}</span>{/if}</Button>
      <Dropdown value={graph.pullMode} options={pullOptions} label={t("git.g.pullHow")} onchange={(m) => graph.setPullMode(m as "ff" | "merge" | "rebase")} wide testid="graph-pull-mode" />
      <Button size="sm" disabled={!!graph.busy} onclick={() => graph.push()} testid="graph-push" label={t("git.g.pushTip")}><span class="ic"><Icon name="arrow-up" size="sm" /></span><span class="lab">{t("git.push", { n: git.status?.ahead ?? 0 })}{git.status?.ahead ? " ↑" : ""}</span>{#if git.status?.ahead}<span class="num">{git.status.ahead}</span>{/if}</Button>
      <i class="sep" aria-hidden="true"></i>
      <Button size="sm" disabled={!!graph.busy} onclick={() => (graph.dialog = { kind: "branch", from: graph.selected ?? "", fromLabel: graph.commit?.short ?? "HEAD" })} testid="graph-branch" label={t("git.g.branchTip")}><span class="ic"><Icon name="branch" size="sm" /></span><span class="lab">{t("git.g.branch")}</span></Button>
      <Button size="sm" disabled={!!graph.busy} onclick={() => (graph.dialog = { kind: "merge", source: "", target: git.branch, how: "merge" })} testid="graph-merge" label={t("git.g.mergeTip")}><span class="ic"><Icon name="route" size="sm" /></span><span class="lab">{t("git.g.merge")}</span></Button>
      <span class="extra">
      <Button size="sm" disabled={!!graph.busy} onclick={() => (graph.dialog = { kind: "merge", source: "", target: git.branch, how: "rebase" })} testid="graph-rebase" label={t("git.g.rebaseTip")}>{t("git.g.rebase")}</Button>
      <Button size="sm" disabled={!!graph.busy} onclick={() => (graph.dialog = { kind: "stash" })} testid="graph-stash" label={t("git.g.stashTip")}>{t("git.g.stash")}{graph.stashes.length ? ` ${graph.stashes.length}` : ""}</Button>
      <Button size="sm" disabled={!!graph.busy || !!noCommit || headRow?.id === graph.selected || (graph.commit?.parents.length ?? 0) > 1} disabledReason={noCommit || (headRow?.id === graph.selected ? t("git.g.why.isHead") : (graph.commit?.parents.length ?? 0) > 1 ? t("git.g.why.isMerge") : "")} quietReason onclick={() => graph.commit && graph.cherryPick(graph.commit.id, graph.commit.short)} testid="graph-cherry" label={t("git.g.cherryTip")}>{t("git.g.cherry")}</Button>
      </span>
      <span class="more"><Dropdown bind:value={moreValue} options={moreOptions} label={t("git.g.more")} placeholder={t("git.g.more")} onchange={moreDo} testid="graph-more" /></span>
      <span class="grow"></span>
      <span class="hint" use:tip={t("git.g.dragHint")}>{t("git.g.dragHint")}</span>
      <Dropdown value={graph.filter.branch} options={branchOptions} label={t("git.g.filterBranch")} onchange={(b) => graph.setFilter({ branch: b })} search={t("git.branchSearch")} wide testid="graph-filter-branch" />
      <span class="count" aria-live="polite" data-testid="graph-count">{t("git.g.count", { n: graph.page?.commits.length ?? 0 })}{graph.page?.more ? "+" : ""}</span>
    </div>
    <div class="filters">
      <div class="f"><Input bind:value={textQ} label={t("git.g.filterText")} placeholder={t("git.g.filterText")} onchange={typed} testid="graph-filter-text" /></div>
      <div class="f"><Input bind:value={authorQ} label={t("git.g.filterAuthor")} placeholder={t("git.g.filterAuthor")} onchange={typed} testid="graph-filter-author" /></div>
    </div>

    {#if conflictOp}
      <div class="banner warn" role="alert" data-testid="graph-op">
        <Icon name="info" size="sm" />
        <span>{conflictOp.files.length ? t("git.g.opConflicts", { op: graph.opWord(conflictOp.operation), n: conflictOp.files.length }) : t("git.g.opWaiting", { op: graph.opWord(conflictOp.operation) })}</span>
        <span class="grow"></span>
        {#each conflictOp.files.slice(0, 3) as f (f)}<Button size="sm" onclick={() => graph.openConflict(f)} testid="graph-resolve-{baseName(f)}">{t("git.g.resolve", { name: baseName(f) })}</Button>{/each}
        {#if !conflictOp.files.length}<Button size="sm" variant="primary" onclick={() => graph.run(`${conflictOp.operation.replace("-", "_")}_continue` as never, {}, t("git.c.finished", { op: graph.opWord(conflictOp.operation) }))} testid="graph-op-continue">{t("git.g.carryOn", { op: graph.opWord(conflictOp.operation) })}</Button>{/if}
        <Button size="sm" variant="ghost" onclick={() => graph.run(`${conflictOp.operation.replace("-", "_")}_abort` as never, {}, t("git.g.did.aborted"))} testid="graph-op-abort">{t("git.g.abort")}</Button>
      </div>
    {/if}
    {#if graph.undo}
      <div class="banner" role="status" data-testid="graph-undo"><Icon name="check" size="sm" /><span>{graph.undo.label}</span><span class="grow"></span>
        <Button size="sm" variant="ghost" icon="undo" onclick={() => graph.takeBack()} testid="graph-undo-btn">{t("git.g.undo")}</Button>
        <Button size="sm" variant="ghost" icon="x" label={t("git.g.dismiss")} onclick={() => (graph.undo = null)} testid="graph-undo-close" /></div>
    {:else if graph.done}
      <div class="banner" role="status" data-testid="graph-done"><Icon name="check" size="sm" /><span>{graph.done}</span></div>
    {/if}
    {#if graph.error}<div class="banner bad" role="alert" data-testid="graph-error"><Icon name="info" size="sm" /><span>{graph.error}</span></div>{/if}

    <div class="body">
      <div class="left">
        <div class="head" aria-hidden="true" style="--lane-box: {laneBox}px">
          <span>{t("git.g.col.graph")}</span><span>{t("git.g.col.message")}</span><span class="author">{t("git.g.col.author")}</span><span>{t("git.g.col.time")}</span><span class="hash">{t("git.g.col.hash")}</span>
        </div>
        {#if graph.page && !graph.page.commits.length && !graph.loading}
          <p class="none" data-testid="graph-empty">{graph.filter.author || graph.filter.text || graph.filter.branch ? t("git.g.noMatch") : t("git.g.noCommits")}</p>
        {/if}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex a11y_no_noninteractive_element_interactions (a listbox: arrows move the selected commit) -->
        <div class="list" bind:this={list} {onscroll} onkeydown={key} tabindex="0" role="listbox" aria-label={t("git.g.listLabel")} aria-activedescendant={graph.selected ? `gc-${graph.selected}` : undefined} data-testid="graph-list">
          <div class="space" style="height: {lay.rows.length * rowH}px">
            {#each slice as r, k (r.commit.id)}
              {@const i = start + k}
              {@const c = r.commit}
              <div id="gc-{c.id}" class="row" class:on={graph.selected === c.id} role="option" aria-selected={graph.selected === c.id} data-commit={c.id} data-testid="graph-row" style="top: {i * rowH}px; --lane-box: {laneBox}px"
                onclick={() => graph.select(c.id)} onkeydown={() => {}} tabindex="-1">
                <svg class="lanes" width={laneBox} height={rowH} viewBox="0 0 {laneBox} {rowH}" aria-hidden="true">
                  {#each r.segs as s, j (j)}<path d={path(s)} stroke="var(--c-graph-{s.color + 1})" stroke-width="2" fill="none" />{/each}
                  <circle cx={r.lane * laneW + laneW / 2} cy={rowH / 2} r={c.parents.length > 1 ? 4 : 5} fill={c.parents.length > 1 ? "var(--c-bg)" : `var(--c-graph-${r.color + 1})`} stroke="var(--c-graph-{r.color + 1})" stroke-width="2" />
                </svg>
                <span class="msg">
                  {#each c.refs as ref (ref.kind + ref.name)}
                    <span class="ref {ref.kind}" class:cur={ref.current} class:drop={dropOn === ref.name} draggable={ref.kind !== "tag"} role="presentation"
                      ondragstart={(e) => { dragName = ref.name; e.dataTransfer?.setData("text/plain", ref.name); if (e.dataTransfer) e.dataTransfer.effectAllowed = "move"; }}
                      ondragend={() => { dragName = ""; dropOn = ""; }}
                      ondragover={(e) => { if (canDrop(ref)) { e.preventDefault(); dropOn = ref.name; } }}
                      ondragleave={() => { if (dropOn === ref.name) dropOn = ""; }}
                      ondrop={(e) => { if (!canDrop(ref)) return; e.preventDefault(); const src = dragName; dragName = ""; dropOn = ""; graph.dialog = { kind: "merge", source: src, target: ref.name, how: "merge" }; }} style="--chip: var(--c-graph-{r.color + 1})" data-ref={ref.name} data-kind={ref.kind} data-current={ref.current} data-testid="graph-ref-{ref.name}" use:tip={chipTip(ref)}>
                      {#if ref.current}<Icon name="check" size="sm" />{:else if ref.kind === "tag"}<Icon name="pin" size="sm" />{/if}{ref.name}
                    </span>
                  {/each}
                  <span class="sum">{c.summary}</span>
                </span>
                <span class="author">{c.author}</span>
                <span class="time" use:tip={c.when}>{when(c)}</span>
                <span class="hash">{c.short}</span>
              </div>
            {/each}
          </div>
        </div>
      </div>

      <aside class="detail" aria-label={t("git.g.detailLabel")} data-testid="graph-detail">
        {#if graph.commit}
          {@const c = graph.commit}
          <h2>{c.summary}</h2>
          <p class="meta">{c.author} · {c.when} · <code>{c.short}</code>{#if c.parents.length > 1} · {t("git.g.mergeCommit")}{/if}</p>
          <h3>{t("git.g.files", { n: graph.files.length })}</h3>
          <ul class="files" data-testid="graph-files">
            {#each graph.files as f (f.path)}
              <li><button type="button" class="file" class:on={graph.filePath === f.path} onclick={() => graph.selectFile(f.path)} data-testid="graph-file-{baseName(f.path)}" use:tip={f.path}>
                <span class="st {fileTone(f.status)}" aria-label={t(`git.status.${f.status}` as MsgKey)}>{f.status}</span>
                <span class="fn">{baseName(f.path)}<em>{dirName(f.path)}</em></span>
                <span class="num"><b class="a">{f.added ? `+${f.added}` : ""}</b> <b class="r">{f.removed ? `−${f.removed}` : ""}</b></span>
              </button></li>
            {/each}
          </ul>
          {#if graph.filePath}<h3 class="path">{graph.filePath}</h3>{/if}
          {#if graph.fileDiff}<DiffLines hunks={graph.fileDiff.hunks} testid="graph-diff" />{/if}
        {:else}
          <p class="none">{t("git.g.pickCommit")}</p>
        {/if}
      </aside>
    </div>
    <GitDialogs />
  {/if}
</section>

<style>
  .graph { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--c-bg); container-type: inline-size; }
  .center { padding: var(--space-8); }
  .bar { flex: none; display: flex; align-items: center; flex-wrap: nowrap; gap: var(--space-2); padding: var(--space-3) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  .sep { width: var(--border-w); align-self: stretch; margin: 0 var(--space-1); background: var(--c-border); }
  .grow { flex: 1; }
  .hint { color: var(--c-text-muted); font-size: var(--fs-12); flex: 0 1 auto; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar > :global(*) { flex: none; }
  .bar > .hint, .bar > .grow { flex: 0 1 auto; }
  .bar > .grow { flex: 1 1 0; min-width: 0; }
  .extra { display: contents; }
  .more, .ic, .num { display: none; }
  /* One row at every width: wide = words; medium = Rebase, Stash, Cherry-pick go into "More"; narrow = icons only (the tip says the full name). */
  @container (max-width: 60rem) {
    .extra { display: none; }
    .more { display: block; }
    .hint { display: none; }
  }
  @container (max-width: 45rem) {
    .ic, .num { display: inline-flex; }
    .bar { gap: var(--space-1); padding-left: var(--space-2); padding-right: var(--space-2); }
    .lab { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
    .count { display: none; }
  }
  .count { color: var(--c-text-muted); font-size: var(--fs-13); white-space: nowrap; }
  .filters { flex: none; display: flex; gap: var(--space-3); padding: var(--space-2) var(--space-4); border-bottom: var(--border-w) solid var(--c-border); }
  .f { flex: 1; min-width: 0; }
  .banner { flex: none; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-4); font-size: var(--fs-13); line-height: var(--lh-ui); background: var(--c-surface-sunken); border-bottom: var(--border-w) solid var(--c-border); }
  .banner.warn { color: var(--c-warning-text); }
  .banner.bad { color: var(--c-danger); overflow-wrap: anywhere; }
  .body { flex: 1; min-height: 0; display: flex; container-type: inline-size; }
  .left { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; container-type: inline-size; }
  .head, .row { display: grid; grid-template-columns: var(--lane-box) minmax(0, 1fr) var(--w-graph-author) var(--w-graph-time) var(--w-graph-hash); align-items: center; column-gap: var(--space-3); padding-right: var(--space-4); }
  .head { flex: none; padding-left: var(--space-3); height: var(--h-control); color: var(--c-text-muted); font-size: var(--fs-12); border-bottom: var(--border-w) solid var(--c-border); }
  .list { flex: 1; min-height: 0; overflow: auto; outline: none; }
  .list:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w-focus) * -1); }
  .space { position: relative; }
  .row { position: absolute; left: 0; right: 0; height: var(--h-graph-row); padding-left: var(--space-3); cursor: default; font-size: var(--fs-14); }
  .row:hover { background: var(--c-surface-sunken); }
  .row.on { background: var(--c-surface-sunken); box-shadow: var(--ring-graph-row); }
  .lanes { display: block; }
  .msg { display: flex; align-items: center; gap: var(--space-2); min-width: 0; overflow: hidden; }
  .sum { flex: 1 1 10em; min-width: 6em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ref { flex: 0 1 auto; min-width: 0; display: inline-flex; align-items: center; gap: var(--space-1); padding: 0 var(--space-2); border: var(--border-w) solid var(--chip); border-radius: var(--radius-sm); color: var(--c-text); font-size: var(--fs-12); line-height: var(--lh-ui); max-width: 8em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ref.drop { outline: var(--border-w-focus) solid var(--c-accent); outline-offset: var(--border-w); }
  .ref[draggable="true"] { cursor: grab; }
  .ref.remote { border-style: dashed; color: var(--c-text-muted); border-color: var(--c-border-strong); }
  .ref.cur { background: color-mix(in srgb, var(--chip) 30%, var(--c-bg)); font-weight: var(--fw-medium); }
  .author, .time, .hash { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--c-text-muted); font-size: var(--fs-13); }
  .hash { font-family: var(--font-mono); }
  /* The message is what the list is for: when the list is narrow (sidebar + detail beside it) the hash, then the author, give way. Both stay in the detail. */
  @container (max-width: 60rem) {
    .head, .row { grid-template-columns: var(--lane-box) minmax(0, 1fr) var(--w-graph-author) var(--w-graph-time); }
    .hash { display: none; }
  }
  @container (max-width: 45rem) {
    .head, .row { grid-template-columns: var(--lane-box) minmax(0, 1fr) var(--w-graph-time); }
    .author { display: none; }
  }
  .none { margin: 0; padding: var(--space-5); color: var(--c-text-muted); font-size: var(--fs-14); }
  .detail { flex: none; width: min(var(--w-graph-detail), 36cqw); min-width: 0; display: flex; flex-direction: column; border-left: var(--border-w) solid var(--c-border); overflow: auto; }
  .detail h2 { margin: 0; padding: var(--space-4) var(--space-4) var(--space-1); font-size: var(--fs-16); font-weight: var(--fw-medium); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .meta { margin: 0; padding: 0 var(--space-4) var(--space-3); color: var(--c-text-muted); font-size: var(--fs-13); }
  .meta code { font-family: var(--font-mono); }
  .detail h3 { margin: 0; padding: var(--space-2) var(--space-4); font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); border-top: var(--border-w) solid var(--c-border); }
  .detail h3.path { font-family: var(--font-mono); font-size: var(--fs-12); overflow-wrap: anywhere; }
  .files { list-style: none; margin: 0; padding: 0 var(--space-2) var(--space-2); max-height: 40%; overflow: auto; flex: none; }
  .file { display: flex; align-items: center; gap: var(--space-2); width: 100%; padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); text-align: left; cursor: pointer; }
  .file:hover, .file.on { background: var(--c-surface-sunken); }
  .file:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .fn { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fn em { margin-left: var(--space-2); font-style: normal; color: var(--c-text-muted); font-size: var(--fs-12); }
  .st { flex: none; width: var(--space-4); text-align: center; font-size: var(--fs-12); font-weight: var(--fw-medium); }
  .st.add { color: var(--c-success-text); }
  .st.del { color: var(--c-danger); }
  .st.mod { color: var(--c-warning-text); }
  .num { flex: none; font-size: var(--fs-12); font-family: var(--font-mono); }
  .num .a { color: var(--c-success-text); font-weight: var(--fw-regular); }
  .num .r { color: var(--c-danger); font-weight: var(--fw-regular); }
</style>
