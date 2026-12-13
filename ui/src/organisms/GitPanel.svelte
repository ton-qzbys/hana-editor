<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Checkbox from "../hana-ui/atoms/Checkbox.svelte";
  import Dropdown from "../hana-ui/atoms/Dropdown.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { app } from "../lib/state.svelte";
  import { git } from "../lib/git.svelte";
  import { baseName } from "../lib/files";
  import { t, type MsgKey } from "../lib/i18n";

  /** The Git view of the sidebar: the branch, the commit box with Commit / Push / Pull, the changed files (tick = in the commit, click
   *  = its diff against HEAD) and the latest commits. Every call is the machine's own `git` in the open folder. */
  const files = $derived(git.status?.files ?? []);
  const ahead = $derived(git.status?.ahead ?? 0);
  const behind = $derived(git.status?.behind ?? 0);
  const why = $derived(!git.message.trim() ? t("git.commitNoMessage") : git.staged.length === 0 ? t("git.commitNoStaged") : "");
  const branchOptions = $derived((git.branches.length ? git.branches : [{ name: git.branch, current: true, remote: false }]).map((b) => ({ value: b.name, label: b.name, detail: b.remote ? t("git.remoteBranch") : undefined })));
  let branch = $state("");
  $effect(() => { branch = git.branch; });
  const mark = (s: string) => (s === "?" ? "U" : s);
  /** One Pull for the whole Editor: the graph's (it asks merge or rebase when the branch has diverged). */
  async function pull() {
    const { graph } = await import("../lib/gitGraph.svelte");
    await graph.open();
    await graph.pull();
  }
</script>

<div class="git" data-testid="git-panel">
  {#if !app.project}
    <p class="note">{t("git.openFolderFirst")}</p>
  {:else if git.noRepo}
    <p class="note" data-testid="git-norepo">{t("git.noRepo")}</p>
  {:else if git.status}
    <div class="row">
      <Dropdown value={branch} options={branchOptions} label={t("git.branch")} search={t("git.branchSearch")} onopen={() => git.loadBranches()} onchange={(b) => git.switchTo(b)} fill testid="git-branch" />
      <Button variant="ghost" size="sm" icon="branch" label={t("git.g.open")} onclick={() => void import("../lib/gitGraph.svelte").then((m) => m.graph.open())} testid="git-open-graph" />
      <Button variant="ghost" size="sm" icon="refresh" label={t("git.refresh")} onclick={() => git.refresh()} testid="git-refresh" />
    </div>
    <div class="box">
      <Input bind:value={git.message} multiline grow label={t("git.message")} placeholder={t("git.messagePlaceholder")} spellcheck={false} testid="git-message" />
      <div class="row">
        <Button variant="primary" label={t("git.commit")} disabled={!!why || !!git.busy} disabledReason={why} quietReason onclick={() => git.commit()} testid="git-commit">{t("git.commit")}</Button>
        <Button label={t("git.push", { n: ahead })} disabled={!!git.busy} onclick={() => git.push()} testid="git-push">{t("git.push", { n: ahead })} {ahead ? "↑" : ""}</Button>
        <Button variant="ghost" label={t("git.pull")} disabled={!!git.busy} onclick={pull} testid="git-pull">{t("git.pull")}{behind ? ` ↓${behind}` : ""}</Button>
      </div>
      {#if git.error}<p class="err" role="alert" data-testid="git-error">{git.error}</p>{/if}
      {#if git.done}<p class="ok" role="status" data-testid="git-done">{git.done}</p>{/if}
    </div>
    <h3>{files.length ? t("git.changed", { n: git.changedCount }) : t("git.clean")}</h3>
    <ul class="files" data-testid="git-files">
      {#each files as f (f.path + f.staged)}
        <li class="file" class:on={app.active === `diff:${f.staged ? "staged" : "head"}:${f.path}`}>
          <Checkbox checked={f.staged} label={t("git.stage", { name: baseName(f.path) })} onchange={(on) => git.setStaged(f.path, on)} testid="git-stage-{baseName(f.path)}" />
          <button type="button" class="name" onclick={() => (f.status === "U" ? void import("../lib/gitGraph.svelte").then((m) => m.graph.openConflict(f.path)) : git.openDiff(f.path, f.staged))} data-testid="git-file-{baseName(f.path)}" use:tip={f.path}>{baseName(f.path)}</button>
          <span class="st s-{f.status}" use:tip={t(`git.status.${f.status}` as MsgKey)} aria-label={t(`git.status.${f.status}` as MsgKey)}>{mark(f.status)}</span>
        </li>
      {/each}
    </ul>
    {#if git.log.length}
      <h3>{t("git.recent")}</h3>
      <ul class="log" data-testid="git-log">
        {#each git.log as c (c.id)}<li use:tip={`${c.author} · ${c.when}`}><Icon name="branch" size="sm" /><span>{c.summary}</span></li>{/each}
      </ul>
    {/if}
  {:else if git.error}
    <p class="err" role="alert" data-testid="git-error">{git.error}</p>
  {/if}
</div>

<style>
  .git { display: flex; flex-direction: column; gap: var(--space-3); padding: 0 var(--space-3) var(--space-4); min-height: 0; }
  .row { display: flex; align-items: center; gap: var(--space-2); }
  .row > :global(:first-child) { min-width: 0; }
  .row > :global(button) { flex: none; }
  .box { display: flex; flex-direction: column; gap: var(--space-2); }
  h3 { margin: var(--space-2) var(--space-1) 0; font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .file { display: flex; align-items: center; gap: var(--space-2); padding: 0 var(--space-2); border-radius: var(--radius-sm); min-height: var(--h-control); }
  .file:hover, .file.on { background: var(--c-surface-sunken); }
  .name { flex: 1; min-width: 0; text-align: left; border: 0; background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; padding: var(--space-1) 0; }
  .name:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: var(--border-w); }
  .st { font-size: var(--fs-12); font-weight: var(--fw-medium); color: var(--c-warning-text); width: var(--space-4); text-align: center; }
  .st.s-A, .st.s-\? { color: var(--c-success-text); }
  .st.s-D { color: var(--c-danger); }
  .st.s-U { color: var(--c-danger); }
  .log li { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .log span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .note, .err, .ok { margin: 0; padding: var(--space-3) var(--space-1); font-size: var(--fs-13); line-height: var(--lh-ui); color: var(--c-text-muted); }
  .err { color: var(--c-danger); padding: 0 var(--space-1); overflow-wrap: anywhere; }
  .ok { color: var(--c-success-text); padding: 0 var(--space-1); }
</style>
