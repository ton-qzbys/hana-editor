<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { tests } from "../lib/tests.svelte";
  import { run } from "../lib/run.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";

  const cur = $derived(tests.current);
  let closed = $state<Record<string, boolean>>({});
  const open = (name: string, _failed: number) => (closed[name] === undefined ? true : !closed[name]);
  const sec = (ms: number) => (ms / 1000).toFixed(1);
  async function go(path: string | null, line: number | null) {
    if (!path) return;
    await app.openFile(path);
    if (line) app.goto = { path, line };
  }
</script>

<div class="tests" data-testid="test-panel">
  <div class="bar">
    <p class="sum" data-testid="test-summary">
      {#if tests.running}{t("tests.running")}
      {:else if tests.runId}
        <span class="ok"><Icon name="check" size="sm" />{t("tests.passed", { n: tests.passed })}</span>
        {#if tests.failed}<span class="bad"><Icon name="x" size="sm" />{t("tests.failed", { n: tests.failed })}</span>{/if}
        {#if tests.seconds !== null}<span class="dim">· {t("tests.seconds", { s: tests.seconds })}</span>{/if}
      {:else}{t("tests.none")}{/if}
    </p>
    <div class="acts">
      <Button variant="ghost" size="sm" icon="play" onclick={() => tests.runAll()} disabled={tests.running || !run.services.length} disabledReason={tests.running ? t("tests.whyRunning") : t("tests.whyNoService")} testid="test-run-all">{t("tests.runAll")}</Button>
      <Button variant="ghost" size="sm" icon="refresh" onclick={() => tests.rerunFailed()} disabled={tests.running || !tests.failed} disabledReason={tests.running ? t("tests.whyRunning") : t("tests.whyNoFailed")} testid="test-rerun">{t("tests.rerunFailed")}</Button>
    </div>
  </div>
  {#if tests.error}<p class="note" data-testid="test-error">{tests.error === "engine.noFailedTests" ? t("engine.noFailedTests") : tests.error === "engine.alreadyRunning" ? t("engine.alreadyRunning") : t("tests.couldNot")}</p>{/if}
  <div class="split">
    <ul class="tree" role="tree" aria-label={t("tests.label")}>
      {#each tests.classes as c (c.name)}
        <li role="treeitem" aria-selected="false" aria-expanded={open(c.name, c.failed)}>
          <button type="button" class="cls" onclick={() => (closed[c.name] = open(c.name, c.failed))} data-testid="test-class-{c.short}">
            <Icon name={c.failed ? "x" : "check"} size="sm" /><span class="n dw-ellipsis">{c.short}</span><span class="t">{sec(c.millis)} s</span>
          </button>
          {#if open(c.name, c.failed)}
            <ul role="group">
              {#each c.tests as r (r.name)}
                <li role="treeitem" aria-selected={tests.selected === tests.key(r)}>
                  <button type="button" class="m" class:sel={tests.selected === tests.key(r)} onclick={() => (tests.selected = tests.key(r))} data-testid="test-{r.name}">
                    <span class="st {r.status}"><Icon name={r.status === "failed" ? "x" : r.status === "passed" ? "check" : "minus"} size="sm" /></span><span class="n dw-ellipsis">{r.name}</span><span class="t">{sec(r.millis)} s</span>
                  </button>
                </li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
    <div class="detail" data-testid="test-detail">
      {#if cur && cur.status === "failed"}
        <h3 class="bad">{t("tests.detailFailed", { name: cur.name })}{cur.line ? ` · ${cur.class.split(".").pop()}.java:${cur.line}` : ""}</h3>
        {#if cur.expected !== null || cur.actual !== null}
          <p class="kv"><span>{t("tests.expected")}</span><code class="ok">{cur.expected}</code></p>
          <p class="kv"><span>{t("tests.actual")}</span><code class="bad">{cur.actual}</code></p>
        {/if}
        <div class="btns">
          <Button variant="secondary" size="sm" icon="play" onclick={() => tests.rerunFailed()} disabled={tests.running} disabledReason={t("tests.whyRunning")} testid="test-rerun-detail">{t("tests.rerunFailed")}</Button>
          <Button variant="secondary" size="sm" icon="file" onclick={() => go(cur.path, cur.line)} disabled={!cur.path} disabledReason={t("tests.whyNoFile")} testid="test-goto">{t("tests.goto")}</Button>
        </div>
      {:else if cur}
        <p class="note">{t("tests.detailOk", { name: cur.name })}</p>
      {:else}
        <p class="note">{t("tests.pick")}</p>
      {/if}
    </div>
  </div>
</div>

<style>
  .tests { height: 100%; display: flex; flex-direction: column; min-height: 0; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); padding: var(--space-1) var(--space-3); border-bottom: var(--border-w) solid var(--c-border); }
  .sum { margin: 0; display: flex; align-items: center; gap: var(--space-3); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .sum span { display: inline-flex; align-items: center; gap: var(--space-1); }
  .ok { color: var(--c-success-text); }
  .bad { color: var(--c-danger); }
  .dim { color: var(--c-text-muted); }
  .acts { display: flex; gap: var(--space-1); }
  .split { flex: 1; min-height: 0; display: flex; }
  .tree { flex: none; width: var(--w-test-tree); margin: 0; padding: var(--space-2); list-style: none; overflow: auto; border-right: var(--border-w) solid var(--c-border); }
  .tree ul { margin: 0; padding: 0 0 0 var(--space-4); list-style: none; }
  .cls, .m { width: 100%; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .cls:hover, .m:hover { background: var(--c-surface-sunken); }
  .m.sel { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .n { flex: 1; min-width: 0; }
  .t { color: var(--c-text-muted); font-size: var(--fs-12); }
  .st.passed { color: var(--c-success-text); }
  .st.failed { color: var(--c-danger); }
  .st.skipped { color: var(--c-text-faint); }
  .detail { flex: 1; min-width: 0; padding: var(--space-3) var(--space-4); overflow: auto; display: flex; flex-direction: column; gap: var(--space-2); }
  h3 { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .kv { margin: 0; display: flex; gap: var(--space-3); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .kv span { color: var(--c-text-muted); min-width: var(--w-test-label); }
  code { font-family: var(--font-mono); }
  .btns { display: flex; gap: var(--space-2); flex-wrap: wrap; }
  .note { margin: 0; padding: var(--space-2) var(--space-3); color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-ui); }
</style>
